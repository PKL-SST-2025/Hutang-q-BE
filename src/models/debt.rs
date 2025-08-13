use serde::{Deserialize, Serialize};
use chrono::NaiveDateTime;

#[derive(Serialize, Deserialize, sqlx::FromRow, Debug)]
pub struct Debt {
    pub id: i32,
    pub user_id: i32,
    pub name: String,
    #[serde(rename = "type")]
    #[sqlx(rename = "type")]  // Mapping untuk database column
    pub type_: String, // "Utang" atau "Meminjamkan"
    pub method: String,
    pub date: NaiveDateTime,
    pub amount: i32,
    pub is_checked: bool,
    pub created_at: NaiveDateTime,
}

#[derive(Deserialize, Debug)]
pub struct CreateDebt {
    pub name: String,
    #[serde(rename = "type")]
    pub type_: String,
    pub method: String,
    pub date: NaiveDateTime,
    pub amount: i32,
}