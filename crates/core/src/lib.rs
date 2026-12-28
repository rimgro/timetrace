//! Timetrace core.
//!
//! The crate is deliberately UI-free and transport-free at its centre: everything a
//! desktop, web or Android client needs goes through [`api`] or the [`runtime`] types.
//! Platform capture lives in `timetrace-capture`; this crate only consumes
//! [`model::CapturedFrame`] values, so a future mobile companion can feed the same
//! pipeline from its own collector.

pub mod api;
pub mod config;
pub mod db;
pub mod error;
pub mod evidence;
pub mod journal;
pub mod llm;
pub mod model;
pub mod runtime;
pub mod signals;
pub mod snapshot;
pub mod util;

pub use config::Config;
pub use error::{CoreError, Result};
pub use model::*;
pub use runtime::Engine;
