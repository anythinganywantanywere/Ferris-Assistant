## id — misc
start = Halo! Saya FerrisAssistant, bot manajemen grup.
id_format = user_id: {$a0}
    chat_id: {$a1}
    message_id: {$a2}
group_only = Command ini hanya untuk grup.
bot_no_rights = Saya tidak punya izin restrict member di sini.
reply_or_id = Balas pesan atau sertakan user id numerik.
self_target = Kamu tidak bisa menargetkan diri sendiri.
lang_usage = Pemakaian: /lang en|id
lang_invalid = Bahasa tidak didukung. Tersedia: en, id
lang_set = Bahasa diubah ke {$a0}.
unmute_ok = {$a0} di-unmute.
no_warns = {$a0} tidak punya warn.
bl_usage = Pemakaian: /addblacklist &lt;kata&gt; [delete|mute|ban|kick] [alasan]
bl_added = '{$a0}' ditambahkan ke blacklist.
bl_removed = '{$a0}' dihapus dari blacklist.
bl_not_found = Kata blacklist '{$a0}' tidak ditemukan.
bl_none = Blacklist kosong.
bl_list = Blacklist: {$a0}
tban_ok = {$a0} dibanned sementara {$a1}: {$a2}
restrict_ok = {$a0} direstriksi.
unrestrict_ok = {$a0} dibuka restriksinya.
duration_usage = Durasi tidak valid. Contoh: 30m, 2h, 1d, 1w.
desc_set = Deskripsi chat diperbarui.
cap_setting_ok = Captcha {$a0} diset ke {$a1}.
tmute_ok = {$a0} dimute selama {$a1}.
stopall_ok = {$a0} filter dihapus.
sudo_only = Command ini hanya untuk sudo/dev.
owner_only = Hanya owner bot yang bisa melakukan itu.
afk_set = AFK diset: {$a0}
afk_off = Selamat datang kembali! AFK dihapus.
afk_notice = {$a0} sedang AFK: {$a1}
cleaner_toggled = Cleaner {$a0} {$a1}.
pm_only = Pakai command ini di chat pribadi dengan saya.
connect_usage = Pemakaian: /connect &lt;chat_id&gt; (di PM)
connect_not_allowed = Koneksi tidak diizinkan di chat itu.
connect_ok = Terhubung ke chat {$a0}.
disconnect_ok = Terputus.
disconnect_none = Tidak ada koneksi aktif.
connection_current = Terhubung ke chat {$a0}.
connection_none = Tidak ada koneksi aktif.
allowconnect_set = Koneksi {$a0}.
addreaction_usage = Pemakaian: /addreaction &lt;kata&gt; &lt;emoji&gt;
reaction_added = Reaksi {$a0} → {$a1} ditambahkan.
reaction_removed = Reaksi dihapus.
reaction_missing = Reaksi tidak ditemukan.
reactions_empty = Belum ada reaksi kata kunci.
reactions_list = Reaksi:
    {$a0}
reactions_cleared = Reaksi dihapus semua.
team_empty = Tim kosong.
team_header = Tim:
team_set = Role tim {$a0} diperbarui.
resetallwarns_ok = {$a0} catatan warn direset.
clearall_ok = {$a0} note dihapus.
privnote_ok = Note '{$a0}' mode privat {$a1}.
about_text = ferris-rs — port Rust dari the reference bot.
donate_text = Terima kasih sudah memakai bot ini!
extend_text = Lihat /help untuk daftar modul; /commands menampilkan modul dan command.
stickerid_usage = Balas sticker dengan /stickerid.
markdownhelp_text = Format HTML didukung di teks tersimpan; lihat /help untuk command.
toggle_ok = {$a0}: {$a1}
approval_count = User disetujui: {$a0}
unapprove_ok = {$a0} dibatalkan persetujuannya.
unapprove_none = {$a0} tidak ada di daftar disetujui.
unapproveall_ok = {$a0} user disetujui dihapus.
spamsamples_count = Sampel spam: {$a0}
forgetspam_ok = {$a0} sampel spam dihapus.
spamsample_added = Disimpan sebagai sampel spam dan pesannya dihapus.
tell_usage = Pemakaian: /tell <user_id|@username> <pesan> (atau reply pesan)
tell_ok = Pesan disimpan untuk {$a0}.
recurring_usage = Pemakaian: /recurring <detik (min 60)> <teks> (atau reply pesan)
recurring_ok = Pesan diulang setiap {$a0} detik.
reset_ok = Pengaturan moderasi chat sudah direset.
web_usage = Pemakaian: {$a0}
web_none = Tidak ada hasil.
web_error = Pencarian gagal. Coba lagi nanti.
zombies_none = Tidak ada user tidak aktif.
spam_alert_title = 🚫 Spam dihapus ({$a0})
spam_alert_body = Dari: <a href="tg://user?id={$a0}">{$a1}</a>
    <blockquote>{$a2}</blockquote>
spam_btn_ham = Bukan spam
spam_btn_dismiss = Abaikan
spam_alert_expired = Peringatan ini sudah kedaluwarsa.
spam_alert_dismissed = Peringatan diabaikan.
spam_marked_ham = Ditandai bukan spam — filter belajar dari pesan ini.
logcat_unknown = Kategori log tidak dikenal. Pilihan: settings, admin, user, automated, reports, other, warns.
forgetspam_usage = Pemakaian: /forgetspam [id] — tanpa id semua sampel dihapus.
forgetspam_one_ok = Sampel #{$a0} dihapus.
forgetspam_one_none = Tidak ada sampel #{$a0} di chat ini.
spam_btn_ban = Ban pengirim
spam_alert_banned = Pengirim di-ban.
spamsamples_header = Sampel spam (terbaru dulu):
spamsamples_footer = Hapus satu dengan /forgetspam <id>.
settings_toggles = Tombol pengaturan:
nightmode_status = nightmode: {$a0} — {$a1} → {$a2}, lock: {$a3}
nightmode_usage = Pemakaian: /nightmode [on|off] atau /nightmode <HH:MM> <HH:MM> [lock]
nightmode_set = Night mode {$a0} → {$a1}, mengunci: {$a2}
probation_status = probation: {$a0} — durasi {$a1} detik
probation_usage = Pemakaian: /probation [on|off] atau /probation <durasi seperti 12h>
probation_set = Masa percobaan aktif selama {$a0} detik.
digest_status = digest: {$a0} — tujuan: {$a1}
digest_usage = Pemakaian: /digest [on|off|here|log]
digest_dest = Tujuan digest diatur ke {$a0}.
digest_header = <b>Ringkasan harian</b>
digest_body = pesan hari ini: {$a0}
    join/keluar hari ini: {$a1}/{$a2}
    total pesan: {$a3}
    perintah teratas: {$a4}
digest_no_commands = belum ada perintah
automod_status = automod: {$a0}
    blokir link: {$a1}
    blokir forward: {$a2}
    hanya member baru: {$a3} ({$a4} hari)
    domain diizinkan: {$a5}
automod_exempt_add = {$a0} sekarang dikecualikan dari auto-mod.
automod_exempt_remove = {$a0} tidak lagi dikecualikan dari auto-mod.
automod_exempt_none = {$a0} tidak ada di daftar pengecualian.
automod_exempt_empty = Daftar pengecualian masih kosong.
welcomebtn_header = Tombol {$a0}:
welcomebtn_remove_none = Tidak ada tombol #{$a0}.
welcomebtn_removed = Tombol #{$a0} dihapus.
export_ok = Backup dilampirkan (pengaturan, greeting, auto-mod, captcha, spam, log).
top_header = <b>Member teratas</b> — {$a0}
top_empty = Belum ada pesan yang dihitung hari ini.
rank_line = {$a0}: #{$a1} hari ini dengan {$a2} pesan.
poll_usage = Pemakaian: /poll <pertanyaan> | <pilihan> | <pilihan> [| …]
poll_too_many = Poll maksimal 10 pilihan.
purgeuser_ok = {$a1} pesan terakhir dari {$a0} dihapus.
purgeuser_none = Tidak ada pesan terakhir dari {$a0} di buffer.
greet_status = auto-delete {$a0}: {$a1} ({$a2} detik)
greet_timer_set = auto-delete {$a0} diatur ke {$a1} detik (0 = mati).
greet_usage = Pemakaian: /greet [welcome|goodbye] [timer <detik|off>|status]
backup_status = backup mingguan: {$a0}
backup_sent = Backup terkirim.
backup_usage = Pemakaian: /backup [on|off|now]
digest_peak = jam tersibuk: {$a0}
disable_unknown = Perintah tidak dikenal: /{$a0}
