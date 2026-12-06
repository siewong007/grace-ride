//! Monthly finance reimbursement payout batches (create, CSV export, cancel, settle).

use axum::{
    body::Body,
    extract::{Path, State},
    http::{header, StatusCode},
    response::Response,
    Json,
};
use serde::Deserialize;
use serde_json::{json, Value};

use crate::auth::CurrentUser;
use crate::error::{bad, conflict, forbidden, not_found, AppError, AppResult};
use crate::i18n::ErrorKey;
use crate::notifications::{notify_batch, BatchNotifItem, NotifMeta};
use crate::perms::{Act, Page};
use crate::state::AppState;
use crate::util::{audit, fmt_rm, now, require, require_one};

use super::reimbursements::{has_duplicate_paid_ref_on, validate_paid_proof_on, PayIn};
use super::reports::parse_report_month;

// ---------------- Monthly Finance Payout Batches ----------------

#[derive(sqlx::FromRow)]
struct PayoutBatchRow {
    id: i64,
    month: String,
    title: String,
    total_cents: i64,
    claim_count: i64,
    status: String,
    paid_ref: String,
    created_by_id: i64,
    created_by: String,
    paid_by: Option<String>,
    paid_at: Option<String>,
    created_at: String,
    can_pay: bool,
}

pub(super) async fn list_payout_batches(
    State(st): State<AppState>,
    u: CurrentUser,
) -> AppResult<Json<Value>> {
    require(&u, Page::AdminReimbPay, Act::View)?;
    let rows: Vec<PayoutBatchRow> = sqlx::query_as(
        "SELECT b.id, b.month, b.title, b.total_cents, b.claim_count, b.status, b.paid_ref,
                b.created_by AS created_by_id, c.name AS created_by, p.name AS paid_by, b.paid_at, b.created_at,
                ($1 AND b.status = 'open' AND b.created_by <> $2 AND b.claim_count > 0
                 AND eligibility.claim_count = b.claim_count
                 AND eligibility.approved_count = b.claim_count
                 AND eligibility.approved_total = b.total_cents
                 AND NOT COALESCE(eligibility.has_payer_conflict, false)
                 AND NOT COALESCE(eligibility.has_cancelled_claim, false)
                ) AS can_pay
         FROM payout_batches b
         JOIN users c ON c.id = b.created_by
         LEFT JOIN users p ON p.id = b.paid_by
         LEFT JOIN LATERAL (
             SELECT COUNT(*)::BIGINT AS claim_count,
                    COUNT(*) FILTER (WHERE r.status='approved')::BIGINT AS approved_count,
                    COALESCE(SUM(r.amount_cents) FILTER (WHERE r.status='approved'), 0)::BIGINT AS approved_total,
                    BOOL_OR(r.user_id=$2 OR r.requested_by=$2 OR r.reviewed_by=$2) AS has_payer_conflict,
                    BOOL_OR(r.kind IN ('mileage', 'visitor_special') AND ev.status='cancelled') AS has_cancelled_claim
             FROM reimbursements r
             LEFT JOIN rides rd ON rd.id=r.ride_id
             LEFT JOIN events ev ON ev.id=COALESCE(r.event_id, rd.event_id)
             WHERE r.batch_id=b.id
         ) eligibility ON true
         WHERE b.status = 'open' OR b.id IN (
             SELECT id FROM payout_batches WHERE status = 'paid' ORDER BY id DESC LIMIT 50
         )
         ORDER BY b.id DESC",
    )
    .bind(u.can(Page::AdminReimbPay, Act::Update))
    .bind(u.id)
    .fetch_all(&st.db)
    .await?;
    Ok(Json(json!(rows
        .into_iter()
        .map(|b| json!({
            "id": b.id,
            "month": b.month,
            "title": b.title,
            "total_cents": b.total_cents,
            "claim_count": b.claim_count,
            "status": b.status,
            "paid_ref": b.paid_ref,
            "created_by_id": b.created_by_id,
            "created_by": b.created_by,
            "paid_by": b.paid_by,
            "paid_at": b.paid_at,
            "created_at": b.created_at,
            "can_pay": b.can_pay,
        }))
        .collect::<Vec<_>>())))
}

/// Inspect a payout batch together with all claims attached to it.
pub(super) async fn get_payout_batch(
    State(st): State<AppState>,
    u: CurrentUser,
    Path(id): Path<i64>,
) -> AppResult<Json<Value>> {
    require_one(
        &u,
        &[
            (Page::AdminReimbPay, Act::View),
            (Page::AdminReimbReview, Act::View),
        ],
    )?;
    let finance = u.can(Page::AdminReimbPay, Act::View);
    let batch: Option<PayoutBatchRow> = sqlx::query_as(
        "SELECT b.id, b.month, b.title, b.total_cents, b.claim_count, b.status, b.paid_ref,
                b.created_by AS created_by_id, c.name AS created_by, p.name AS paid_by, b.paid_at, b.created_at,
                ($2 AND b.status = 'open' AND b.created_by <> $3 AND b.claim_count > 0
                 AND eligibility.claim_count = b.claim_count
                 AND eligibility.approved_count = b.claim_count
                 AND eligibility.approved_total = b.total_cents
                 AND NOT COALESCE(eligibility.has_payer_conflict, false)
                 AND NOT COALESCE(eligibility.has_cancelled_claim, false)
                ) AS can_pay
         FROM payout_batches b
         JOIN users c ON c.id = b.created_by
         LEFT JOIN users p ON p.id = b.paid_by
         LEFT JOIN LATERAL (
             SELECT COUNT(*)::BIGINT AS claim_count,
                    COUNT(*) FILTER (WHERE r.status='approved')::BIGINT AS approved_count,
                    COALESCE(SUM(r.amount_cents) FILTER (WHERE r.status='approved'), 0)::BIGINT AS approved_total,
                    BOOL_OR(r.user_id=$3 OR r.requested_by=$3 OR r.reviewed_by=$3) AS has_payer_conflict,
                    BOOL_OR(r.kind IN ('mileage', 'visitor_special') AND ev.status='cancelled') AS has_cancelled_claim
             FROM reimbursements r
             LEFT JOIN rides rd ON rd.id=r.ride_id
             LEFT JOIN events ev ON ev.id=COALESCE(r.event_id, rd.event_id)
             WHERE r.batch_id=b.id
         ) eligibility ON true
         WHERE b.id = $1",
    )
    .bind(id)
    .bind(u.can(Page::AdminReimbPay, Act::Update))
    .bind(u.id)
    .fetch_optional(&st.db)
    .await?;
    let Some(b) = batch else {
        return Err(not_found(u.lang));
    };
    let claims: Vec<(
        i64,
        i64,
        String,
        String,
        i64,
        String,
        String,
        String,
        String,
        Option<i64>,
    )> = sqlx::query_as(
        "SELECT r.id, r.user_id, u.name, r.kind, r.amount_cents, r.status, r.description,
                    r.payee_name, r.payee_phone, r.paid_proof_file_id
             FROM reimbursements r
             JOIN users u ON u.id = r.user_id
             WHERE r.batch_id = $1
             ORDER BY r.id",
    )
    .bind(id)
    .fetch_all(&st.db)
    .await?;
    Ok(Json(json!({
        "id": b.id,
        "month": b.month,
        "title": b.title,
        "total_cents": b.total_cents,
        "claim_count": b.claim_count,
        "status": b.status,
        "paid_ref": if finance { Some(b.paid_ref) } else { None },
        "created_by_id": b.created_by_id,
        "created_by": b.created_by,
        "paid_by": b.paid_by,
        "paid_at": b.paid_at,
        "created_at": b.created_at,
        "can_pay": b.can_pay,
        "claims": claims.into_iter().map(|(cid, uid, uname, kind, amt, status, desc, pname, pphone, proof)| json!({
            "id": cid,
            "user": { "id": uid, "name": uname },
            "kind": kind,
            "amount_cents": amt,
            "status": status,
            "description": desc,
            "payee_name": if finance { Some(pname) } else { None },
            "payee_phone": if finance { Some(pphone) } else { None },
            "paid_proof_file_id": if finance { proof } else { None },
        })).collect::<Vec<_>>(),
    })))
}

#[derive(Deserialize)]
pub(super) struct CreateBatchIn {
    month: Option<String>,
    title: Option<String>,
    claim_ids: Option<Vec<i64>>,
}

pub(super) async fn create_payout_batch(
    State(st): State<AppState>,
    u: CurrentUser,
    Json(req): Json<CreateBatchIn>,
) -> AppResult<Json<Value>> {
    require(&u, Page::AdminReimbPay, Act::Update)?;
    let month = req
        .month
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| now()[..7].to_string());
    if parse_report_month(&month).is_none() {
        return Err(bad(u.lang, ErrorKey::MonthFormatInvalid));
    }

    let mut tx = st.db.begin().await?;
    let eligible: Vec<(i64, i64)> = if let Some(ref ids) = req.claim_ids {
        let mut unique_ids = ids.clone();
        unique_ids.sort_unstable();
        unique_ids.dedup();
        if unique_ids.is_empty() {
            return Err(bad(u.lang, ErrorKey::BatchEmpty));
        }
        let rows: Vec<(i64, i64, String, Option<i64>)> = sqlx::query_as(
            "SELECT r.id, r.amount_cents, r.kind, COALESCE(r.event_id, rd.event_id) AS linked_event_id
             FROM reimbursements r
             LEFT JOIN rides rd ON rd.id = r.ride_id
             WHERE r.id = ANY($1) AND r.status = 'approved' AND r.batch_id IS NULL
               AND r.user_id <> $2 AND r.reviewed_by IS DISTINCT FROM $2 AND r.requested_by IS DISTINCT FROM $2
             ORDER BY r.id
             FOR UPDATE OF r",
        )
        .bind(&unique_ids)
        .bind(u.id)
        .fetch_all(&mut *tx)
        .await?;
        if rows.len() != unique_ids.len() {
            return Err(conflict(u.lang, ErrorKey::ReimbursementProcessed));
        }
        let cancelled_event_ids: Vec<i64> = rows
            .iter()
            .filter_map(|(_, _, k, eid)| {
                matches!(k.as_str(), "mileage" | "visitor_special")
                    .then_some(*eid)
                    .flatten()
            })
            .collect();
        if !cancelled_event_ids.is_empty() {
            let has_cancelled: bool = sqlx::query_scalar(
                "SELECT EXISTS (SELECT 1 FROM events WHERE id = ANY($1) AND status = 'cancelled')",
            )
            .bind(&cancelled_event_ids)
            .fetch_one(&mut *tx)
            .await?;
            if has_cancelled {
                return Err(bad(u.lang, ErrorKey::EventNotOpen));
            }
        }
        rows.into_iter()
            .map(|(cid, amt, _, _)| (cid, amt))
            .collect()
    } else {
        sqlx::query_as(
            "SELECT r.id, r.amount_cents FROM reimbursements r
             LEFT JOIN rides rd ON rd.id = r.ride_id
             LEFT JOIN events ev ON ev.id = COALESCE(r.event_id, rd.event_id)
             WHERE r.status = 'approved' AND r.batch_id IS NULL
               AND r.created_at < ($1 || '-99')
               AND r.user_id <> $2 AND r.reviewed_by IS DISTINCT FROM $2 AND r.requested_by IS DISTINCT FROM $2
               AND NOT (r.kind IN ('mileage', 'visitor_special') AND COALESCE(ev.status, '') = 'cancelled')
             ORDER BY r.id
             FOR UPDATE OF r",
        )
        .bind(&month)
        .bind(u.id)
        .fetch_all(&mut *tx)
        .await?
    };

    if eligible.is_empty() {
        return Err(bad(u.lang, ErrorKey::BatchEmpty));
    }
    let claim_ids: Vec<i64> = eligible.iter().map(|(id, _)| *id).collect();
    let total_cents: i64 = eligible
        .iter()
        .try_fold(0i64, |acc, (_, amt)| acc.checked_add(*amt))
        .ok_or_else(|| bad(u.lang, ErrorKey::InvalidAction))?;
    let claim_count = claim_ids.len() as i64;
    let title = req
        .title
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| format!("Payout {month}"));

    let (batch_id,): (i64,) = sqlx::query_as(
        "INSERT INTO payout_batches (month, title, total_cents, claim_count, status, created_by, created_at)
         VALUES ($1,$2,$3,$4,'open',$5,$6) RETURNING id",
    )
    .bind(&month)
    .bind(&title)
    .bind(total_cents)
    .bind(claim_count)
    .bind(u.id)
    .bind(now())
    .fetch_one(&mut *tx)
    .await?;

    sqlx::query("UPDATE reimbursements SET batch_id=$1, updated_at=$2 WHERE id = ANY($3)")
        .bind(batch_id)
        .bind(now())
        .bind(&claim_ids)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;

    audit(
        &st.db,
        Some(u.id),
        "reimbursement.batch_create",
        "payout_batch",
        Some(batch_id),
        format!("{title}: {claim_count} claims, {}", fmt_rm(total_cents)),
    )
    .await;
    Ok(Json(json!({
        "id": batch_id,
        "month": month,
        "title": title,
        "total_cents": total_cents,
        "claim_count": claim_count,
    })))
}

fn csv_cell(v: &str) -> String {
    crate::util::escape_csv_cell(v)
}

pub(super) async fn export_payout_batch_csv(
    State(st): State<AppState>,
    u: CurrentUser,
    Path(id): Path<i64>,
) -> AppResult<Response> {
    require(&u, Page::AdminReimbPay, Act::View)?;
    let exists: Option<(String,)> = sqlx::query_as("SELECT month FROM payout_batches WHERE id=$1")
        .bind(id)
        .fetch_optional(&st.db)
        .await?;
    let Some((month,)) = exists else {
        return Err(not_found(u.lang));
    };
    let rows: Vec<(i64, String, String, i64, String, Option<i64>, String, String)> = sqlx::query_as(
        "SELECT r.id, r.payee_name, r.payee_phone, r.amount_cents, u.name, r.ride_id, r.description, r.status
         FROM reimbursements r JOIN users u ON u.id = r.user_id
         WHERE r.batch_id = $1 ORDER BY r.id",
    )
    .bind(id)
    .fetch_all(&st.db)
    .await?;

    let mut out = String::from(
        "\u{FEFF}Claim ID,Payee Name,DuitNow / Phone,Amount (MYR),Applicant,Ride ID,Description,Status\r\n",
    );
    for (cid, pname, pphone, cents, uname, ride_id, desc, status) in rows {
        let sign = if cents < 0 { "-" } else { "" };
        let abs_cents = cents.abs();
        let rm_str = format!("{sign}{}.{:02}", abs_cents / 100, abs_cents % 100);
        let eff_payee = if pname.is_empty() { &uname } else { &pname };
        let phone_cell = csv_cell(&pphone);
        let quoted_phone = if phone_cell.starts_with('"') {
            phone_cell
        } else {
            format!("\"{phone_cell}\"")
        };
        out.push_str(&format!(
            "{},{},{},{},{},{},{},{}\r\n",
            cid,
            csv_cell(eff_payee),
            quoted_phone,
            rm_str,
            csv_cell(&uname),
            ride_id.map(|x| x.to_string()).unwrap_or_default(),
            csv_cell(&desc),
            csv_cell(&status),
        ));
    }

    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "text/csv; charset=utf-8")
        .header(header::CACHE_CONTROL, "no-cache, no-store, must-revalidate")
        .header(
            header::CONTENT_DISPOSITION,
            format!("attachment; filename=\"grace-ride-payout-batch-{id}-{month}.csv\""),
        )
        .body(Body::from(out))
        .map_err(|e| AppError::Other(anyhow::anyhow!(e)))
}

pub(super) async fn cancel_payout_batch(
    State(st): State<AppState>,
    u: CurrentUser,
    Path(id): Path<i64>,
) -> AppResult<Json<Value>> {
    require(&u, Page::AdminReimbPay, Act::Update)?;
    let mut tx = st.db.begin().await?;
    let batch: Option<(String,)> =
        sqlx::query_as("SELECT status FROM payout_batches WHERE id=$1 FOR UPDATE")
            .bind(id)
            .fetch_optional(&mut *tx)
            .await?;
    let Some((status,)) = batch else {
        return Err(not_found(u.lang));
    };
    if status != "open" {
        return Err(bad(u.lang, ErrorKey::BatchAlreadyPaid));
    }
    sqlx::query("UPDATE reimbursements SET batch_id=NULL, updated_at=$1 WHERE batch_id=$2")
        .bind(now())
        .bind(id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM payout_batches WHERE id=$1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;

    audit(
        &st.db,
        Some(u.id),
        "reimbursement.batch_cancel",
        "payout_batch",
        Some(id),
        "",
    )
    .await;
    Ok(Json(json!({ "ok": true })))
}

pub(super) async fn pay_payout_batch(
    State(st): State<AppState>,
    u: CurrentUser,
    Path(id): Path<i64>,
    Json(req): Json<PayIn>,
) -> AppResult<Json<Value>> {
    require(&u, Page::AdminReimbPay, Act::Update)?;
    if !req.payee_verified {
        return Err(bad(u.lang, ErrorKey::PayeeVerificationRequired));
    }
    let paid_ref = req.paid_ref.trim();
    if paid_ref.len() < 4 {
        return Err(bad(u.lang, ErrorKey::TxnRefRequired));
    }

    let mut tx = st.db.begin().await?;
    let paid_proof_file_id = validate_paid_proof_on(&mut tx, &u, req.paid_proof_file_id).await?;
    let dup = has_duplicate_paid_ref_on(&mut tx, paid_ref, None, Some(id)).await?;
    let batch: Option<(String, i64, i64, i64)> = sqlx::query_as(
        "SELECT status, created_by, total_cents, claim_count FROM payout_batches WHERE id=$1 FOR UPDATE",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some((status, created_by, batch_total_cents, batch_claim_count)) = batch else {
        return Err(not_found(u.lang));
    };
    if status != "open" {
        return Err(bad(u.lang, ErrorKey::BatchAlreadyPaid));
    }
    if created_by == u.id {
        return Err(forbidden(u.lang, ErrorKey::CannotPayOwnBatch));
    }
    let claims: Vec<(i64, i64, Option<i64>, Option<i64>, i64)> = sqlx::query_as(
        "SELECT id, user_id, reviewed_by, requested_by, amount_cents FROM reimbursements
         WHERE batch_id=$1 AND status='approved' ORDER BY id FOR UPDATE",
    )
    .bind(id)
    .fetch_all(&mut *tx)
    .await?;
    if claims.is_empty() {
        return Err(bad(u.lang, ErrorKey::BatchEmpty));
    }
    let non_approved_in_batch: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM reimbursements WHERE batch_id=$1 AND status <> 'approved')",
    )
    .bind(id)
    .fetch_one(&mut *tx)
    .await?;
    if non_approved_in_batch || claims.len() as i64 != batch_claim_count {
        return Err(conflict(u.lang, ErrorKey::ReimbursementProcessed));
    }
    let claims_sum: i64 = claims
        .iter()
        .try_fold(0i64, |acc, (_, _, _, _, amt)| acc.checked_add(*amt))
        .ok_or_else(|| bad(u.lang, ErrorKey::InvalidAction))?;
    if claims_sum != batch_total_cents {
        return Err(conflict(u.lang, ErrorKey::ReimbursementProcessed));
    }
    for &(_cid, uid, reviewed_by, requested_by, _amt) in &claims {
        if uid == u.id || requested_by == Some(u.id) {
            return Err(forbidden(u.lang, ErrorKey::CannotPayOwnRequest));
        }
        if reviewed_by == Some(u.id) {
            return Err(forbidden(u.lang, ErrorKey::CannotPayOwnApproval));
        }
    }
    let linked_event_ids: Vec<i64> = sqlx::query_scalar(
        "SELECT DISTINCT COALESCE(r.event_id, rd.event_id)
         FROM reimbursements r
         LEFT JOIN rides rd ON rd.id = r.ride_id
         WHERE r.batch_id = $1
           AND r.kind IN ('mileage', 'visitor_special')
           AND COALESCE(r.event_id, rd.event_id) IS NOT NULL
         ORDER BY 1",
    )
    .bind(id)
    .fetch_all(&mut *tx)
    .await?;
    if !linked_event_ids.is_empty() {
        let ev_statuses: Vec<String> = sqlx::query_scalar(
            "SELECT status FROM events WHERE id = ANY($1) ORDER BY id FOR SHARE",
        )
        .bind(&linked_event_ids)
        .fetch_all(&mut *tx)
        .await?;
        if ev_statuses.iter().any(|s| s == "cancelled") {
            return Err(bad(u.lang, ErrorKey::EventNotOpen));
        }
    }

    let ts_now = now();
    let claim_ids: Vec<i64> = claims.iter().map(|(cid, ..)| *cid).collect();
    crate::workflow::set_tx_actor_context(&mut tx, Some(u.id), Some(paid_ref)).await?;
    sqlx::query(
        "UPDATE reimbursements
         SET status='paid', payee_verified=1, paid_ref=$1, paid_by=$2, paid_at=$3, updated_at=$3,
             paid_proof_file_id=COALESCE($5, paid_proof_file_id)
         WHERE id = ANY($4)",
    )
    .bind(paid_ref)
    .bind(u.id)
    .bind(&ts_now)
    .bind(&claim_ids)
    .bind(paid_proof_file_id)
    .execute(&mut *tx)
    .await?;
    let updated = sqlx::query(
        "UPDATE payout_batches SET status='paid', paid_ref=$1, paid_by=$2, paid_at=$3
         WHERE id=$4 AND status='open' AND created_by <> $2",
    )
    .bind(paid_ref)
    .bind(u.id)
    .bind(&ts_now)
    .bind(id)
    .execute(&mut *tx)
    .await?;
    if updated.rows_affected() != 1 {
        return Err(conflict(u.lang, ErrorKey::BatchAlreadyPaid));
    }
    tx.commit().await?;

    let notif_max_id: i64 = sqlx::query_scalar("SELECT COALESCE(MAX(id), 0) FROM notifications")
        .fetch_one(&st.db)
        .await
        .unwrap_or(0);
    for cid in &claim_ids {
        crate::notifications::resolve::mark_entity_read(
            &st.db,
            u.id,
            "reimbursement",
            *cid,
            true,
            notif_max_id,
        )
        .await;
    }

    let batch: Vec<BatchNotifItem> = claims
        .into_iter()
        .map(|(cid, uid, _, _, amt)| BatchNotifItem {
            user_id: uid,
            title_zh: "报销款项已转账".into(),
            title_en: "Reimbursement paid".into(),
            body_zh: format!("{} · 交易编号 {}", fmt_rm(amt), paid_ref),
            body_en: format!("{} · Transaction ref {}", fmt_rm(amt), paid_ref),
            link: format!("/reimbursements/{cid}"),
            meta: NotifMeta {
                category: "cost",
                event_type: "reimbursement_paid".into(),
                priority: "normal",
                entity_type: "reimbursement",
                entity_id: Some(cid),
                tag: format!("reimb-{cid}"),
            },
        })
        .collect();
    notify_batch(&st.db, batch).await;
    audit(
        &st.db,
        Some(u.id),
        "reimbursement.batch_pay",
        "payout_batch",
        Some(id),
        paid_ref,
    )
    .await;
    Ok(Json(
        json!({ "ok": true, "paid_count": claim_ids.len(), "duplicate_paid_ref": dup }),
    ))
}
