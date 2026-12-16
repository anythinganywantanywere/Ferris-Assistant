#!/usr/bin/env python3
"""Mock Telegram API: test Ferris-ported commands + disable enforcement."""
import json
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

CHAT = {"id": -1002112203037, "type": "supergroup", "title": "QinaaEye"}
ADMIN = {"id": 777001, "is_bot": False, "first_name": "TestAdmin", "username": "testadmin"}
TARGET = {"id": 999002, "is_bot": False, "first_name": "Member", "username": "member999"}

CMDS = [
    "/promote 999002", "/demote 999002", "/tmute 999002 30m", "/stopall",
    "/gban 999002 spam", "/gbanlist", "/ungban 999002",
    "/afk lunch", "/blsticker", "/addblsticker CAADAGTEST", "/blstickermode mute",
    "/rmblsticker CAADAGTEST", "/blacklistmode delete",
    "/cleanservice on", "/cleanbluetext on",
    "/connect -1002112203037", "/disconnect", "/connection", "/allowconnect on",
    "/fedpromote 999002", "/feddemote 999002", "/fedchat", "/fedrules", "/fedrules new fed rules", "/fedrules", "/delfed",
    "/me", "/setme hello bio", "/bio", "/info 999002", "/stats", "/chatinfo",
    "/teamusers", "/addsudo 999002", "/remsudo 999002", "/adddev 999002", "/remdev 999002",
    "/addreaction hello", "/reactions", "/removereaction hello", "/resetreactions",
    "/disable ping", "/ping", "/enable ping", "/ping",
    "/adminlist", "/lang en",
]
REPLY_CMDS = ["/title Boss", "s/hello/world/g"]

_sent_index = 0
_log = open("/root/ferris-rs/analysis/mock_ferris_sent.log", "a")


def upd(uid, text, msg_id, reply=False, reply_text="hello hello"):
    m = {
        "message_id": msg_id, "date": int(time.time()), "chat": CHAT, "from": ADMIN,
        "text": text,
    }
    if text.startswith("/") or text.startswith("s/"):
        m["entities"] = [{"type": "bot_command", "offset": 0, "length": len(text.split()[0])}]
    if reply:
        m["reply_to_message"] = {
            "message_id": msg_id - 1, "date": int(time.time()), "chat": CHAT,
            "from": TARGET, "text": reply_text,
        }
    return {"update_id": uid, "message": m}


UPDATES = []
uid, mid = 1, 3000
for c in CMDS:
    UPDATES.append(upd(uid, c, mid))
    uid += 1
    mid += 1
for c in REPLY_CMDS:
    UPDATES.append(upd(uid, c, mid, reply=True))
    uid += 1
    mid += 1


def member():
    return {
        "status": "administrator",
        "user": {"id": 9124731986, "is_bot": True, "first_name": "FerrisAssistant",
                 "username": "ferrisassistant_bot"},
        "can_be_edited": False, "is_anonymous": False, "can_manage_chat": True,
        "can_delete_messages": True, "can_manage_video_chats": True,
        "can_restrict_members": True, "can_promote_members": True,
        "can_change_info": True, "can_invite_users": True,
        "can_post_stories": True, "can_edit_stories": True, "can_delete_stories": True,
    }


class H(BaseHTTPRequestHandler):
    def log_message(self, *a):
        pass

    def do_POST(self):
        self.handle_method()

    def do_GET(self):
        self.handle_method()

    def handle_method(self):
        global _sent_index
        parts = [x for x in self.path.split("?")[0].split("/") if x]
        method = (parts[-1] if parts else "").lower()
        length = int(self.headers.get("Content-Length") or 0)
        raw = self.rfile.read(length) if length else b""
        if method == "getme":
            result = {"id": 9124731986, "is_bot": True, "first_name": "FerrisAssistant",
                      "username": "ferrisassistant_bot", "can_join_groups": True,
                      "can_read_all_group_messages": False, "supports_inline_queries": False,
                      "has_main_web_app": False}
        elif method == "deletewebhook":
            result = True
        elif method == "getwebhookinfo":
            result = {"url": "", "has_custom_certificate": False, "pending_update_count": 0}
        elif method == "getupdates":
            if _sent_index < len(UPDATES):
                result = [UPDATES[_sent_index]]
                _sent_index += 1
            else:
                result = []
                time.sleep(0.1)
        elif method == "getchatmember":
            result = member()
        elif method == "getchatadministrators":
            result = [member()]
        elif method == "sendmessage":
            data = json.loads(raw)
            _log.write(json.dumps({"text": data.get("text")}) + "\n")
            _log.flush()
            result = {"message_id": 900 + _sent_index, "date": int(time.time()),
                      "chat": CHAT, "text": data.get("text", "")}
        elif method == "getchat":
            result = {"id": CHAT["id"], "type": "supergroup", "title": "QinaaEye"}
        else:
            result = True
        body = json.dumps({"ok": True, "result": result}).encode()
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        try:
            self.wfile.write(body)
        except BrokenPipeError:
            pass


if __name__ == "__main__":
    ThreadingHTTPServer(("127.0.0.1", 18083), H).serve_forever()
