//! Row models mapped to the database schema.

use serde::{Deserialize, Serialize};
use sqlx::FromRow;

#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct User {
    pub user_id: i64,
    pub username: Option<String>,
    pub name: Option<String>,
    pub language: Option<String>,
}

#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct Chat {
    pub chat_id: i64,
    pub chat_name: Option<String>,
    pub language: Option<String>,
    pub is_inactive: Option<bool>,
}

#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct WarnSettings {
    pub chat_id: i64,
    pub warn_limit: Option<i64>,
    pub warn_mode: Option<String>,
}

#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct WarnUser {
    pub user_id: i64,
    pub chat_id: i64,
    pub num_warns: Option<i64>,
    pub warns: Option<serde_json::Value>,
}

#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct Note {
    pub id: i64,
    pub chat_id: i64,
    pub note_name: String,
    pub note_content: Option<String>,
    pub file_id: Option<String>,
    pub msg_type: Option<i64>,
    pub buttons: Option<serde_json::Value>,
}

#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct Filter {
    pub id: i64,
    pub chat_id: i64,
    pub keyword: String,
    pub filter_reply: Option<String>,
    pub file_id: Option<String>,
    pub msg_type: Option<i64>,
    pub buttons: Option<serde_json::Value>,
    pub nonotif: Option<bool>,
}

#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct Rule {
    pub id: i64,
    pub chat_id: i64,
    pub rules: Option<String>,
    pub private: Option<bool>,
    pub rules_btn: Option<String>,
}

#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct Lock {
    pub chat_id: i64,
    pub lock_type: String,
    pub locked: Option<bool>,
    pub new_only: Option<bool>,
}

#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct BlacklistWord {
    pub chat_id: i64,
    pub word: String,
    pub action: Option<String>,
    pub reason: Option<String>,
}

#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct DisabledCommand {
    pub chat_id: i64,
    pub command: String,
    pub disabled: Option<bool>,
}

#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct Dev {
    pub user_id: i64,
    pub is_dev: Option<bool>,
    pub sudo: Option<bool>,
}
