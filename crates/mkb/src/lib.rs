//! MK-B: this build's own additions to Arke, kept apart from the upstream crates so upstream
//! changes merge cleanly. Pure logic and JSON only: no UI, no platform calls, no network here.
//!
//! Each module owns one data file under [`store::data_dir`] and compares paths and names the way
//! Windows does (case-insensitively).

pub mod ai;
pub mod ai_prompts;
pub mod docnano_text;
pub mod localsend_proto;
pub mod names;
pub mod notes;
pub mod rules;
pub mod rules_plan;
pub mod rules_undo;
pub mod saved;
pub mod share;
pub mod share_routes;
pub mod speed;
pub mod store;
pub mod tags;

pub use store::{data_dir, load_json, save_json};
