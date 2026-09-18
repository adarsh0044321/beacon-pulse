package com.beaconpulse.player.network

import java.net.DatagramPacket
import java.net.DatagramSocket
import java.net.InetAddress
import java.net.InetSocketAddress
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.util.Random

object StunHelper {
    fun queryStun(socket: DatagramSocket, stunHost: String = "stun.l.google.com", stunPort: Int = 19302): InetSocketAddress? {
        try {
            val stunAddr = InetAddress.getByName(stunHost)
            
            // STUN Header: 20 bytes
            val request = ByteArray(20)
            // Message Type: Binding Request (0x0001)
            request[0] = 0x00
            request[1] = 0x01
            // Message Length: 0
            request[2] = 0x00
            request[3] = 0x00
            // Magic Cookie: 0x2112A442
            request[4] = 0x21
            request[5] = 0x12
            request[6] = 0xA4.toByte()
            request[7] = 0x42
            
            // Transaction ID: 12 random bytes
            val transactionId = ByteArray(12)
            Random().nextBytes(transactionId)
            System.arraycopy(transactionId, 0, request, 8, 12)
            
            val sendPacket = DatagramPacket(request, request.size, stunAddr, stunPort)
            socket.send(sendPacket)
            
            val response = ByteArray(1024)
            val recvPacket = DatagramPacket(response, response.size)
            
            // Save current timeout
            val oldTimeout = socket.soTimeout
            socket.soTimeout = 2500 // 2.5 seconds STUN timeout
            try {
                socket.receive(recvPacket)
            } finally {
                socket.soTimeout = oldTimeout
            }
            
            if (recvPacket.length < 20) return null
            
            // Validate Binding Success response (0x0101)
            val msgType = ((response[0].toInt() and 0xFF) shl 8) or (response[1].toInt() and 0xFF)
            if (msgType != 0x0101) return null
            
            // Validate Transaction ID matches
            for (i in 0 until 12) {
                if (response[8 + i] != transactionId[i]) return null
            }
            
            val length = ((response[2].toInt() and 0xFF) shl 8) or (response[3].toInt() and 0xFF)
            var pos = 20
            val limit = pos + length
            
            while (pos + 4 <= limit && pos + 4 <= recvPacket.length) {
                val attrType = ((response[pos].toInt() and 0xFF) shl 8) or (response[pos + 1].toInt() and 0xFF)
                val attrLen = ((response[pos + 2].toInt() and 0xFF) shl 8) or (response[pos + 3].toInt() and 0xFF)
                pos += 4
                
                if (pos + attrLen > recvPacket.length) break
                
                if (attrType == 0x0001) { // MAPPED-ADDRESS
                    if (attrLen >= 8) {
                        val family = response[pos + 1].toInt()
                        val port = ((response[pos + 2].toInt() and 0xFF) shl 8) or (response[pos + 3].toInt() and 0xFF)
                        if (family == 1) { // IPv4
                            val ipBytes = ByteArray(4)
                            System.arraycopy(response, pos + 4, ipBytes, 0, 4)
                            val ip = InetAddress.getByAddress(ipBytes)
                            return InetSocketAddress(ip, port)
                        }
                    }
                } else if (attrType == 0x0020) { // XOR-MAPPED-ADDRESS
                    if (attrLen >= 8) {
                        val family = response[pos + 1].toInt()
                        val xport = ((response[pos + 2].toInt() and 0xFF) shl 8) or (response[pos + 3].toInt() and 0xFF)
                        val port = xport xor 0x2112
                        if (family == 1) { // IPv4
                            val ipBytes = ByteArray(4)
                            val magicCookie = byteArrayOf(0x21, 0x12, 0xA4.toByte(), 0x42)
                            for (i in 0 until 4) {
                                ipBytes[i] = (response[pos + 4 + i].toInt() xor magicCookie[i].toInt()).toByte()
                            }
                            val ip = InetAddress.getByAddress(ipBytes)
                            return InetSocketAddress(ip, port)
                        }
                    }
                }
                
                pos += attrLen
                if (attrLen % 4 != 0) {
                    pos += 4 - (attrLen % 4) // 32-bit boundary alignment
                }
            }
        } catch (e: Exception) {
            e.printStackTrace()
        }
        return null
    }
}
