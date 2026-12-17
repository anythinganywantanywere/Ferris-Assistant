//! Small in-memory ring buffer of recent message ids per chat.
//!
//! Telegram's Bot API cannot list a user's messages, so `/purgeuser` can only
//! delete messages the bot has actually seen. Keeping the last few hundred
//! ids per chat is cheap and makes that command work for recent spam.

use std::collections::{HashMap, VecDeque};
use std::sync::{Mutex, OnceLock};

/// How many messages to remember per chat.
const CAP: usize = 500;

type Entry = (i64, i64); // (user_id, message_id)

fn map() -> &'static Mutex<HashMap<i64, VecDeque<Entry>>> {
    static MAP: OnceLock<Mutex<HashMap<i64, VecDeque<Entry>>>> = OnceLock::new();
    MAP.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Remember one group message.
pub fn record(chat_id: i64, user_id: i64, message_id: i64) {
    let mut m = map().lock().unwrap_or_else(|e| e.into_inner());
    let q = m.entry(chat_id).or_default();
    q.push_back((user_id, message_id));
    while q.len() > CAP {
        q.pop_front();
    }
}

/// Recent message ids from `user_id`, newest first, at most `limit`.
pub fn recent(chat_id: i64, user_id: i64, limit: usize) -> Vec<i64> {
    let m = map().lock().unwrap_or_else(|e| e.into_inner());
    let Some(q) = m.get(&chat_id) else {
        return Vec::new();
    };
    q.iter()
        .rev()
        .filter(|(u, _)| *u == user_id)
        .take(limit)
        .map(|(_, id)| *id)
        .collect()
}

/// Drop the buffer for a chat (used by `/reset` and the cache sweeper).
pub fn clear(chat_id: i64) {
    let mut m = map().lock().unwrap_or_else(|e| e.into_inner());
    m.remove(&chat_id);
}

/// Bound memory: keep at most 2 000 chats.
pub fn cleanup() {
    let mut m = map().lock().unwrap_or_else(|e| e.into_inner());
    if m.len() > 2000 {
        m.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recent_returns_newest_first_and_filters_by_user() {
        let chat = -424242;
        record(chat, 1, 10);
        record(chat, 2, 11);
        record(chat, 1, 12);
        assert_eq!(recent(chat, 1, 5), vec![12, 10]);
        assert_eq!(recent(chat, 2, 5), vec![11]);
        assert!(recent(chat, 3, 5).is_empty());
        clear(chat);
    }
}
