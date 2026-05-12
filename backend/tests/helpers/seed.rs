//! Test seed helpers — re-exports from the shared `cervantiq_backend::seed` module.
//!
//! The actual seed logic lives in `src/seed.rs` so it can be shared between
//! integration tests (`#[sqlx::test]`) and the CLI binary (`cargo run --bin seed`).
//!
//! This file re-exports everything and adds the `SeedClinic` convenience wrapper
//! that tests used before the refactor.

pub use cervantiq_backend::seed::*;

use sqlx::PgPool;

// ── SeedClinic — test convenience wrapper ─────────────────────────────────────

/// Thin wrapper around `seed_all(pool, SeedProfile::Full)` that matches the
/// original test API: `SeedClinic::new(&pool).seed().await`.
pub struct SeedClinic<'a> {
    pool: &'a PgPool,
}

impl<'a> SeedClinic<'a> {
    pub fn new(pool: &'a PgPool) -> Self {
        Self { pool }
    }

    pub async fn seed(&self) -> SeedIds {
        seed_all(self.pool, SeedProfile::Full).await
    }
}
