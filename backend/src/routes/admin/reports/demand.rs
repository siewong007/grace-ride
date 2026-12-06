//! Admin ride-demand breakdown reports by area, church group, and time slot (SQL-aggregated).

use std::collections::HashMap;

use axum::{
    extract::{Query, State},
    Json,
};
use serde_json::{json, Value};

use super::{parse_period_window, prev_period_window, PeriodQuery};
use crate::auth::CurrentUser;
use crate::error::{forbidden, AppResult};
use crate::i18n::ErrorKey;
use crate::perms::{sql_holds, Act, Page, Perm};
use crate::state::AppState;
use crate::util::require;

pub(in crate::routes::admin) async fn demand_report(
    State(st): State<AppState>,
    u: CurrentUser,
    Query(q): Query<PeriodQuery>,
) -> AppResult<Json<Value>> {
    require(&u, Page::AdminReports, Act::View)?;
    if !(u.can(Page::AdminRides, Act::View) || u.can(Page::AdminPlan, Act::View)) {
        return Err(forbidden(u.lang, ErrorKey::NoPermission));
    }

    let w = parse_period_window(
        u.lang,
        q.month.as_deref(),
        q.range.as_deref(),
        q.from.as_deref(),
        q.to.as_deref(),
    )?;

    let global_scope = u.traffic_is_global();
    let scope_creator: Option<i64> = if global_scope { None } else { Some(u.id) };

    let mut ride_extra_sql = String::new();
    let mut ride_extra_binds = Vec::new();
    if let Some(cid) = scope_creator {
        ride_extra_binds.push(cid);
        ride_extra_sql.push_str(&format!(
            " AND r.event_id IN (SELECT id FROM events WHERE created_by = ${})",
            2 + ride_extra_binds.len()
        ));
    }
    if let Some(gid) = q.group_id {
        ride_extra_binds.push(gid);
        ride_extra_sql.push_str(&format!(
            " AND r.as_group_id = ${}",
            2 + ride_extra_binds.len()
        ));
    }

    #[derive(sqlx::FromRow, Default)]
    struct TotalsRow {
        total_requests: i64,
        fulfilled: i64,
        pending_confirmation: i64,
        unfilled: i64,
        completed: i64,
        no_show: i64,
        alt_transport: i64,
        cancelled_total: i64,
        cancelled_unassigned: i64,
        wheelchair_requests: i64,
        stroller_requests: i64,
        oxygen_requests: i64,
        return_requests: i64,
        proxy_rides: i64,
        seats_unfilled: i64,
        active_drivers: i64,
        unique_passengers: i64,
    }

    #[derive(sqlx::FromRow)]
    struct AreaAggRow {
        area_id: i64,
        area_zh: String,
        area_en: String,
        total: i64,
        fulfilled: i64,
        unfilled: i64,
        cancelled_unassigned: i64,
        seats_needed: i64,
        seats_unfilled: i64,
    }

    #[derive(sqlx::FromRow)]
    struct SlotAggRow {
        weekday: i32,
        bucket_h: i32,
        total: i64,
        fulfilled: i64,
        unfilled: i64,
        cancelled_unassigned: i64,
        seats_needed: i64,
    }

    #[derive(sqlx::FromRow)]
    struct GroupAggRow {
        group_id: Option<i64>,
        group_name: Option<String>,
        total: i64,
        fulfilled: i64,
        unfilled: i64,
        seats_needed: i64,
    }

    let totals_sql = format!(
        "SELECT
            COUNT(*) FILTER (WHERE r.status <> 'cancelled')::BIGINT AS total_requests,
            COUNT(*) FILTER (WHERE r.status IN ('confirmed', 'in_progress', 'completed'))::BIGINT AS fulfilled,
            COUNT(*) FILTER (WHERE r.status NOT IN ('cancelled', 'no_show', 'alt_transport', 'confirmed', 'in_progress', 'completed') AND r.driver_id IS NOT NULL)::BIGINT AS pending_confirmation,
            COUNT(*) FILTER (WHERE r.status NOT IN ('cancelled', 'no_show', 'alt_transport') AND r.driver_id IS NULL)::BIGINT AS unfilled,
            COUNT(*) FILTER (WHERE r.status = 'completed')::BIGINT AS completed,
            COUNT(*) FILTER (WHERE r.status = 'no_show')::BIGINT AS no_show,
            COUNT(*) FILTER (WHERE r.status = 'alt_transport')::BIGINT AS alt_transport,
            COUNT(*) FILTER (WHERE r.status = 'cancelled')::BIGINT AS cancelled_total,
            COUNT(*) FILTER (WHERE r.status = 'cancelled' AND r.driver_id IS NULL)::BIGINT AS cancelled_unassigned,
            COUNT(*) FILTER (WHERE r.status <> 'cancelled' AND (LOWER(COALESCE(r.assistance, '')) LIKE '%wheelchair%' OR COALESCE(r.assistance, '') LIKE '%轮椅%'))::BIGINT AS wheelchair_requests,
            COUNT(*) FILTER (WHERE r.status <> 'cancelled' AND (LOWER(COALESCE(r.assistance, '')) LIKE '%stroller%' OR COALESCE(r.assistance, '') LIKE '%婴儿车%' OR COALESCE(r.assistance, '') LIKE '%推车%'))::BIGINT AS stroller_requests,
            COUNT(*) FILTER (WHERE r.status <> 'cancelled' AND (LOWER(COALESCE(r.assistance, '')) LIKE '%oxygen%' OR COALESCE(r.assistance, '') LIKE '%氧气%'))::BIGINT AS oxygen_requests,
            COUNT(*) FILTER (WHERE r.status <> 'cancelled' AND COALESCE(r.leg, 'outbound') = 'return')::BIGINT AS return_requests,
            COUNT(*) FILTER (WHERE r.status <> 'cancelled' AND r.is_proxy = 1)::BIGINT AS proxy_rides,
            COALESCE(SUM(r.seats) FILTER (WHERE r.status NOT IN ('cancelled', 'no_show', 'alt_transport') AND r.driver_id IS NULL), 0)::BIGINT AS seats_unfilled,
            COUNT(DISTINCT r.driver_id) FILTER (WHERE r.status <> 'cancelled' AND r.driver_id IS NOT NULL)::BIGINT AS active_drivers,
            COUNT(DISTINCT r.passenger_id) FILTER (WHERE r.status <> 'cancelled')::BIGINT AS unique_passengers
         FROM rides r
         WHERE r.pickup_at >= $1 AND r.pickup_at < $2{ride_extra_sql}"
    );

    let by_area_sql = format!(
        "SELECT r.pickup_area_id AS area_id,
                COALESCE(a.name, '') AS area_zh,
                COALESCE(a.name, '') AS area_en,
                COUNT(*) FILTER (WHERE r.status <> 'cancelled')::BIGINT AS total,
                COUNT(*) FILTER (WHERE r.status IN ('confirmed', 'in_progress', 'completed'))::BIGINT AS fulfilled,
                COUNT(*) FILTER (WHERE r.status NOT IN ('cancelled', 'no_show', 'alt_transport') AND r.driver_id IS NULL)::BIGINT AS unfilled,
                COUNT(*) FILTER (WHERE r.status = 'cancelled' AND r.driver_id IS NULL)::BIGINT AS cancelled_unassigned,
                COALESCE(SUM(r.seats) FILTER (WHERE r.status <> 'cancelled'), 0)::BIGINT AS seats_needed,
                COALESCE(SUM(r.seats) FILTER (WHERE r.status NOT IN ('cancelled', 'no_show', 'alt_transport') AND r.driver_id IS NULL), 0)::BIGINT AS seats_unfilled
         FROM rides r
         LEFT JOIN areas a ON a.id = r.pickup_area_id
         WHERE r.pickup_at >= $1 AND r.pickup_at < $2{ride_extra_sql}
         GROUP BY r.pickup_area_id, a.name
         HAVING COUNT(*) FILTER (WHERE r.status <> 'cancelled') > 0
             OR COUNT(*) FILTER (WHERE r.status = 'cancelled' AND r.driver_id IS NULL) > 0
         ORDER BY unfilled DESC, total DESC"
    );

    let by_slot_sql = format!(
        "SELECT
            EXTRACT(DOW FROM to_date(substring(r.pickup_at, 1, 10), 'YYYY-MM-DD'))::INT AS weekday,
            (LEAST(23, GREATEST(0, substring(r.pickup_at, 12, 2)::INT)) / 2) * 2 AS bucket_h,
            COUNT(*) FILTER (WHERE r.status <> 'cancelled')::BIGINT AS total,
            COUNT(*) FILTER (WHERE r.status IN ('confirmed', 'in_progress', 'completed'))::BIGINT AS fulfilled,
            COUNT(*) FILTER (WHERE r.status NOT IN ('cancelled', 'no_show', 'alt_transport') AND r.driver_id IS NULL)::BIGINT AS unfilled,
            COUNT(*) FILTER (WHERE r.status = 'cancelled' AND r.driver_id IS NULL)::BIGINT AS cancelled_unassigned,
            COALESCE(SUM(r.seats) FILTER (WHERE r.status <> 'cancelled'), 0)::BIGINT AS seats_needed
         FROM rides r
         WHERE r.pickup_at >= $1 AND r.pickup_at < $2{ride_extra_sql}
           AND r.pickup_at ~ '^[0-9]{{4}}-[0-9]{{2}}-[0-9]{{2}}T[0-9]{{2}}:'
         GROUP BY weekday, bucket_h
         HAVING COUNT(*) FILTER (WHERE r.status <> 'cancelled') > 0
             OR COUNT(*) FILTER (WHERE r.status = 'cancelled' AND r.driver_id IS NULL) > 0
         ORDER BY unfilled DESC, total DESC, weekday ASC, bucket_h ASC"
    );

    let by_group_sql = format!(
        "SELECT r.as_group_id AS group_id,
                g.name AS group_name,
                COUNT(*)::BIGINT AS total,
                COUNT(*) FILTER (WHERE r.status IN ('confirmed', 'in_progress', 'completed'))::BIGINT AS fulfilled,
                COUNT(*) FILTER (WHERE r.status NOT IN ('cancelled', 'no_show', 'alt_transport') AND r.driver_id IS NULL)::BIGINT AS unfilled,
                COALESCE(SUM(r.seats), 0)::BIGINT AS seats_needed
         FROM rides r
         LEFT JOIN groups g ON g.id = r.as_group_id
         WHERE r.pickup_at >= $1 AND r.pickup_at < $2{ride_extra_sql}
           AND r.status <> 'cancelled'
         GROUP BY r.as_group_id, g.name
         ORDER BY unfilled DESC, total DESC"
    );

    let mut totals_q = sqlx::query_as::<_, TotalsRow>(sqlx::AssertSqlSafe(&*totals_sql))
        .bind(&w.start)
        .bind(&w.end);
    let mut area_q = sqlx::query_as::<_, AreaAggRow>(sqlx::AssertSqlSafe(&*by_area_sql))
        .bind(&w.start)
        .bind(&w.end);
    let mut slot_q = sqlx::query_as::<_, SlotAggRow>(sqlx::AssertSqlSafe(&*by_slot_sql))
        .bind(&w.start)
        .bind(&w.end);
    let mut group_q = sqlx::query_as::<_, GroupAggRow>(sqlx::AssertSqlSafe(&*by_group_sql))
        .bind(&w.start)
        .bind(&w.end);
    for b in &ride_extra_binds {
        totals_q = totals_q.bind(*b);
        area_q = area_q.bind(*b);
        slot_q = slot_q.bind(*b);
        group_q = group_q.bind(*b);
    }

    let pv_scope_sql = if scope_creator.is_some() {
        " AND e.created_by = $3"
    } else {
        ""
    };
    let pv_sql = format!(
        "SELECT COUNT(*)::BIGINT, COALESCE(SUM(pv.seats), 0)::BIGINT
         FROM plan_visitors pv
         JOIN events e ON e.id = pv.event_id
         WHERE e.starts_at >= $1 AND e.starts_at < $2 AND e.status <> 'draft'{pv_scope_sql}"
    );
    let pv_fut = async {
        if q.group_id.is_some() {
            return Ok::<_, crate::error::AppError>((None, None));
        }
        let mut pq = sqlx::query_as::<_, (i64, i64)>(sqlx::AssertSqlSafe(&*pv_sql))
            .bind(&w.start)
            .bind(&w.end);
        if let Some(cid) = scope_creator {
            pq = pq.bind(cid);
        }
        let (cnt, seats) = pq.fetch_one(&st.db).await?;
        Ok((Some(cnt), Some(seats)))
    };

    let mut vp_sql = String::from(
        "SELECT COUNT(*)::BIGINT
         FROM visitor_passes vp
         JOIN events e ON e.id = vp.event_id
         WHERE e.starts_at >= $1 AND e.starts_at < $2 AND e.status <> 'draft'",
    );
    let mut vp_binds = Vec::new();
    if let Some(cid) = scope_creator {
        vp_binds.push(cid);
        vp_sql.push_str(&format!(" AND e.created_by = ${}", 2 + vp_binds.len()));
    }
    if let Some(gid) = q.group_id {
        vp_binds.push(gid);
        vp_sql.push_str(&format!(" AND vp.host_group_id = ${}", 2 + vp_binds.len()));
    }
    let mut vp_q = sqlx::query_scalar::<_, i64>(sqlx::AssertSqlSafe(&*vp_sql))
        .bind(&w.start)
        .bind(&w.end);
    for b in &vp_binds {
        vp_q = vp_q.bind(*b);
    }

    let drivers_fut = async {
        if !global_scope {
            return Ok::<_, crate::error::AppError>(HashMap::new());
        }
        let drive_cond = sql_holds("u", Perm(Page::Drive, Act::Create));
        let area_rows: Vec<(i64, i64)> = sqlx::query_as(crate::dyn_sql!(
            "SELECT da.area_id, COUNT(DISTINCT da.user_id)::BIGINT
             FROM driver_areas da
             JOIN users u ON u.id = da.user_id
             WHERE {drive_cond}
             GROUP BY da.area_id"
        ))
        .fetch_all(&st.db)
        .await?;
        Ok(area_rows.into_iter().collect())
    };

    let prev_win = prev_period_window(&w);
    let prev_sql = format!(
        "SELECT
            COUNT(*) FILTER (WHERE r.status <> 'cancelled')::BIGINT,
            COUNT(*) FILTER (WHERE r.status IN ('confirmed', 'in_progress', 'completed'))::BIGINT,
            COUNT(*) FILTER (WHERE r.status NOT IN ('cancelled', 'no_show', 'alt_transport') AND r.driver_id IS NULL)::BIGINT
         FROM rides r
         WHERE r.pickup_at >= $1 AND r.pickup_at < $2{ride_extra_sql}"
    );
    let prev_fut = async {
        let Some(pw) = prev_win.as_ref() else {
            return Ok::<_, crate::error::AppError>(None);
        };
        let mut pq = sqlx::query_as::<_, (i64, i64, i64)>(sqlx::AssertSqlSafe(&*prev_sql))
            .bind(&pw.start)
            .bind(&pw.end);
        for b in &ride_extra_binds {
            pq = pq.bind(*b);
        }
        let row = pq.fetch_one(&st.db).await?;
        Ok(Some((pw.period_label.clone(), row)))
    };

    let (
        totals,
        area_rows,
        slot_rows,
        group_rows,
        (plan_visitors_count, plan_visitors_seats),
        visitor_passes_count,
        drivers_by_area,
        prev_stats,
    ) = tokio::try_join!(
        async { Ok::<_, crate::error::AppError>(totals_q.fetch_one(&st.db).await?) },
        async { Ok::<_, crate::error::AppError>(area_q.fetch_all(&st.db).await?) },
        async { Ok::<_, crate::error::AppError>(slot_q.fetch_all(&st.db).await?) },
        async { Ok::<_, crate::error::AppError>(group_q.fetch_all(&st.db).await?) },
        pv_fut,
        async { Ok::<_, crate::error::AppError>(vp_q.fetch_one(&st.db).await?) },
        drivers_fut,
        prev_fut,
    )?;

    let area_list: Vec<Value> = area_rows
        .into_iter()
        .map(|b| {
            json!({
                "area_id": b.area_id,
                "area_name_zh": b.area_zh,
                "area_name_en": b.area_en,
                "total": b.total,
                "fulfilled": b.fulfilled,
                "unfilled": b.unfilled,
                "cancelled_unassigned": b.cancelled_unassigned,
                "seats_needed": b.seats_needed,
                "seats_unfilled": b.seats_unfilled,
                "fulfillment_rate_pct": if b.total > 0 { (b.fulfilled * 100) / b.total } else { 100 },
                "registered_drivers": if global_scope { Some(drivers_by_area.get(&b.area_id).copied().unwrap_or(0)) } else { None },
            })
        })
        .collect();

    let slot_list: Vec<Value> = slot_rows
        .into_iter()
        .map(|s| {
            let slot = format!("{:02}:00-{:02}:00", s.bucket_h, (s.bucket_h + 2).min(24));
            json!({
                "weekday": s.weekday as u32,
                "slot": slot,
                "total": s.total,
                "fulfilled": s.fulfilled,
                "unfilled": s.unfilled,
                "cancelled_unassigned": s.cancelled_unassigned,
                "seats_needed": s.seats_needed,
            })
        })
        .collect();

    let group_list: Vec<Value> = group_rows
        .into_iter()
        .map(|g| {
            json!({
                "group_id": g.group_id,
                "group_name": g.group_name,
                "total": g.total,
                "fulfilled": g.fulfilled,
                "unfilled": g.unfilled,
                "seats_needed": g.seats_needed,
                "fulfillment_rate_pct": if g.total > 0 { (g.fulfilled * 100) / g.total } else { 100 },
            })
        })
        .collect();

    let fulfillment_rate_pct = if totals.total_requests > 0 {
        (totals.fulfilled * 100) / totals.total_requests
    } else {
        100
    };

    let comparison =
        if let Some((prev_period, (prev_total, prev_fulfilled, prev_unfilled))) = prev_stats {
            let prev_rate = if prev_total > 0 {
                (prev_fulfilled * 100) / prev_total
            } else {
                100
            };
            json!({
                "prev_period": prev_period,
                "total_requests_delta": totals.total_requests - prev_total,
                "unfilled_delta": totals.unfilled - prev_unfilled,
                "fulfillment_rate_delta": fulfillment_rate_pct - prev_rate,
            })
        } else {
            Value::Null
        };

    Ok(Json(json!({
        "scope": if global_scope { "global" } else { "own_events" },
        "period": w.period_label,
        "range": w.range,
        "from": w.start,
        "to": w.display_to,
        "comparison": comparison,
        "totals": {
            "total_requests": totals.total_requests,
            "fulfilled": totals.fulfilled,
            "pending_confirmation": totals.pending_confirmation,
            "unfilled": totals.unfilled,
            "completed": totals.completed,
            "no_show": totals.no_show,
            "alt_transport": totals.alt_transport,
            "cancelled_total": totals.cancelled_total,
            "cancelled_unassigned": totals.cancelled_unassigned,
            "wheelchair_requests": totals.wheelchair_requests,
            "stroller_requests": totals.stroller_requests,
            "oxygen_requests": totals.oxygen_requests,
            "return_requests": totals.return_requests,
            "proxy_rides": totals.proxy_rides,
            "plan_visitors_count": plan_visitors_count,
            "plan_visitors_seats": plan_visitors_seats,
            "visitor_passes_count": visitor_passes_count,
            "seats_unfilled": totals.seats_unfilled,
            "active_drivers": totals.active_drivers,
            "unique_passengers": totals.unique_passengers,
            "fulfillment_rate_pct": fulfillment_rate_pct,
        },
        "by_area": area_list,
        "by_slot": slot_list,
        "by_group": group_list,
    })))
}
