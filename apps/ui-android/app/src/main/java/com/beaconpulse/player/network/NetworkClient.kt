package com.beaconpulse.player.network

import android.util.Base64
import org.json.JSONObject
import java.io.BufferedReader
import java.io.BufferedWriter
import java.io.InputStreamReader
import java.io.OutputStreamWriter
import java.net.DatagramPacket
import java.net.DatagramSocket
import java.net.InetAddress
import java.net.InetSocketAddress
import java.net.NetworkInterface
import java.net.Socket
import java.net.SocketTimeoutException
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.util.UUID
import java.util.concurrent.Executors
import java.util.concurrent.LinkedBlockingQueue
import java.util.concurrent.TimeUnit
import javax.crypto.Mac
import javax.crypto.spec.SecretKeySpec
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.WebSocket
import okhttp3.WebSocketListener
import okhttp3.Response

class NetworkClient(
    val hostIp: String,
    val controlPort: Int,
    private val callback: NetworkCallback,
    val targetClientId: String? = null,
    val pairingCode: String? = null
) {
    interface NetworkCallback {
        fun onConnected(actualUdpPort: Int)
        fun onFrameReady(frame: CompleteFrame)
        fun onDisconnected(reason: String)
        fun getPairingCode(): String?
    }

    private var tcpSocket: Socket? = null
    private var udpSocket: DatagramSocket? = null
    private var wsClient: OkHttpClient? = null
    private var webSocket: WebSocket? = null
    @Volatile
    private var isRunning = false
    private val reassembler = Reassembler()
    private val clientExecutor = Executors.newSingleThreadExecutor()
    private val writeExecutor = Executors.newSingleThreadExecutor()

    fun start() {
        isRunning = true
        clientExecutor.submit {
            runConnection()
        }
    }

    private fun runConnection() {
        try {
            // 1. Bind local UDP socket to get actual UDP port
            val udp = DatagramSocket(0)
            udp.soTimeout = 500
            udpSocket = udp
            val actualUdpPort = udp.localPort

            val isWan = !targetClientId.isNullOrEmpty()

            if (isWan) {
                // WAN Connection Handshake via WebSocket Signaling Server
                val publicAddr = StunHelper.queryStun(udp)
                
                val candidatesArray = org.json.JSONArray()
                // Add LAN candidates
                try {
                    val interfaces = NetworkInterface.getNetworkInterfaces()
                    while (interfaces.hasMoreElements()) {
                        val iface = interfaces.nextElement()
                        if (iface.isLoopback || !iface.isUp) continue
                        val addresses = iface.inetAddresses
                        while (addresses.hasMoreElements()) {
                            val addr = addresses.nextElement()
                            if (addr.isLoopbackAddress) continue
                            val ip = addr.hostAddress
                            val candType = if (addr is java.net.Inet6Address) "ipv6" else "lan"
                            val priority = if (candType == "lan") 100 else 90
                            candidatesArray.put(JSONObject().apply {
                                put("candidate_type", candType)
                                put("addr", if (addr is java.net.Inet6Address) "[$ip]:$actualUdpPort" else "$ip:$actualUdpPort")
                                put("priority", priority)
                            })
                        }
                    }
                } catch (e: Exception) {
                    e.printStackTrace()
                }

                // Add STUN public candidate
                if (publicAddr != null) {
                    candidatesArray.put(JSONObject().apply {
                        put("candidate_type", "public")
                        put("addr", "${publicAddr.address.hostAddress}:${publicAddr.port}")
                        put("priority", 80)
                    })
                }

                val wsQueue = LinkedBlockingQueue<String>()
                var wsError: String? = null
                val client = OkHttpClient.Builder()
                    .readTimeout(0, TimeUnit.MILLISECONDS)
                    .build()
                wsClient = client

                val request = Request.Builder().url(hostIp).build()
                val listener = object : WebSocketListener() {
                    override fun onMessage(webSocket: WebSocket, text: String) {
                        wsQueue.put(text)
                    }
                    
                    override fun onFailure(webSocket: WebSocket, t: Throwable, response: Response?) {
                        wsError = t.message ?: "WebSocket failure"
                        wsQueue.put("ERROR")
                    }
                    
                    override fun onClosed(webSocket: WebSocket, code: Int, reason: String) {
                        wsQueue.put("CLOSED")
                    }
                }

                val ws = client.newWebSocket(request, listener)
                webSocket = ws

                // 1. Send Player Registration
                val regMsg = JSONObject().apply {
                    put("type", "register_player")
                    put("client_id", targetClientId)
                    put("pairing_code", pairingCode)
                }
                ws.send(regMsg.toString())

                // 2. Wait for registration success
                var registrationConfirmed = false
                while (isRunning) {
                    val msgStr = wsQueue.poll(5, TimeUnit.SECONDS) ?: throw Exception("Timeout waiting for signaling registration")
                    if (msgStr == "ERROR") throw Exception(wsError ?: "WebSocket connection failed")
                    if (msgStr == "CLOSED") throw Exception("Signaling connection closed prematurely")
                    
                    val msg = JSONObject(msgStr)
                    val type = msg.optString("type")
                    if (type == "registration_success") {
                        registrationConfirmed = true
                        break
                    } else if (type == "registration_failed") {
                        throw Exception("Registration failed: " + msg.optString("reason", "Unknown reason"))
                    }
                }
                if (!registrationConfirmed) throw Exception("Failed to confirm registration")

                // 3. Send JoinRequest (Offer)
                val clientId = UUID.randomUUID().toString()
                val hostname = android.os.Build.MODEL
                val joinRequest = JSONObject().apply {
                    put("type", "join_request")
                    put("client_id", clientId)
                    put("display_name", hostname)
                    put("version", "1.1.0")
                    put("udp_port", actualUdpPort)
                    put("candidates", candidatesArray)
                }

                val b64Offer = Base64.encodeToString(joinRequest.toString().toByteArray(Charsets.UTF_8), Base64.NO_WRAP)
                val offerMsg = JSONObject().apply {
                    put("type", "offer")
                    put("sdp", b64Offer)
                    put("candidates", candidatesArray)
                }
                ws.send(offerMsg.toString())

                // 4. Wait for Host SDP Answer
                var hostResponse: JSONObject? = null
                while (isRunning) {
                    val msgStr = wsQueue.poll(10, TimeUnit.SECONDS) ?: throw Exception("Timeout waiting for host SDP answer")
                    if (msgStr == "ERROR") throw Exception(wsError ?: "WebSocket connection failed")
                    if (msgStr == "CLOSED") throw Exception("Signaling connection closed prematurely")
                    
                    val msg = JSONObject(msgStr)
                    if (msg.optString("type") == "answer") {
                        val sdpB64 = msg.getString("sdp")
                        val decodedSdp = String(Base64.decode(sdpB64, Base64.DEFAULT), Charsets.UTF_8)
                        hostResponse = JSONObject(decodedSdp)
                        break
                    }
                }
                if (hostResponse == null) throw Exception("Did not receive host SDP answer")
                if (hostResponse.optString("type") == "join_rejected") {
                    throw Exception("Connection rejected by host: " + hostResponse.optString("reason", "Unknown reason"))
                }

                val hostCandidates = hostResponse.optJSONArray("candidates")
                val targetHostsList = mutableListOf<InetSocketAddress>()
                if (hostCandidates != null) {
                    for (i in 0 until hostCandidates.length()) {
                        val cand = hostCandidates.getJSONObject(i)
                        val addrStr = cand.getString("addr")
                        val cleanAddr = addrStr.trimStart('[').trimEnd(']')
                        val parts = cleanAddr.lastIndexOf(':')
                        if (parts != -1) {
                            val ip = cleanAddr.substring(0, parts).trimEnd(']')
                            val port = cleanAddr.substring(parts + 1).toInt()
                            try {
                                targetHostsList.add(InetSocketAddress(InetAddress.getByName(ip), port))
                            } catch (e: Exception) {
                                e.printStackTrace()
                            }
                        }
                    }
                }

                // Start UDP Hole Punching Loop
                Thread {
                    try {
                        for (probe in 0 until 10) {
                            if (!isRunning) break
                            for (addr in targetHostsList) {
                                val ping = ByteArray(16)
                                ByteBuffer.wrap(ping).order(ByteOrder.LITTLE_ENDIAN).putInt(0x4C524350)
                                ping[4] = 1.toByte() // Probe/Ping
                                val packet = DatagramPacket(ping, ping.size, addr.address, addr.port)
                                udp.send(packet)
                            }
                            Thread.sleep(10)
                        }
                        
                        while (isRunning) {
                            for (addr in targetHostsList) {
                                val ping = ByteArray(16)
                                ByteBuffer.wrap(ping).order(ByteOrder.LITTLE_ENDIAN).putInt(0x4C524350)
                                ping[4] = 1.toByte() // Probe/Ping
                                val packet = DatagramPacket(ping, ping.size, addr.address, addr.port)
                                udp.send(packet)
                            }
                            Thread.sleep(2000)
                        }
                    } catch (e: Exception) {
                        e.printStackTrace()
                    }
                }.start()

                callback.onConnected(actualUdpPort)

                // Start UDP receive loop
                Thread {
                    runUdpReceive(udp)
                }.start()

                // Read WebSocket message stream for disconnect signals
                while (isRunning) {
                    val msgStr = wsQueue.take()
                    if (msgStr == "ERROR" || msgStr == "CLOSED") {
                        break
                    }
                    val msg = JSONObject(msgStr)
                    when (msg.optString("type")) {
                        "disconnect" -> {
                            callback.onDisconnected(msg.optString("reason", "Host disconnected"))
                            break
                        }
                        "stream_stopped" -> {
                            callback.onDisconnected("Stream stopped: " + msg.optString("reason", "No reason"))
                            break
                        }
                        "peer_disconnected" -> {
                            callback.onDisconnected("Signaling peer disconnected")
                            break
                        }
                    }
                }
            } else {
                // Direct LAN IP Connection
                // Connect to PC via TCP
                val tcp = Socket(hostIp, controlPort)
                tcp.tcpNoDelay = true
                tcpSocket = tcp

                val writer = BufferedWriter(OutputStreamWriter(tcp.getOutputStream(), "UTF-8"))
                val reader = BufferedReader(InputStreamReader(tcp.getInputStream(), "UTF-8"))

                // 3. Send JoinRequest
                val clientId = UUID.randomUUID().toString()
                val hostname = android.os.Build.MODEL
                val joinRequest = JSONObject().apply {
                    put("type", "join_request")
                    put("client_id", clientId)
                    put("display_name", hostname)
                    put("version", "1.1.0")
                    put("udp_port", actualUdpPort)
                }
                writer.write(joinRequest.toString() + "\n")
                writer.flush()

                // 4. Read response
                val firstLine = reader.readLine() ?: throw Exception("Host closed connection during handshake")
                val firstMsg = JSONObject(firstLine)
                val type = firstMsg.optString("type")
                
                if (type == "join_accepted") {
                    // Accepted directly
                } else if (type == "pairing_required") {
                    val challenge = firstMsg.getString("challenge")
                    val code = callback.getPairingCode() ?: ""
                    val hmacStr = computeHmacSha256(code, challenge)
                    val reply = JSONObject().apply {
                        put("type", "pairing_code")
                        put("hmac", hmacStr)
                    }
                    writer.write(reply.toString() + "\n")
                    writer.flush()

                    // Read final accept/reject
                    val secondLine = reader.readLine() ?: throw Exception("Host closed after HMAC verification")
                    val secondMsg = JSONObject(secondLine)
                    if (secondMsg.optString("type") != "join_accepted") {
                        throw Exception("Pairing rejected: " + secondMsg.optString("reason", "Unknown reason"))
                    }
                } else if (type == "join_rejected") {
                    throw Exception("Connection rejected by host: " + firstMsg.optString("reason", "Unknown reason"))
                } else {
                    throw Exception("Unexpected handshake message: $firstLine")
                }

                callback.onConnected(actualUdpPort)

                // Start UDP receive loop
                Thread {
                    runUdpReceive(udp)
                }.start()

                // Read TCP stream for disconnect signals
                while (isRunning) {
                    val line = reader.readLine() ?: break
                    val msg = JSONObject(line)
                    when (msg.optString("type")) {
                        "disconnect" -> {
                            callback.onDisconnected(msg.optString("reason", "Host disconnected"))
                            break
                        }
                        "stream_stopped" -> {
                            callback.onDisconnected("Stream stopped: " + msg.optString("reason", "No reason"))
                            break
                        }
                    }
                }
            }

        } catch (e: Exception) {
            if (isRunning) {
                callback.onDisconnected(e.message ?: "Connection error")
            }
        } finally {
            close()
        }
    }

    private fun runUdpReceive(socket: DatagramSocket) {
        val buffer = ByteArray(2048)
        val packet = DatagramPacket(buffer, buffer.size)
        while (isRunning) {
            try {
                socket.receive(packet)
                
                // Check if RTCP probe packet
                if (packet.length >= 16) {
                    val rtcpMagic = ByteBuffer.wrap(buffer, 0, 4).order(ByteOrder.LITTLE_ENDIAN).int
                    if (rtcpMagic == 0x4C524350) { // "LRCP"
                        val type = buffer[4]
                        if (type == 1.toByte()) { // Probe
                            // Echo back Ack
                            val ack = ByteArray(16)
                            ByteBuffer.wrap(ack).order(ByteOrder.LITTLE_ENDIAN).putInt(0x4C524350)
                            ack[4] = 2.toByte() // ACK
                            System.arraycopy(buffer, 8, ack, 8, 8)
                            val replyPacket = DatagramPacket(ack, ack.size, packet.address, packet.port)
                            socket.send(replyPacket)
                        }
                        continue
                    }
                }

                val rtp = RtpPacket.fromBytes(buffer, packet.length)
                if (rtp != null) {
                    val frame = reassembler.feed(rtp)
                    if (frame != null) {
                        callback.onFrameReady(frame)
                    }
                }
            } catch (e: SocketTimeoutException) {
                // Ignore timeout and check if still running
            } catch (e: Exception) {
                if (isRunning) {
                    e.printStackTrace()
                }
            }
        }
    }

    fun sendInputEvent(event: JSONObject) {
        if (!isRunning) return
        writeExecutor.submit {
            try {
                val ws = webSocket
                if (ws != null) {
                    val inputEvent = JSONObject().apply {
                        put("type", "input_event")
                        put("event", event)
                    }
                    ws.send(inputEvent.toString())
                } else {
                    val socket = tcpSocket ?: return@submit
                    val writer = BufferedWriter(OutputStreamWriter(socket.getOutputStream(), "UTF-8"))
                    val inputEvent = JSONObject().apply {
                        put("type", "input_event")
                        put("event", event)
                    }
                    writer.write(inputEvent.toString() + "\n")
                    writer.flush()
                }
            } catch (e: Exception) {
                e.printStackTrace()
            }
        }
    }

    fun close() {
        isRunning = false
        try {
            tcpSocket?.close()
        } catch (e: Exception) {}
        tcpSocket = null
        try {
            webSocket?.close(1000, "Normal closure")
        } catch (e: Exception) {}
        webSocket = null
        try {
            udpSocket?.close()
        } catch (e: Exception) {}
        udpSocket = null
    }

    private fun computeHmacSha256(key: String, dataB64: String): String {
        val challengeBytes = Base64.decode(dataB64, Base64.DEFAULT)
        val mac = Mac.getInstance("HmacSHA256")
        val secretKey = SecretKeySpec(key.toByteArray(charset("UTF-8")), "HmacSHA256")
        mac.init(secretKey)
        val result = mac.doFinal(challengeBytes)
        return Base64.encodeToString(result, Base64.NO_WRAP)
    }
}

class MultiIpConnector(
    private val ips: List<String>,
    private val port: Int,
    private val pairingCode: String?,
    private val callback: NetworkClient.NetworkCallback
) {
    private var successfulClient: NetworkClient? = null
    private val activeClients = mutableListOf<NetworkClient>()
    private val lock = Any()
    private var failedCount = 0
    @Volatile
    private var isStarted = false

    fun start(onSuccess: (NetworkClient) -> Unit, onFailure: (String) -> Unit) {
        if (ips.isEmpty()) {
            onFailure("No IP addresses available to connect")
            return
        }
        isStarted = true
        for (ip in ips) {
            val client = NetworkClient(ip, port, object : NetworkClient.NetworkCallback {
                override fun onConnected(actualUdpPort: Int) {
                    synchronized(lock) {
                        if (successfulClient == null) {
                            successfulClient = activeClients.find { it.hostIp == ip }
                            if (successfulClient != null) {
                                callback.onConnected(actualUdpPort)
                                onSuccess(successfulClient!!)
                                for (c in activeClients) {
                                    if (c != successfulClient) {
                                        c.close()
                                    }
                                }
                            }
                        }
                    }
                }

                override fun onFrameReady(frame: CompleteFrame) {
                    callback.onFrameReady(frame)
                }

                override fun onDisconnected(reason: String) {
                    synchronized(lock) {
                        failedCount++
                        if (failedCount == ips.size && successfulClient == null) {
                            onFailure("Failed to connect to any of the host IP addresses: " + ips.joinToString(", "))
                        }
                        if (successfulClient != null && successfulClient?.hostIp == ip) {
                            callback.onDisconnected(reason)
                        }
                    }
                }

                override fun getPairingCode(): String? {
                    return pairingCode
                }
            })
            synchronized(lock) {
                if (isStarted) {
                    activeClients.add(client)
                    client.start()
                }
            }
        }
    }

    fun close() {
        synchronized(lock) {
            isStarted = false
            for (c in activeClients) {
                c.close()
            }
            activeClients.clear()
            successfulClient = null
        }
    }
}
