//! Tauri commands exposed to the frontend. Each submodule owns one capability area.
//! Every command must also be listed in `build.rs` and granted in a capability.

pub mod access;
pub mod alerts;
pub mod app;
pub mod backup;
pub mod db;
pub mod import;
pub mod ledger;
pub mod planning;
