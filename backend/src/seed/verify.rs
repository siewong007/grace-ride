use serde::Serialize;
use sqlx::PgPool;
use std::collections::HashMap;

#[derive(Debug, Serialize)]
pub struct SeedVerificationReport {
    pub unvalidated_constraints: i64,
    pub role_sync_drift: i64,
    pub orphan_trips: i64,
    pub reimbursement_sod_violations: i64,
    pub payout_batch_dual_control_violations: i64,
    pub multiple_active_vehicles: i64,
    pub sequence_lags: Vec<String>,
    pub counts: HashMap<String, i64>,
}

/// Verify database relational integrity, SoD invariants, role trigger sync, unique active
/// vehicles, and identity sequence alignment. Fails loudly if any invariant is violated.
pub async fn seed_verify(db: &PgPool) -> anyhow::Result<SeedVerificationReport> {
    let unvalidated_constraints: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM pg_constraint WHERE connamespace = current_schema()::regnamespace AND NOT convalidated",
    )
    .fetch_one(db)
    .await?;

    let role_sync_drift: i64 = sqlx::query_scalar(
        "WITH expected AS (
             SELECT u.id AS user_id, r.key AS role_key
             FROM users u
             CROSS JOIN LATERAL unnest(listed_role_keys(u.roles)) AS rk(key)
             JOIN roles r ON r.key = rk.key
         ), missing AS (
             SELECT 1 FROM expected e
             WHERE NOT EXISTS (SELECT 1 FROM member_roles mr WHERE mr.user_id = e.user_id AND mr.role_key = e.role_key)
         ), extra AS (
             SELECT 1 FROM member_roles mr
             WHERE NOT EXISTS (SELECT 1 FROM expected e WHERE e.user_id = mr.user_id AND e.role_key = mr.role_key)
         )
         SELECT (SELECT COUNT(*) FROM missing) + (SELECT COUNT(*) FROM extra)",
    )
    .fetch_one(db)
    .await?;

    let orphan_trips: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM trips t WHERE NOT EXISTS (SELECT 1 FROM rides r WHERE r.trip_id = t.id)",
    )
    .fetch_one(db)
    .await?;

    let reimbursement_sod_violations: i64 = sqlx::query_scalar(
        "SELECT COUNT(*)
         FROM reimbursements r
         LEFT JOIN payout_batches b ON b.id = r.batch_id
         WHERE COALESCE(r.paid_by, b.paid_by) IS NOT NULL
           AND (
               COALESCE(r.paid_by, b.paid_by) = r.user_id
               OR COALESCE(r.paid_by, b.paid_by) = r.reviewed_by
               OR COALESCE(r.paid_by, b.paid_by) = r.requested_by
           )",
    )
    .fetch_one(db)
    .await?;

    let payout_batch_dual_control_violations: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM payout_batches WHERE paid_by IS NOT NULL AND paid_by = created_by",
    )
    .fetch_one(db)
    .await?;

    let multiple_active_vehicles: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM (SELECT user_id FROM vehicles WHERE is_active = 1 GROUP BY user_id HAVING COUNT(*) > 1) s",
    )
    .fetch_one(db)
    .await?;

    let seq_cols: Vec<(String, String, String)> = sqlx::query_as(
        "SELECT table_schema, table_name, column_name
         FROM information_schema.columns
         WHERE table_schema = current_schema()
           AND (is_identity = 'YES' OR column_default LIKE 'nextval%')
         ORDER BY table_name",
    )
    .fetch_all(db)
    .await?;
    let mut sequence_lags = Vec::new();
    for (schema, table, col) in seq_cols {
        let fq_table = format!(
            "\"{}\".\"{}\"",
            schema.replace('"', "\"\""),
            table.replace('"', "\"\"")
        );
        let q_col = format!("\"{}\"", col.replace('"', "\"\""));
        let max_id: Option<i64> = sqlx::query_scalar(crate::dyn_sql!(
            "SELECT MAX({q_col})::BIGINT FROM {fq_table}"
        ))
        .fetch_one(db)
        .await?;
        let Some(max_id) = max_id else {
            continue;
        };
        let seq_name: Option<String> =
            sqlx::query_scalar("SELECT pg_get_serial_sequence(format('%I.%I', $1, $2), $3)")
                .bind(&schema)
                .bind(&table)
                .bind(&col)
                .fetch_one(db)
                .await?;
        let Some(seq_name) = seq_name else {
            continue;
        };
        let (last_val, is_called): (i64, bool) = sqlx::query_as(crate::dyn_sql!(
            "SELECT last_value, is_called FROM {seq_name}"
        ))
        .fetch_one(db)
        .await?;
        if !is_called || last_val < max_id {
            sequence_lags.push(format!(
                "{table}.{col} (seq={last_val}, called={is_called}, max={max_id})"
            ));
        }
    }

    let mut counts = HashMap::new();
    for table in [
        "users",
        "vehicles",
        "events",
        "event_signups",
        "rides",
        "trips",
        "reimbursements",
        "payout_batches",
        "settlements",
        "files",
        "notifications",
        "notification_deliveries",
        "event_plan_drafts",
        "ride_change_drafts",
        "visitor_passes",
        "caregiver_passes",
        "families",
    ] {
        let n: i64 = sqlx::query_scalar(crate::dyn_sql!("SELECT COUNT(*)::BIGINT FROM {table}"))
            .fetch_one(db)
            .await?;
        counts.insert(table.to_string(), n);
    }

    let report = SeedVerificationReport {
        unvalidated_constraints,
        role_sync_drift,
        orphan_trips,
        reimbursement_sod_violations,
        payout_batch_dual_control_violations,
        multiple_active_vehicles,
        sequence_lags,
        counts,
    };
    if report.unvalidated_constraints > 0
        || report.role_sync_drift > 0
        || report.orphan_trips > 0
        || report.reimbursement_sod_violations > 0
        || report.payout_batch_dual_control_violations > 0
        || report.multiple_active_vehicles > 0
        || !report.sequence_lags.is_empty()
    {
        anyhow::bail!(
            "seed verification failed: {}",
            serde_json::to_string_pretty(&report)?
        );
    }
    Ok(report)
}
