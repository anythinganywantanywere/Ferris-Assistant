#!/usr/bin/env python3
"""Mock Telegram API: remaining Ferris commands + watcher behaviour."""
import json
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

CHAT = {"id": -1002112203037, "type": "supergroup", "title": "QinaaEye"}
ADMIN = {"id": 777001, "is_bot": False, "first_name": "TestAdmin", "username": "testadmin"}
TARGET = {"id": 999002, "is_bot": False, "first_name": "Member", "username": "member999"}

UPDATES = []
uid = 1
mid = 4000


def msg_update(text=None, sender=ADMIN, sticker=None, join=False, reply_text=None):
    global uid, mid
    m = {"message_id": mid, "date": int(time.time()), "chat": CHAT, "from": sender}
    if text is not None:
        m["text"] = text
        if text.startswith("/"):
            m["entities"] = [{"type": "bot_command", "offset": 0, "length": len(text.split()[0])}]
    if sticker is not None:
        m["sticker"] = {"file_id": sticker, "file_unique_id": "u1", "type": "regular",
                        "width": 512, "height": 512, "is_animated": False, "is_video": False}
    if join:
        m["new_chat_members"] = [TARGET]
    if reply_text is not None:
        m["reply_to_message"] = {"message_id": mid - 1, "date": int(time.time()),
                                 "chat": CHAT, "from": ADMIN, "text": reply_text}
    uid += 1
    mid += 1
    return {"update_id": uid - 1, "message": m}


UPDATES = [
    msg_update("/permissions"),
    msg_update("/setpermissions restricted"),
    msg_update("/setfloodmode mute 30"),
    msg_update("/settings"),
    msg_update("/export"),
    msg_update("/addreaction hello 🎉"),
    msg_update("/addblsticker CAADAGTEST"),
    msg_update("/cleanservice on"),
    msg_update("/setflood 1"),
    msg_update("/chatlist"),
    msg_update("hello there", sender=TARGET),
    msg_update(sticker="CAADAGTEST", sender=TARGET),
    msg_update("flood one", sender=TARGET),
    msg_update("flood two", sender=TARGET),
    msg_update(join=True, sender=TARGET),
    msg_update("/broadcast hi all"),
    msg_update('/import {"notes":[{"name":"impnote","content":"imported body"}],"rules":"imported rules"}'),
    msg_update("/import", reply_text='{"notes":[{"name":"impnote2","content":"from reply"}]}'),
]

_sent_index = 0
_log = open("/root/ferris-rs/analysis/mock_more_sent.log", "a")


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


CHAT_FULL = {
    "id": CHAT["id"], "type": "supergroup", "title": "QinaaEye",
    "accent_color_id": 0, "max_reaction_count": 11,
    "accepted_gift_types": {"unlimited_gifts": True, "limited_gifts": True,
                            "unique_gifts": True, "premium_subscription": True},
    "has_hidden_members": False, "has_visible_history": True,
    "permissions": {
        "can_send_messages": True, "can_send_polls": True, "can_send_other_messages": True,
        "can_send_photos": True, "can_send_videos": True, "can_send_audios": True,
        "can_send_documents": True, "can_invite_users": True, "can_pin_messages": True,
        "can_change_info": True,
    },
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
        log_event = None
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
            if b"999002" in raw:
                result = {"status": "member", "user": TARGET}
            else:
                result = member()
        elif method == "getchatadministrators":
            result = [member()]
        elif method == "getchat":
            result = CHAT_FULL
        elif method == "sendmessage":
            data = json.loads(raw)
            log_event = ("sendMessage", data.get("text", ""))
            result = {"message_id": 900 + _sent_index, "date": int(time.time()),
                      "chat": CHAT, "text": data.get("text", "")}
        elif method in ("setmessagereaction", "deletemessage", "restrictchatmember",
                        "banchatmember", "unbanchatmember", "setchatpermissions"):
            log_event = (method, raw.decode("utf-8", "ignore")[:120])
            result = True
        else:
            result = True
        if log_event:
            _log.write(json.dumps({"method": log_event[0], "detail": log_event[1]}) + "\n")
            _log.flush()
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
    ThreadingHTTPServer(("127.0.0.1", 18084), H).serve_forever()
