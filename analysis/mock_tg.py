#!/usr/bin/env python3
"""Mock Telegram Bot API for end-to-end handler tests (TELOXIDE_API_URL)."""
import json
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

CHAT = {"id": -1002112203037, "type": "supergroup", "title": "QinaaEye"}
ADMIN = {"id": 777001, "is_bot": False, "first_name": "TestAdmin", "username": "testadmin"}

def upd(uid, text, msg_id):
    return {
        "update_id": uid,
        "message": {
            "message_id": msg_id,
            "date": int(time.time()),
            "chat": CHAT,
            "from": ADMIN,
            "text": text,
            "entities": [{"type": "bot_command", "offset": 0, "length": len(text.split()[0])}],
        },
    }

UPDATES = [
    upd(1, "/ping", 101),
    upd(2, "/id", 102),
    upd(3, "/help", 103),
    upd(4, "/save hello Hello note content", 104),
    upd(5, "/get hello", 105),
    upd(6, "/filter promo check this filter", 106),
    upd(7, "/warn 999002 spamming", 107),
    upd(8, "/warns 999002", 108),
    upd(10, "/tban 999002 1d spamming", 110),
    upd(11, "/banlist", 111),
    upd(12, "/rmwarn 999002", 112),
    upd(13, "/reports", 113),
    upd(14, "/disabled", 114),
    upd(15, "/adminlist", 115),
    upd(16, "/captchamode text", 116),
    upd(17, "/captchatime 5", 117),
]
TEXT_UPDATE = {
    "update_id": 9,
    "message": {
        "message_id": 109,
        "date": int(time.time()),
        "chat": CHAT,
        "from": {"id": 999002, "is_bot": False, "first_name": "Member"},
        "text": "promo",
    },
}
_sent_index = 0
_sent_log = open("/root/ferris-rs/analysis/mock_sent.log", "a")


def member(status):
    base = {
        "status": status,
        "user": {"id": 9124731986, "is_bot": True, "first_name": "FerrisAssistant", "username": "ferrisassistant_bot"},
        "can_be_edited": False,
        "is_anonymous": False,
        "can_manage_chat": True,
        "can_delete_messages": True,
        "can_manage_video_chats": True,
        "can_restrict_members": True,
        "can_promote_members": True,
        "can_change_info": True,
        "can_invite_users": True,
        "can_post_stories": True,
        "can_edit_stories": True,
        "can_delete_stories": True,
    }
    return base


class H(BaseHTTPRequestHandler):
    def log_message(self, *a):
        pass

    def do_POST(self):
        self.handle_method()

    def do_GET(self):
        self.handle_method()

    def handle_method(self):
        global _sent_index
        path = self.path.split("?")[0]
        open("/root/ferris-rs/analysis/mock_paths.log","a").write(self.path+"\n")
        parts = [x for x in path.split("/") if x]
        method = (parts[-1] if parts else "").lower()
        length = int(self.headers.get("Content-Length") or 0)
        raw = self.rfile.read(length) if length else b""
        if method == "getme":
            result = {"id": 9124731986, "is_bot": True, "first_name": "FerrisAssistant",
                      "username": "ferrisassistant_bot", "can_join_groups": True,
                      "can_read_all_group_messages": False, "supports_inline_queries": False, "has_main_web_app": False}
        elif method == "deletewebhook":
            result = True
        elif method == "getwebhookinfo":
            result = {"url": "", "has_custom_certificate": False, "pending_update_count": 0}
        elif method == "getupdates":
            if _sent_index < len(UPDATES):
                result = [UPDATES[_sent_index]]
                _sent_index += 1
            elif _sent_index == len(UPDATES):
                result = [TEXT_UPDATE]
                _sent_index += 1
            else:
                result = []
                time.sleep(0.15)
        elif method == "getchatmember":
            result = member("administrator")
        elif method == "getchatadministrators":
            result = [member("administrator")]
        elif method == "sendmessage":
            data = json.loads(raw)
            _sent_log.write(json.dumps({"method": "sendmessage", "text": data.get("text")}) + "\n")
            _sent_log.flush()
            result = {"message_id": 900 + _sent_index, "date": int(time.time()), "chat": CHAT, "text": data.get("text", "")}
        elif method in ("banchatmember", "unbanchatmember", "restrictchatmember", "deletemessage",
                        "answercallbackquery", "editmessagetext"):
            if method != "deletemessage" and method != "answercallbackquery":
                pass
            result = True
        else:
            result = True
        body = json.dumps({"ok": True, "result": result}).encode()
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)


if __name__ == "__main__":
    ThreadingHTTPServer(("127.0.0.1", 18081), H).serve_forever()
