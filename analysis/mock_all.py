#!/usr/bin/env python3
"""Comprehensive mock Telegram API test: every implemented command."""
import json
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

CHAT = {"id": -1002112203037, "type": "supergroup", "title": "QinaaEye"}
ADMIN = {"id": 777001, "is_bot": False, "first_name": "TestAdmin", "username": "testadmin"}
TARGET = {"id": 999002, "is_bot": False, "first_name": "Member", "username": "member999"}

CMDS = [
    "/start", "/ping", "/id", "/help", "/help moderation", "/help content",
    "/lang id", "/lang en",
    "/ban 999002 spam", "/unban 999002", "/kick 999002", "/mute 999002", "/unmute 999002",
    "/warn 999002 spam", "/warns 999002", "/resetwarns 999002", "/rmwarn 999002",
    "/setwarnlimit 2", "/setwarnmode kick", "/setlog -1002112209999", "/logchannel",
    "/unsetlog", "/tban 999002 1h spam", "/restrict 999002", "/unrestrict 999002",
    "/dban 999002", "/dkick 999002", "/banlist", "/baninfo 999002", "/sban 999002", "/skick 999002",
    "/save hello Hello note content", "/get hello", "/notes", "/clear hello",
    "/save hello Hello note content", "/filter promo check this filter", "/filters", "/stop promo",
    "/filter promo check this filter", "/setrules be nice", "/rules", "/resetrules",
    "/setwelcome Welcome {name}", "/welcome", "/resetwelcome", "/setgoodbye Bye {name}",
    "/goodbye", "/resetgoodbye",
    "/lock links", "/locks", "/locktypes", "/unlock links",
    "/addblacklist badword delete spam", "/blacklists", "/rmblacklist badword",
    "/setflood 5", "/flood", "/setflood 0",
    "/captcha on", "/captchamode text", "/captchatime 5", "/captchamaxattempts 2",
    "/captchaaction kick", "/captcha off",
    "/disable ping", "/disabled", "/enable ping",
    "/adminlist", "/invitelink", "/setgtitle QinaaEye", "/setgdesc test description",
    "/reports", "/newfed FedTest", "/fedinfo", "/joinfed testfed1", "/fedinfo",
    "/fban 999002 fed reason", "/fbanlist", "/unfban 999002", "/leavefed",
]
REPLY_CMDS = ["/pin", "/unpin", "/purge", "/del", "/report spam", "/warn"]

_sent_index = 0
_log = open("/root/ferris-rs/analysis/mock_all_sent.log", "a")


def cmd_update(uid, text, msg_id, reply=False):
    ent = {"type": "bot_command", "offset": 0, "length": len(text.split()[0])}
    m = {
        "message_id": msg_id,
        "date": int(time.time()),
        "chat": CHAT,
        "from": ADMIN,
        "text": text,
        "entities": [ent],
    }
    if reply:
        m["reply_to_message"] = {
            "message_id": msg_id - 2,
            "date": int(time.time()),
            "chat": CHAT,
            "from": TARGET,
            "text": "reported message",
            "entities": [],
        }
    return {"update_id": uid, "message": m}


UPDATES = []
uid = 1
mid = 2000
for c in CMDS:
    UPDATES.append(cmd_update(uid, c, mid))
    uid += 1
    mid += 1
for c in REPLY_CMDS:
    UPDATES.append(cmd_update(uid, c, mid, reply=True))
    uid += 1
    mid += 1


def member(status):
    return {
        "status": status,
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
            result = member("administrator")
        elif method == "getchatadministrators":
            result = [member("administrator")]
        elif method == "sendmessage":
            data = json.loads(raw)
            _log.write(json.dumps({"method": "sendMessage", "text": data.get("text")}) + "\n")
            _log.flush()
            result = {"message_id": 900 + _sent_index, "date": int(time.time()),
                      "chat": CHAT, "text": data.get("text", "")}
        elif method == "exportchatinvitelink":
            result = "https://t.me/+mockinvite"
        else:
            result = True
        body = json.dumps({"ok": True, "result": result}).encode()
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)


if __name__ == "__main__":
    ThreadingHTTPServer(("127.0.0.1", 18082), H).serve_forever()
