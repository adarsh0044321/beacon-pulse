import asyncio
import json
import logging
import sys
import time
import secrets

logging.basicConfig(
    level=logging.INFO,
    format="%(asctime)s [%(levelname)s] %(message)s",
    handlers=[logging.StreamHandler(sys.stdout)]
)
logger = logging.getLogger("SignalingServer")

# Maps client_id -> {
#   "host": websocket,
#   "player": websocket_or_None,
#   "pairing_code": str,
#   "token": 128_bit_hex_token,
#   "created_at": float_timestamp,
#   "last_heartbeat": float_timestamp,
#   "used": bool
# }
sessions = {}

# Maps websocket -> (client_id, role)
connections = {}

async def cleanup_session(cid, reason=""):
    if cid in sessions:
        session = sessions.pop(cid)
        logger.info(f"Cleaning up session {cid}. Reason: {reason}")
        
        # Close host websocket
        host_ws = session.get("host")
        if host_ws:
            connections.pop(host_ws, None)
            try:
                await host_ws.close()
            except Exception:
                pass
                
        # Close host_proxy websocket
        host_proxy = session.get("host_proxy")
        if host_proxy:
            connections.pop(host_proxy, None)
            try:
                await host_proxy.close()
            except Exception:
                pass

        # Close player websocket
        player_ws = session.get("player")
        if player_ws:
            connections.pop(player_ws, None)
            try:
                await player_ws.send(json.dumps({"type": "peer_disconnected"}))
                await player_ws.close()
            except Exception:
                pass

async def session_timeout_loop():
    while True:
        await asyncio.sleep(5)
        now = time.time()
        expired_sessions = []
        for cid, session in list(sessions.items()):
            # 5-minute initial connection timeout if player hasn't joined
            if session["player"] is None and (now - session["created_at"]) > 300:
                expired_sessions.append((cid, "Session expired (5 min)"))
            # 30-second heartbeat timeout
            elif (now - session["last_heartbeat"]) > 30:
                expired_sessions.append((cid, "Heartbeat timeout (30s)"))
                
        for cid, reason in expired_sessions:
            await cleanup_session(cid, reason)

SIGNALING_TYPES = {
    "register_host",
    "register_player",
    "offer",
    "answer",
    "heartbeat",
}

async def handler(websocket, path="/"):
    logger.info(f"New connection established from {websocket.remote_address}")
    try:
        async for message in websocket:
            is_signaling_json = False
            data = None
            try:
                data = json.loads(message)
                if isinstance(data, dict) and data.get("type") in SIGNALING_TYPES:
                    is_signaling_json = True
            except (json.JSONDecodeError, TypeError):
                pass

            if not is_signaling_json:
                conn_info = connections.get(websocket)
                if conn_info:
                    cid, role = conn_info
                    session = sessions.get(cid)
                    if session:
                        peer_ws = None
                        if role == "player":
                            peer_ws = session.get("host_proxy")
                        elif role == "host_proxy":
                            peer_ws = session.get("player")
                        
                        if peer_ws:
                            try:
                                await peer_ws.send(message)
                            except Exception as e:
                                logger.error(f"Error proxying message from {role} to peer: {e}")
                        continue
                logger.warning(f"Discarding unroutable message: {message[:100]}")
                continue

            msg_type = data.get("type")

            logger.info(f"Received message type '{msg_type}' from {websocket.remote_address}")

            if msg_type == "register_host":
                client_id = data.get("client_id") or data.get("pairing_code")
                code = data.get("pairing_code")
                if not client_id or not code:
                    await websocket.send(json.dumps({"type": "registration_failed", "reason": "Missing client_id or pairing_code"}))
                    continue

                if client_id in sessions:
                    # Clean up old session if active but same client_id is re-registered
                    logger.warning(f"Client ID {client_id} already registered. Evicting old session.")
                    await cleanup_session(client_id, "Re-registration")

                token = secrets.token_hex(16) # 128-bit secure session token
                now = time.time()
                sessions[client_id] = {
                    "host": websocket,
                    "player": None,
                    "pairing_code": code,
                    "token": token,
                    "created_at": now,
                    "last_heartbeat": now,
                    "used": False
                }
                connections[websocket] = (client_id, "host")
                logger.info(f"Host successfully registered Client ID: {client_id} with pairing code: {code}")
                await websocket.send(json.dumps({
                    "type": "registration_success",
                    "role": "host",
                    "session_token": token
                }))

            elif msg_type == "register_player":
                client_id = data.get("client_id") or data.get("pairing_code")
                code = data.get("pairing_code")
                if not client_id or not code:
                    await websocket.send(json.dumps({"type": "registration_failed", "reason": "Missing client_id or pairing_code"}))
                    continue

                if client_id not in sessions:
                    logger.warning(f"Player tried to register for inactive client ID: {client_id}")
                    await websocket.send(json.dumps({"type": "registration_failed", "reason": "Client ID not found"}))
                    continue

                session = sessions[client_id]
                if session.get("pairing_code") and session["pairing_code"] != code:
                    logger.warning(f"Invalid pairing code {code} for Client ID: {client_id}")
                    await websocket.send(json.dumps({"type": "registration_failed", "reason": "Invalid pairing code"}))
                    continue

                if session["used"]:
                    logger.warning(f"Player tried to register for already used session: {client_id}")
                    await websocket.send(json.dumps({"type": "registration_failed", "reason": "Session already used"}))
                    continue

                if time.time() - session["created_at"] > 300:
                    logger.warning(f"Player tried to register for expired session: {client_id}")
                    await websocket.send(json.dumps({"type": "registration_failed", "reason": "Session expired"}))
                    continue

                if session["player"] is not None:
                    logger.warning(f"Player already connected to session: {client_id}")
                    await websocket.send(json.dumps({"type": "registration_failed", "reason": "Host session full"}))
                    continue

                session["player"] = websocket
                connections[websocket] = (client_id, "player")
                logger.info(f"Player successfully registered for Client ID: {client_id}")
                await websocket.send(json.dumps({"type": "registration_success", "role": "player"}))

            elif msg_type == "offer":
                # Forward SDP Offer and Candidates from Player to Host
                cid = connections.get(websocket, (None, None))[0]
                if not cid or cid not in sessions:
                    continue
                session = sessions[cid]
                host_ws = session["host"]
                if host_ws:
                    logger.info(f"Forwarding SDP Offer for session {cid} from player to host")
                    await host_ws.send(json.dumps({
                        "type": "offer",
                        "session_token": session["token"],
                        "sdp": data.get("sdp"),
                        "candidates": data.get("candidates", [])
                    }))

            elif msg_type == "answer":
                # Forward SDP Answer and Candidates from Host to Player (Validate Token)
                token = data.get("session_token")
                session_found = None
                cid_found = None
                for cid, s in sessions.items():
                    if s["token"] == token:
                        session_found = s
                        cid_found = cid
                        break

                if not session_found:
                    logger.warning(f"No session found for token: {token}")
                    continue

                player_ws = session_found["player"]
                if player_ws:
                    logger.info(f"Forwarding SDP Answer for session {cid_found} from host to player")
                    await player_ws.send(json.dumps({
                        "type": "answer",
                        "sdp": data.get("sdp"),
                        "candidates": data.get("candidates", [])
                    }))
                    # Save the answer connection as host_proxy
                    connections[websocket] = (cid_found, "host_proxy")
                    session_found["host_proxy"] = websocket
                    # Mark session as used (single-use constraint)
                    session_found["used"] = True

            elif msg_type == "heartbeat":
                # Handle host heartbeat to prevent inactivity timeout
                cid = connections.get(websocket, (None, None))[0]
                if not cid or cid not in sessions:
                    continue
                session = sessions[cid]
                
                token = data.get("session_token")
                if token == session["token"]:
                    session["last_heartbeat"] = time.time()
                    debug_msg = f"Heartbeat received for session {cid}"
                    # logger.debug(debug_msg)

    except Exception as e:
        logger.error(f"Connection error: {e}")
    finally:
        # Cleanup connection
        if websocket in connections:
            cid, role = connections.pop(websocket)
            logger.info(f"Connection closed for {websocket.remote_address} (role={role}, client_id={cid})")
            if cid in sessions:
                session = sessions[cid]
                if role == "host":
                    # Host disconnected -> close session completely
                    await cleanup_session(cid, "Host socket closed")
                elif role == "host_proxy":
                    session["host_proxy"] = None
                    await cleanup_session(cid, "Host proxy socket closed")
                elif role == "player":
                    # Player disconnected -> inform host, allow reconnect or close if used
                    session["player"] = None
                    host_ws = session["host"]
                    if host_ws:
                        try:
                            await host_ws.send(json.dumps({"type": "peer_disconnected"}))
                        except Exception:
                            pass
                    if session["used"]:
                        # If session was already established and player left, clean up
                        await cleanup_session(cid, "Player disconnected after session established")

async def main():
    import argparse
    parser = argparse.ArgumentParser(description="Beacon-Pulse Signaling Server")
    parser.add_argument("--port", type=int, default=8080, help="Port to bind (default: 8080)")
    parser.add_argument("--host", type=str, default="0.0.0.0", help="Host address to bind (default: 0.0.0.0)")
    args = parser.parse_args()

    try:
        import websockets
    except ImportError:
        logger.error("The 'websockets' library is required to run the signaling server.")
        logger.error("Please install it using: pip install websockets")
        sys.exit(1)

    asyncio.create_task(session_timeout_loop())

    async with websockets.serve(handler, args.host, args.port):
        logger.info(f"Signaling server running on ws://{args.host}:{args.port}")
        await asyncio.Future()  # run forever

if __name__ == "__main__":
    try:
        asyncio.run(main())
    except KeyboardInterrupt:
        logger.info("Signaling server stopped")
