#!/usr/bin/env python3
import json, time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
CHAT = {"id": -1002112203037, "type": "supergroup", "title": "QinaaEye"}
ADMIN = {"id": 777001, "is_bot": False, "first_name": "TestAdmin", "username": "testadmin"}
CMDS = "/dwarn 999002 spam /resetallwarns /setwarntime 2d /unbanall /dmute 999002 /smute 999002 /clearall /stickerid /disableable /disabledel ping /about /donate /extend /commands /markdownhelp /delflood /captchaclear /captchapending /reconnect /stat /privaterules /rulesbtn Read rules /resetrulesbutton /autoapprove /cleanwelcome /cleangoodbye /log /logcategories /nolog /antichannelpin /cleanlinked /admincache /clearadmincache /ephemeral /timezone Asia/Jakarta /approve 999002 good /approved /unapprove 999002 /unapproveall /approval /antiraid /raidtime 30 /raidactiontime 60 /autoantiraid 5 /chatfed /fedadmins /fednotif /fedreason /fedstat /fedsubs /subfed testfed4 /unsubfed testfed4 /myfeds /quietfed /renamefed NewName /setfedlog -100123 /unsetfedlog /feddemoteme /digest /nightmode /probation /spamdb /aispam /spamfilter /spam /spamsamples /forgetspam /blaction foo mute /remallbl /banme /kickme".split(" /")
CMDS=["/"+c.strip() for c in CMDS]
REPLIES=["/purgefrom","/purgeto","/permapin"]
UPDATES=[]
def msg(from_user, text, reply=None, mid=8000):
    m={"message_id": mid+len(UPDATES), "date": int(time.time()), "chat": CHAT, "from": from_user,
       "text": text, "entities":[{"type":"bot_command","offset":0,"length":len(text.split()[0])}] if text.startswith('/') else []}
    if reply is not None:
        m["reply_to_message"]=reply
    return {"update_id": 500+len(UPDATES), "message": m}
ADMIN = {"id": 777001, "is_bot": False, "first_name": "TestAdmin", "username": "testadmin"}
MEMBER = {"id": 999002, "is_bot": False, "first_name": "Member", "username": "member999"}
spam_msg = {"message_id": 8999, "date": int(time.time()), "chat": CHAT, "from": MEMBER,
            "text": "buy cheap rayban sunglasses at my store"}
UPDATES.append(msg(ADMIN, "/spamfilter"))
UPDATES.append(msg(ADMIN, "/spam", reply=spam_msg))
UPDATES.append(msg(MEMBER, "BUY CHEAP RAYBAN SUNGLASSES AT MY STORE!!!"))
UPDATES.append(msg(MEMBER, "good morning everyone"))
UPDATES.append(msg(ADMIN, "/aispam"))
UPDATES.append(msg(MEMBER, "https://a.com https://b.com t.me/c spam spam"))
UPDATES.append(msg(ADMIN, "/aispam"))
for i in range(21):
    UPDATES.append(msg(MEMBER, f"flood message {i}"))
_sent_index = 0
_log = open("/root/alita-rs/analysis/mock_antispam_sent.log", "a")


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
            log_event = ("sendMessage", data.get("text", "")[:70] + " | KB:" + str(data.get("reply_markup", ""))[:200])
            result = {"message_id": 900 + _sent_index, "date": int(time.time()),
                      "chat": CHAT, "text": data.get("text", "")}
        elif method == "editmessagetext":
            data = json.loads(raw)
            log_event = ("editMessageText", data.get("text", "")[:70] + " | KB:" + str(data.get("reply_markup", ""))[:200])
            result = {"message_id": 900, "date": int(time.time()), "chat": CHAT, "text": data.get("text", "")}
        elif method == "answercallbackquery":
            log_event = ("answerCallbackQuery", raw.decode("utf-8", "ignore")[:80])
            result = True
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
    ThreadingHTTPServer(("127.0.0.1", 18086), H).serve_forever()
