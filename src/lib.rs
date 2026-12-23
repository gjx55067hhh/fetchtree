//! FetchTree — data-acquisition decision tree, declarative platform recipe
//! library, recipe carry gate, result acceptance and offline health checks.
//!
//! FetchTree performs no network I/O and stores no cookies, credentials or login
//! state. It decides which channel a request should use, judges rejection
//! signals, enforces that task books carry registered site recipes verbatim,
//! checks whether a fetch result is actually complete, and reports health.
#![forbid(unsafe_code)]

pub mod acceptance;
pub mod dashboard;
pub mod decision;
pub mod gate;
pub mod health;
pub mod ledger;
pub mod platforms;
pub mod recipes;
pub mod rejection;
pub mod selftest;
pub mod workbench;

/// Crate version.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
