//! Data transferred between the Rust backend and the frontend (camelCase JSON).

pub mod ledger;

use serde::{Deserialize, Serialize};

pub use ledger::*;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KvEntry {
    pub key: String,
    pub value: String,
}
