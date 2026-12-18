## en — misc
start = Hi! I am FerrisAssistant, a group management bot.
id_format = user_id: {$a0}
    chat_id: {$a1}
    message_id: {$a2}
group_only = This command only works in groups.
bot_no_rights = I don't have permission to restrict members here.
reply_or_id = Reply to a message or pass a numeric user id.
self_target = You can't do that to yourself.
lang_usage = Usage: /lang en|id
lang_invalid = Unsupported language. Available: en, id
lang_set = Language set to {$a0}.
unmute_ok = Unmuted {$a0}.
no_warns = {$a0} has no warns.
bl_usage = Usage: /addblacklist &lt;word&gt; [delete|mute|ban|kick] [reason]
bl_added = Added '{$a0}' to blacklist.
bl_removed = Removed '{$a0}' from blacklist.
bl_not_found = Blacklist word '{$a0}' not found.
bl_none = Blacklist is empty.
bl_list = Blacklist: {$a0}
tban_ok = Temporarily banned {$a0} for {$a1}: {$a2}
restrict_ok = Restricted {$a0}.
unrestrict_ok = Unrestricted {$a0}.
duration_usage = Invalid duration. Use e.g. 30m, 2h, 1d, 1w.
desc_set = Chat description updated.
cap_setting_ok = Captcha {$a0} set to {$a1}.
tmute_ok = Muted {$a0} for {$a1}.
stopall_ok = Removed {$a0} filters.
sudo_only = This command is for sudo/dev users only.
owner_only = Only the bot owner can do that.
afk_set = AFK set: {$a0}
afk_off = Welcome back! AFK cleared.
afk_notice = {$a0} is AFK: {$a1}
cleaner_toggled = Cleaner {$a0} {$a1}.
pm_only = Use this command in private chat with me.
connect_usage = Usage: /connect &lt;chat_id&gt; (in PM)
connect_not_allowed = Connections are not allowed in that chat.
connect_ok = Connected to chat {$a0}.
disconnect_ok = Disconnected.
disconnect_none = No active connection.
connection_current = Connected to chat {$a0}.
connection_none = No active connection.
allowconnect_set = Connections {$a0}.
addreaction_usage = Usage: /addreaction &lt;keyword&gt; &lt;emoji&gt;
reaction_added = Reaction {$a0} → {$a1} added.
reaction_removed = Reaction removed.
reaction_missing = Reaction not found.
reactions_empty = No keyword reactions.
reactions_list = Reactions:
    {$a0}
reactions_cleared = Reactions cleared.
team_empty = Team is empty.
team_header = Team:
team_set = Updated team roles for {$a0}.
resetallwarns_ok = Reset {$a0} warn records.
clearall_ok = Deleted {$a0} notes.
privnote_ok = Note '{$a0}' private mode {$a1}.
about_text = ferris-rs — Rust port of the reference bot.
donate_text = Thank you for using the bot!
extend_text = See /help for the module list; /commands shows modules and commands.
stickerid_usage = Reply to a sticker with /stickerid.
markdownhelp_text = HTML formatting is supported in saved texts; use /help for commands.
toggle_ok = {$a0}: {$a1}
approval_count = Approved users: {$a0}
unapprove_ok = Unapproved {$a0}.
unapprove_none = {$a0} is not on the approved list.
unapproveall_ok = Removed {$a0} approved users.
spamsamples_count = Spam samples: {$a0}
forgetspam_ok = Removed {$a0} spam samples.
spamsample_added = Saved as a spam sample and deleted the message.
tell_usage = Usage: /tell <user_id|@username> <message> (or reply to a message)
tell_ok = Message saved for {$a0}.
recurring_usage = Usage: /recurring <seconds (min 60)> <text> (or reply to a message)
recurring_ok = Repeating this message every {$a0} seconds.
reset_ok = Chat moderation settings have been reset.
web_usage = Usage: {$a0}
web_none = Nothing found.
web_error = Lookup failed. Try again later.
zombies_none = No inactive users found.
spam_alert_title = 🚫 Spam removed ({$a0})
spam_alert_body = From: <a href="tg://user?id={$a0}">{$a1}</a>
    <blockquote>{$a2}</blockquote>
spam_btn_ham = Not spam
spam_btn_dismiss = Dismiss
spam_alert_expired = This alert has expired.
spam_alert_dismissed = Alert dismissed.
spam_marked_ham = Marked as ham — the filter learned from it.
logcat_unknown = Unknown log category. Use: settings, admin, user, automated, reports, other, warns.
forgetspam_usage = Usage: /forgetspam [id] — without an id every sample is removed.
forgetspam_one_ok = Removed sample #{$a0}.
forgetspam_one_none = No sample #{$a0} in this chat.
spam_btn_ban = Ban sender
spam_alert_banned = Sender banned.
spamsamples_header = Spam samples (newest first):
spamsamples_footer = Remove one with /forgetspam <id>.
settings_toggles = Toggles:
nightmode_status = nightmode: {$a0} — {$a1} → {$a2}, locks: {$a3}
nightmode_usage = Usage: /nightmode [on|off] or /nightmode <HH:MM> <HH:MM> [locks]
nightmode_set = Night mode {$a0} → {$a1}, locking: {$a2}
probation_status = probation: {$a0} — duration {$a1}s
probation_usage = Usage: /probation [on|off] or /probation <duration like 12h>
probation_set = Probation enabled for {$a0} seconds.
digest_status = digest: {$a0} — destination: {$a1}
digest_usage = Usage: /digest [on|off|here|log]
digest_dest = Digest destination set to {$a0}.
digest_header = <b>Daily digest</b>
digest_body = messages today: {$a0}
    joins/leaves today: {$a1}/{$a2}
    messages total: {$a3}
    top commands: {$a4}
digest_no_commands = no commands yet
automod_status = automod: {$a0}
    block links: {$a1}
    block forwards: {$a2}
    new members only: {$a3} ({$a4} days)
    allowed domains: {$a5}
automod_exempt_add = {$a0} is now exempt from auto-mod.
automod_exempt_remove = {$a0} is no longer exempt from auto-mod.
automod_exempt_none = {$a0} was not on the exempt list.
automod_exempt_empty = The exempt list is empty.
welcomebtn_header = {$a0} buttons:
welcomebtn_remove_none = No button #{$a0}.
welcomebtn_removed = Button #{$a0} removed.
export_ok = Backup attached (settings, greetings, auto-mod, captcha, spam, logs).
top_header = <b>Top members</b> — {$a0}
top_empty = No messages counted yet today.
rank_line = {$a0}: #{$a1} today with {$a2} messages.
poll_usage = Usage: /poll <question> | <option> | <option> [| …]
poll_too_many = A poll can have at most 10 options.
purgeuser_ok = Deleted {$a1} recent messages from {$a0}.
purgeuser_none = No recent messages from {$a0} in my buffer.
greet_status = {$a0} auto-delete: {$a1} ({$a2}s)
greet_timer_set = {$a0} auto-delete set to {$a1} seconds (0 = off).
greet_usage = Usage: /greet [welcome|goodbye] [timer <seconds|off>|status]
backup_status = weekly backup: {$a0}
backup_sent = Backup sent.
backup_usage = Usage: /backup [on|off|now]
digest_peak = busiest hour: {$a0}
disable_unknown = Unknown command: /{$a0}
