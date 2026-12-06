use serde_json::json;
use sqlx::PgPool;

use super::bootstrap::insert_reference_data;
use super::core::seed_core;
use super::edge::seed_edge_with_uploads;
use super::helpers::ensure_demo_batches;
use super::scale::{seed_full, seed_reset, seed_scale};
use super::scenarios::seed_scenarios_with_uploads;
use super::verify::seed_verify;
use crate::state::Config;

/// CLI handler for `grace-ride seed <core|edge|scenarios|scale [N]|full [--scale N]|reset|verify>`.
pub async fn run_cli(
    db: &PgPool,
    cfg: &Config,
    args: &[String],
) -> anyhow::Result<serde_json::Value> {
    if !cfg.dev_mode {
        anyhow::bail!("seed CLI is dev-mode only (set DEV_MODE=true)");
    }
    let sub = args.first().map(String::as_str).unwrap_or("help");
    match sub {
        "core" => {
            insert_reference_data(db).await?;
            ensure_demo_batches(db).await?;
            crate::perms::sync(db).await?;
            seed_core(db).await?;
            let report = seed_verify(db).await?;
            Ok(json!({ "command": "core", "report": report }))
        }
        "edge" => {
            crate::perms::sync(db).await?;
            seed_edge_with_uploads(db, Some(&cfg.upload_dir)).await?;
            let report = seed_verify(db).await?;
            Ok(json!({ "command": "edge", "report": report }))
        }
        "scenarios" => {
            seed_scenarios_with_uploads(db, Some(&cfg.upload_dir)).await?;
            let report = seed_verify(db).await?;
            Ok(json!({ "command": "scenarios", "report": report }))
        }
        "scale" => {
            let n: i64 = args
                .get(1)
                .map(|s| s.parse())
                .transpose()?
                .unwrap_or(200);
            seed_scale(db, n).await?;
            let report = seed_verify(db).await?;
            Ok(json!({ "command": "scale", "scale": n, "report": report }))
        }
        "full" => {
            let mut scale = 200i64;
            let mut idx = 1usize;
            while idx < args.len() {
                if args[idx] == "--scale" {
                    scale = args
                        .get(idx + 1)
                        .ok_or_else(|| anyhow::anyhow!("--scale requires a number"))?
                        .parse()?;
                    idx += 2;
                } else {
                    scale = args[idx].parse()?;
                    idx += 1;
                }
            }
            let report = seed_full(db, Some(&cfg.upload_dir), scale).await?;
            Ok(json!({ "command": "full", "scale": scale, "report": report }))
        }
        "reset" => {
            let include_core = !args.iter().any(|a| a == "--keep-core");
            seed_reset(db, include_core).await?;
            let report = seed_verify(db).await?;
            Ok(json!({ "command": "reset", "include_core": include_core, "report": report }))
        }
        "verify" => {
            let report = seed_verify(db).await?;
            Ok(json!({ "command": "verify", "report": report }))
        }
        other => anyhow::bail!(
            "unknown seed subcommand '{other}'; expected one of: core, edge, scenarios, scale [N], full [--scale N], reset [--keep-core], verify"
        ),
    }
}
