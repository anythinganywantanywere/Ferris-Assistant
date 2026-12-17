//! Batched chat statistics.
//!
//! Message / join / leave / command counters live in memory and are flushed to
//! Postgres by the scheduler tick, so a busy group costs one write per tick
//! instead of one write per message. Reads (`/stats`, the daily digest) always
//! go to the database, so a restart loses at most one tick of counts.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use chrono::{Timelike, Utc};
use ferris_db::{PgPool, repo};

type DailyKey = (i64, String);
type HourlyKey = (i64, String, i16);
type MemberKey = (i64, String, i64);
type CommandKey = (i64, String, String);

#[derive(Debug, Default, Clone, Copy)]
struct Daily {
    messages: i64,
    joins: i64,
    leaves: i64,
}

fn daily() -> &'static Mutex<HashMap<DailyKey, Daily>> {
    static MAP: OnceLock<Mutex<HashMap<DailyKey, Daily>>> = OnceLock::new();
    MAP.get_or_init(|| Mutex::new(HashMap::new()))
}

fn hourly() -> &'static Mutex<HashMap<HourlyKey, i64>> {
    static MAP: OnceLock<Mutex<HashMap<HourlyKey, i64>>> = OnceLock::new();
    MAP.get_or_init(|| Mutex::new(HashMap::new()))
}

fn members() -> &'static Mutex<HashMap<MemberKey, i64>> {
    static MAP: OnceLock<Mutex<HashMap<MemberKey, i64>>> = OnceLock::new();
    MAP.get_or_init(|| Mutex::new(HashMap::new()))
}

fn commands() -> &'static Mutex<HashMap<CommandKey, i64>> {
    static MAP: OnceLock<Mutex<HashMap<CommandKey, i64>>> = OnceLock::new();
    MAP.get_or_init(|| Mutex::new(HashMap::new()))
}

/// UTC day key, matching `to_char(CURRENT_DATE, 'YYYY-MM-DD')` in SQL.
pub fn today() -> String {
    Utc::now().format("%Y-%m-%d").to_string()
}

fn hour_now() -> i16 {
    Utc::now().hour() as i16
}

/// One group message from `user_id`.
pub fn message(chat_id: i64, user_id: i64) {
    let day = today();
    {
        let mut m = daily().lock().unwrap_or_else(|e| e.into_inner());
        let e = m.entry((chat_id, day.clone())).or_default();
        e.messages += 1;
    }
    {
        let mut m = hourly().lock().unwrap_or_else(|e| e.into_inner());
        *m.entry((chat_id, day.clone(), hour_now())).or_insert(0) += 1;
    }
    if user_id != 0 {
        let mut m = members().lock().unwrap_or_else(|e| e.into_inner());
        *m.entry((chat_id, day, user_id)).or_insert(0) += 1;
    }
}

pub fn join(chat_id: i64) {
    let mut m = daily().lock().unwrap_or_else(|e| e.into_inner());
    m.entry((chat_id, today())).or_default().joins += 1;
}

pub fn leave(chat_id: i64) {
    let mut m = daily().lock().unwrap_or_else(|e| e.into_inner());
    m.entry((chat_id, today())).or_default().leaves += 1;
}

/// One command invocation in `chat_id`.
pub fn command(chat_id: i64, name: &str) {
    if chat_id >= 0 {
        return;
    }
    let mut m = commands().lock().unwrap_or_else(|e| e.into_inner());
    *m.entry((chat_id, today(), name.to_string())).or_insert(0) += 1;
}

/// Write every buffered counter to the database. Called from the scheduler.
pub async fn flush(pool: &PgPool) {
    let d: Vec<(DailyKey, Daily)> = {
        let mut m = daily().lock().unwrap_or_else(|e| e.into_inner());
        std::mem::take(&mut *m).into_iter().collect()
    };
    for ((chat_id, day), v) in d {
        if repo::chat_stats::bump_daily(pool, chat_id, &day, v.messages, v.joins, v.leaves)
            .await
            .is_err()
        {
            let mut m = daily().lock().unwrap_or_else(|e| e.into_inner());
            let e = m.entry((chat_id, day)).or_default();
            e.messages += v.messages;
            e.joins += v.joins;
            e.leaves += v.leaves;
        }
    }

    let h: Vec<(HourlyKey, i64)> = {
        let mut m = hourly().lock().unwrap_or_else(|e| e.into_inner());
        std::mem::take(&mut *m).into_iter().collect()
    };
    for ((chat_id, day, hour), n) in h {
        if repo::chat_stats::bump_hourly(pool, chat_id, &day, hour, n)
            .await
            .is_err()
        {
            let mut m = hourly().lock().unwrap_or_else(|e| e.into_inner());
            *m.entry((chat_id, day, hour)).or_insert(0) += n;
        }
    }

    let u: Vec<(MemberKey, i64)> = {
        let mut m = members().lock().unwrap_or_else(|e| e.into_inner());
        std::mem::take(&mut *m).into_iter().collect()
    };
    for ((chat_id, day, user_id), n) in u {
        if repo::chat_stats::bump_member(pool, chat_id, &day, user_id, n)
            .await
            .is_err()
        {
            let mut m = members().lock().unwrap_or_else(|e| e.into_inner());
            *m.entry((chat_id, day, user_id)).or_insert(0) += n;
        }
    }

    let c: Vec<(CommandKey, i64)> = {
        let mut m = commands().lock().unwrap_or_else(|e| e.into_inner());
        std::mem::take(&mut *m).into_iter().collect()
    };
    for ((chat_id, day, name), n) in c {
        if repo::chat_stats::bump_command(pool, chat_id, &day, &name, n)
            .await
            .is_err()
        {
            let mut m = commands().lock().unwrap_or_else(|e| e.into_inner());
            *m.entry((chat_id, day, name)).or_insert(0) += n;
        }
    }
}

/// Drop buffered rows for days other than today (a long outage should not
/// replay stale counters forever).
pub fn cleanup() {
    let day = today();
    let mut m = daily().lock().unwrap_or_else(|e| e.into_inner());
    m.retain(|(_, d), _| *d == day);
    drop(m);
    let mut m = hourly().lock().unwrap_or_else(|e| e.into_inner());
    m.retain(|(_, d, _), _| *d == day);
    drop(m);
    let mut m = members().lock().unwrap_or_else(|e| e.into_inner());
    m.retain(|(_, d, _), _| *d == day);
    drop(m);
    let mut m = commands().lock().unwrap_or_else(|e| e.into_inner());
    m.retain(|(_, d, _), _| *d == day);
}
