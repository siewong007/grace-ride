//! Deterministic demo / edge-case data generation for Grace Ride (恩典同行).
//!
//! Server start (dev mode): `seed::run` loads the core demo fixtures once so
//! every screen has something to show. The `seed` CLI subcommand (see `main`)
//! offers `core`, `edge`, `scenarios`, `scale`, `full`, `reset` and `verify`.
//!
//! Required reference rows (system settings, canonical areas, built-in groups,
//! and starter help guides) live in `backend/seed.sql`, applied automatically
//! by `connect_db_with`. This module provides production admin bootstrap plus
//! dev/test demo fixtures.
//!
//! Design rules:
//! - Dev mode only (localhost). Production creates the first administrator only.
//! - Every seeded row carries `demo_batch = DEMO_BATCH` / `EDGE_BATCH` /
//!   `SCENARIO_BATCH` / `SCALE_BATCH`, so `seed reset` deletes only demo rows
//!   and never touches real member data.
//! - Generation is deterministic: fixed PRNG seed, stable IDs, fixed synthetic
//!   name lists, KL-time (UTC+8) timestamps. Running twice gives identical data.
//! - All names, phones, emails and addresses are synthetic (`@example.org`, RFC 2606).
//! - No real passkey private keys, SMS, email, GPS streaming or payment transfers.

mod bootstrap;
mod cli;
mod core;
mod edge;
mod helpers;
mod scale;
mod scenarios;
mod verify;

pub const DEMO_PASSWORD: &str = "GraceRide2026!";
pub const DEMO_BATCH: &str = "demo-2026";
pub const EDGE_BATCH: &str = "edge-2026";
pub const SCENARIO_BATCH: &str = "scenario-2026";
pub const SCALE_BATCH: &str = "scale-2026";
pub const SIMULATED_TOTP_SECRET: &str = "MFRGGZDF73DGXYP3";

pub use bootstrap::run;
pub use cli::run_cli;
pub use edge::{seed_edge, seed_edge_with_uploads};
pub use helpers::{analyze_current_schema, sync_identity_sequences};
pub use scale::{seed_full, seed_reset, seed_scale};
pub use scenarios::{seed_scenarios, seed_scenarios_with_uploads};
pub use verify::{seed_verify, SeedVerificationReport};
