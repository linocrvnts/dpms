#![recursion_limit = "512"]
//! Shared library crate for cervantiq-backend.
//! Re-exports modules needed by integration tests and both binaries.

pub mod config;
pub mod context;
pub mod db;
pub mod domains;
pub mod error;
pub mod schema;
pub mod seed;
