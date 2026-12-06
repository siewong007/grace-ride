//! 管理员: dashboard, members, invitations, groups, areas, recovery approvals, audit log.
//! Roles themselves are edited in `routes::roles`.

use axum::{
    extract::{DefaultBodyLimit, State},
    routing::{delete, get, post, put},
    Json, Router,
};
use serde_json::{json, Value};

use crate::auth::CurrentUser;
use crate::error::AppResult;
use crate::perms::{Act, Page};
use crate::state::AppState;
use crate::util::{now, require};

mod audit;
pub mod codes;
pub mod fares;
mod groups_areas;
mod invites_recovery;
mod members;
mod ops;
mod reports;
mod settings;

pub(crate) use reports::has_global_report_scope;
pub(crate) use settings::get_public_theme;
pub use settings::load_seasonal_theme;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/admin/dashboard", get(dashboard))
        .route("/admin/traffic/unmatched-24h", get(traffic_unmatched_24h))
        .route(
            "/admin/users/{id}/passkey-reset",
            post(super::passkey_reset::issue),
        )
        .route("/admin/users", get(members::list_users))
        .route("/admin/users/{id}", put(members::update_user))
        .route(
            "/admin/users/{id}/badges/{badge_key}/icon",
            put(reports::update_user_badge_icon),
        )
        .route(
            "/admin/invites",
            get(invites_recovery::list_invites).post(invites_recovery::create_invite),
        )
        .route(
            "/admin/invites/{id}",
            delete(invites_recovery::revoke_invite),
        )
        .route("/admin/groups", post(groups_areas::create_group))
        .route(
            "/admin/groups/{id}",
            put(groups_areas::update_group).delete(groups_areas::delete_group),
        )
        .route(
            "/admin/groups/{id}/members",
            get(groups_areas::group_members).put(groups_areas::set_group_members),
        )
        .route("/admin/areas", post(groups_areas::create_area))
        .route("/admin/areas/{id}", put(groups_areas::update_area))
        .route("/admin/recovery", get(invites_recovery::list_recovery))
        .route(
            "/admin/recovery/{id}/approve",
            post(invites_recovery::approve_recovery),
        )
        .route(
            "/admin/recovery/{id}/reject",
            post(invites_recovery::reject_recovery),
        )
        .route("/admin/audit", get(audit::audit_log))
        .route("/admin/audit/export", get(audit::audit_export))
        .route(
            "/admin/settings/fares",
            get(fares::list_fares).put(fares::put_fare),
        )
        .route(
            "/admin/settings/fares/bulk",
            put(fares::bulk_put_fares).layer(DefaultBodyLimit::max(1024 * 1024)),
        )
        .route("/admin/settings/fares/export", get(fares::export_fares_csv))
        .route(
            "/admin/settings/fares/history",
            get(fares::list_fare_history),
        )
        .route("/admin/settings/fares/{id}", delete(fares::delete_fare))
        .route(
            "/admin/settings/system",
            get(settings::get_system_settings).put(settings::update_system_settings),
        )
        .route(
            "/admin/settings/definitions",
            get(codes::admin_list_setting_definitions),
        )
        .route("/admin/settings/features", get(codes::admin_list_features))
        .route(
            "/admin/settings/features/{flag_key}",
            put(codes::admin_update_feature),
        )
        .route("/admin/codes", get(codes::admin_list_codes))
        .route(
            "/admin/codes/{group_key}/items",
            post(codes::admin_create_code_item),
        )
        .route(
            "/admin/codes/{group_key}/items/{code}",
            put(codes::admin_update_code_item).delete(codes::admin_delete_code_item),
        )
        .route(
            "/admin/workflow/transitions",
            get(codes::admin_list_workflow_transitions),
        )
        .route(
            "/admin/workflow/history/{entity_type}/{entity_id}",
            get(codes::admin_entity_status_history),
        )
        .route(
            "/admin/settings/theme",
            put(settings::update_seasonal_theme),
        )
        .route("/admin/reports/capabilities", get(reports::capabilities))
        .route("/admin/reports/overview", get(reports::overview_report))
        .route("/admin/reports/events", get(reports::events_report))
        .route("/admin/reports/demand", get(reports::demand_report))
        .route("/admin/reports/finance", get(reports::finance_report))
        .route(
            "/admin/settings/alerts",
            get(settings::get_alert_settings).put(settings::update_alert_settings),
        )
        .route(
            "/admin/settings/alerts/test-webhook",
            post(settings::test_alert_webhook),
        )
        .route(
            "/admin/settings/test-push-channel",
            post(settings::test_push_channel),
        )
        .route(
            "/admin/settings/outbox-failures",
            get(settings::list_outbox_failures),
        )
        .route(
            "/admin/settings/outbox-failures/{id}/retry",
            post(settings::retry_outbox_failure),
        )
        .route("/admin/health/detail", get(ops::health_detail))
        .route("/admin/metrics", get(ops::metrics))
}

async fn dashboard(State(st): State<AppState>, u: CurrentUser) -> AppResult<Json<Value>> {
    require(&u, Page::AdminDashboard, Act::View)?;
    let today_date = crate::util::today_local();
    let today = today_date.format("%Y-%m-%d").to_string();
    let today_start = format!("{today}T");
    let today_end = format!("{today}U");
    let now_str = now();

    let rides_today_fut = sqlx::query_as::<_, (i64, i64)>(
        "SELECT
            COUNT(*) FILTER (WHERE status <> 'cancelled')::BIGINT,
            COUNT(*) FILTER (WHERE status IN ('confirmed','in_progress','completed'))::BIGINT
         FROM rides
         WHERE pickup_at >= $1 AND pickup_at < $2",
    )
    .bind(&today_start)
    .bind(&today_end)
    .fetch_one(&st.db);

    let rides_changes_fut = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*)::BIGINT
         FROM rides
         WHERE updated_at >= $1 AND updated_at < $2
           AND (needs_attention=1 OR status IN ('cancelled','no_show','alt_transport'))",
    )
    .bind(&today_start)
    .bind(&today_end)
    .fetch_one(&st.db);

    let rides_queues_fut = sqlx::query_as::<
        _,
        (i64, Option<String>, i64, Option<String>, i64, i64),
    >(
        "SELECT
            (SELECT COUNT(*) FROM rides WHERE status='pending_approval')::BIGINT,
            (SELECT MIN(created_at) FROM rides WHERE status='pending_approval'),
            (SELECT COUNT(*) FROM rides WHERE status='pending_driver' AND pickup_at >= $1)::BIGINT,
            (SELECT MIN(pickup_at) FROM rides WHERE status='pending_driver' AND pickup_at >= $1),
            (SELECT COUNT(*) FROM rides WHERE needs_attention=1 AND status NOT IN ('cancelled','completed','no_show','alt_transport'))::BIGINT,
            (SELECT COUNT(DISTINCT driver_id) FROM rides WHERE status='in_progress')::BIGINT",
    )
    .bind(&today)
    .fetch_one(&st.db);

    let reimb_fut = sqlx::query_as::<_, (i64, i64)>(
        "SELECT
            COUNT(*) FILTER (WHERE status='pending')::BIGINT,
            COUNT(*) FILTER (WHERE status='approved')::BIGINT
         FROM reimbursements
         WHERE status IN ('pending','approved')",
    )
    .fetch_one(&st.db);

    let help_fut = sqlx::query_as::<_, (i64, i64, Option<String>)>(
        "SELECT
            COUNT(*)::BIGINT,
            COUNT(*) FILTER (WHERE assignee_id=$1)::BIGINT,
            MIN(updated_at)
         FROM help_tickets
         WHERE status='open'",
    )
    .bind(u.id)
    .fetch_one(&st.db);

    let users_fut = sqlx::query_as::<_, (i64, i64)>(
        "SELECT
            COUNT(*) FILTER (WHERE status='active')::BIGINT,
            COUNT(*) FILTER (WHERE status='pending')::BIGINT
         FROM users
         WHERE status IN ('active','pending')",
    )
    .fetch_one(&st.db);

    let misc_fut = sqlx::query_as::<_, (i64, i64, Option<String>, i64, i64, i64, i64)>(
        "SELECT
            (SELECT COUNT(*) FROM recovery_requests WHERE status IN ('pending','awaiting_second'))::BIGINT,
            (SELECT COUNT(*) FROM invites WHERE kind <> 'family' AND used_at IS NULL AND expires_at >= $1)::BIGINT,
            (SELECT value FROM system_settings WHERE key='max_live_drivers'),
            (SELECT COUNT(*) FROM event_plan_drafts WHERE status='pending_approval')::BIGINT,
            (SELECT COUNT(*) FROM ride_change_drafts WHERE status='pending_approval')::BIGINT,
            (SELECT COUNT(*) FROM event_plan_drafts WHERE status='returned' AND (submitted_by=$2 OR created_by=$2))::BIGINT,
            (SELECT COUNT(*) FROM ride_change_drafts WHERE status='returned' AND (submitted_by=$2 OR created_by=$2))::BIGINT",
    )
    .bind(&now_str)
    .bind(u.id)
    .fetch_one(&st.db);

    let window_end_24h = crate::util::in_hours(24);
    let unmatched_24h_fut = sqlx::query_as::<_, (i64, String, i64, Option<String>, Vec<i64>)>(
        "SELECT COALESCE(r.as_group_id, 0) AS gid,
                COALESCE(g.name, '') AS gname,
                COUNT(*)::BIGINT AS cnt,
                MIN(r.pickup_at) AS earliest_pickup_at,
                COALESCE(array_agg(DISTINCT r.event_id) FILTER (WHERE r.event_id IS NOT NULL), '{}'::BIGINT[]) AS event_ids
         FROM rides r
         LEFT JOIN groups g ON g.id = r.as_group_id
         WHERE r.status = 'pending_driver'
           AND r.pickup_at >= $1
           AND r.pickup_at <= $2
         GROUP BY COALESCE(r.as_group_id, 0), COALESCE(g.name, '')
         ORDER BY cnt DESC, gid ASC",
    )
    .bind(&now_str)
    .bind(&window_end_24h)
    .fetch_all(&st.db);

    let (
        (today_total, today_confirmed),
        today_changes,
        (pending_approval, oldest_approval_at, no_driver, next_no_driver_at, attention, live),
    ) = tokio::try_join!(rides_today_fut, rides_changes_fut, rides_queues_fut)?;
    let (
        (pending_reimb, awaiting_payment),
        (open_help, help_claimed_by_me, oldest_help_at),
        (members, pending_members),
    ) = tokio::try_join!(reimb_fut, help_fut, users_fut)?;
    let (
        (
            recovery,
            open_invites,
            max_live_drivers_val,
            pending_plan_drafts,
            pending_ride_drafts,
            my_returned_plan_drafts,
            my_returned_ride_drafts,
        ),
        unmatched_24h_rows,
    ) = tokio::try_join!(misc_fut, unmatched_24h_fut)?;

    let max_live_drivers = max_live_drivers_val
        .and_then(|s| s.parse::<i64>().ok())
        .unwrap_or(st.cfg.max_live_drivers);

    let unmatched_24h_total: i64 = unmatched_24h_rows.iter().map(|(_, _, c, _, _)| *c).sum();
    let unmatched_24h_by_group: Vec<Value> = unmatched_24h_rows
        .into_iter()
        .map(|(gid, gname, count, earliest_pickup_at, event_ids)| {
            json!({
                "group_id": (gid > 0).then_some(gid),
                "group_name": gname,
                "count": count,
                "earliest_pickup_at": earliest_pickup_at,
                "event_ids": event_ids,
            })
        })
        .collect();

    Ok(Json(json!({
        "today": today, "today_total": today_total, "today_confirmed": today_confirmed, "today_changes": today_changes,
        "pending_approval": pending_approval, "no_driver": no_driver, "needs_attention": attention,
        "live_drivers": live, "max_live_drivers": max_live_drivers, "open_help": open_help,
        "pending_reimbursements": pending_reimb, "members": members, "pending_members": pending_members, "pending_recovery": recovery,
        "open_invites": open_invites, "awaiting_payment": awaiting_payment,
        "oldest_approval_at": oldest_approval_at, "next_no_driver_at": next_no_driver_at,
        "oldest_help_at": oldest_help_at, "help_claimed_by_me": help_claimed_by_me,
        "pending_plan_drafts": pending_plan_drafts,
        "pending_ride_drafts": pending_ride_drafts,
        "my_returned_plan_drafts": my_returned_plan_drafts,
        "my_returned_ride_drafts": my_returned_ride_drafts,
        "unmatched_24h_total": unmatched_24h_total,
        "unmatched_24h_by_group": unmatched_24h_by_group,
    })))
}

async fn traffic_unmatched_24h(
    State(st): State<AppState>,
    u: CurrentUser,
) -> AppResult<Json<Value>> {
    require(&u, Page::AdminRides, Act::View)?;
    let now_str = now();
    let window_end = crate::util::in_hours(24);
    let global_scope = u.traffic_is_global();

    let rows: Vec<(i64, String, i64, Option<String>, Vec<i64>)> = sqlx::query_as(
        "SELECT COALESCE(r.as_group_id, 0) AS gid,
                COALESCE(g.name, '') AS gname,
                COUNT(*)::BIGINT AS cnt,
                MIN(r.pickup_at) AS earliest_pickup_at,
                COALESCE(array_agg(DISTINCT r.event_id) FILTER (WHERE r.event_id IS NOT NULL), '{}'::BIGINT[]) AS event_ids
         FROM rides r
         LEFT JOIN groups g ON g.id = r.as_group_id
         LEFT JOIN events e ON e.id = r.event_id
         WHERE r.status = 'pending_driver'
           AND r.pickup_at >= $1
           AND r.pickup_at <= $2
           AND ($3 OR e.created_by = $4)
         GROUP BY COALESCE(r.as_group_id, 0), COALESCE(g.name, '')
         ORDER BY cnt DESC, gid ASC",
    )
    .bind(&now_str)
    .bind(&window_end)
    .bind(global_scope)
    .bind(u.id)
    .fetch_all(&st.db)
    .await?;

    let total: i64 = rows.iter().map(|(_, _, c, _, _)| *c).sum();
    let by_group: Vec<Value> = rows
        .into_iter()
        .map(|(gid, gname, count, earliest_pickup_at, event_ids)| {
            json!({
                "group_id": (gid > 0).then_some(gid),
                "group_name": gname,
                "count": count,
                "earliest_pickup_at": earliest_pickup_at,
                "event_ids": event_ids,
            })
        })
        .collect();

    Ok(Json(json!({
        "total": total,
        "by_group": by_group,
    })))
}
