//! 接送配对 workflow:
//! 乘客报名 → 司机选择 → 乘客接受 → 交通组批准 → 行程中 → 已完成
//! plus 临时变动 (driver withdraws, reassignment, cancellations, no-shows, Grab alternative),
//! per-trip chat and live location while a trip is in progress.

use axum::{
    extract::{Query, State},
    routing::{get, post, put},
    Json, Router,
};
use serde::Deserialize;
use serde_json::{json, Value};

use crate::auth::CurrentUser;
use crate::error::{not_found, AppResult};
use crate::perms::{Act, Page};
use crate::state::AppState;
use crate::util::Lang;

mod chat;
mod drafts;
mod driver;
mod driver_profile;
mod location;
mod passenger;
mod places;
mod proxy;
mod readiness;
mod schedules;
mod staff;

pub(crate) use driver::seat_capacity;
pub(crate) use passenger::{notify_area_drivers, resolve_assistance};
pub(crate) use readiness::{apply_readiness, ReadinessReq};
pub use schedules::{event_moved, process_recurring_schedules};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/areas", get(list_areas))
        .route("/places", get(search_places))
        .route(
            "/proxy-riders",
            get(proxy::list_proxy_riders).post(proxy::create_proxy_rider),
        )
        .route(
            "/proxy-riders/{id}",
            put(proxy::update_proxy_rider).delete(proxy::delete_proxy_rider),
        )
        .route(
            "/saved-places",
            get(places::list_saved_places).post(places::create_saved_place),
        )
        .route(
            "/saved-places/{id}",
            put(places::update_saved_place).delete(places::delete_saved_place),
        )
        .route(
            "/recurring-schedules",
            get(schedules::list_recurring_schedules).post(schedules::create_recurring_schedule),
        )
        .route(
            "/recurring-schedules/{id}",
            put(schedules::update_recurring_schedule).delete(schedules::delete_recurring_schedule),
        )
        .route(
            "/recurring-schedules/{id}/generate",
            post(schedules::generate_recurring_schedule),
        )
        .route(
            "/rides",
            get(passenger::my_rides).post(passenger::create_ride),
        )
        .route("/rides/{id}", get(passenger::get_ride))
        .route("/rides/{id}/cancel", post(passenger::cancel_ride))
        .route("/rides/{id}/respond", post(passenger::passenger_respond))
        .route("/rides/{id}/readiness", post(readiness::post_readiness))
        .route(
            "/rides/{id}/supper-choice",
            post(readiness::post_supper_choice),
        )
        .route(
            "/rides/{id}/driver-delay",
            post(readiness::post_driver_delay),
        )
        .route(
            "/rides/{id}/arrived-gate",
            post(readiness::post_arrived_gate),
        )
        .route("/rides/{id}/claim", post(driver::driver_claim))
        .route("/rides/{id}/withdraw", post(driver::driver_withdraw))
        .route(
            "/rides/{id}/confirm-assignment",
            post(driver::driver_confirm_assignment),
        )
        .route("/rides/{id}/start", post(driver::start_ride))
        .route("/rides/{id}/pickup", post(driver::pickup))
        .route("/rides/{id}/no-show", post(driver::no_show))
        .route("/rides/{id}/complete", post(driver::complete))
        .route("/rides/{id}/approve", post(staff::staff_approve))
        .route("/rides/{id}/return", post(staff::staff_return))
        .route("/rides/{id}/reassign", post(staff::staff_reassign))
        .route(
            "/rides/{id}/alt-transport",
            post(staff::staff_alt_transport),
        )
        .route(
            "/rides/{id}/reimbursement-excluded",
            axum::routing::put(staff::staff_set_reimbursement_excluded),
        )
        .route("/admin/ride-drafts", get(drafts::list_all_ride_drafts))
        .route(
            "/rides/{id}/drafts",
            get(drafts::list_ride_drafts).post(drafts::create_ride_draft),
        )
        .route(
            "/rides/{id}/drafts/{did}",
            put(drafts::update_ride_draft).delete(drafts::delete_ride_draft),
        )
        .route(
            "/rides/{id}/drafts/{did}/lock",
            post(drafts::acquire_ride_draft_lock).delete(drafts::release_ride_draft_lock),
        )
        .route(
            "/rides/{id}/drafts/{did}/request-approval",
            post(drafts::request_ride_draft_approval),
        )
        .route(
            "/rides/{id}/drafts/{did}/approve",
            post(drafts::approve_ride_draft),
        )
        .route(
            "/rides/{id}/drafts/{did}/return",
            post(drafts::return_ride_draft),
        )
        .route("/trips/{id}", get(get_trip))
        .route(
            "/rides/{id}/messages",
            get(chat::list_messages).post(chat::post_message),
        )
        .route("/rides/{id}/messages/read", post(chat::mark_read))
        .route("/rides/{id}/messages/{mid}/reactions", post(chat::react))
        .route("/rides/{id}/location", get(location::ride_location))
        .route(
            "/rides/{id}/passenger-location",
            post(location::post_passenger_location).delete(location::stop_passenger_location),
        )
        .route("/driver/requests", get(driver_profile::driver_requests))
        .route("/driver/schedule", get(driver_profile::driver_schedule))
        .route("/driver/route", get(driver_profile::driver_route))
        .route(
            "/driver/profile",
            get(driver_profile::get_driver_profile).put(driver_profile::put_driver_profile),
        )
        .route(
            "/driver/vehicles",
            get(driver_profile::list_driver_vehicles).post(driver_profile::create_driver_vehicle),
        )
        .route(
            "/driver/vehicles/{id}",
            put(driver_profile::update_driver_vehicle)
                .delete(driver_profile::delete_driver_vehicle),
        )
        .route(
            "/driver/vehicles/{id}/select",
            post(driver_profile::select_driver_vehicle),
        )
        .route(
            "/driver/location",
            post(location::post_location).delete(location::stop_location),
        )
        .route("/admin/rides", get(staff::admin_rides))
        .route("/admin/live", get(staff::admin_live))
        .route("/admin/drivers", get(staff::admin_drivers))
}

#[derive(sqlx::FromRow, Debug, Clone)]
pub struct RideRow {
    pub id: i64,
    pub passenger_id: i64,
    pub driver_id: Option<i64>,
    pub event_id: Option<i64>,
    pub trip_id: Option<i64>,
    pub pickup_at: String,
    pub pickup_area_id: i64,
    pub pickup_address: String,
    pub destination: String,
    pub seats: i64,
    pub assistance: String,
    pub notes: String,
    pub status: String,
    pub needs_attention: i64,
    pub attention_reason: String,
    pub started_at: Option<String>,
    pub picked_up_at: Option<String>,
    pub completed_at: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    pub area_name: String,
    pub p_name: String,
    pub p_phone: String,
    pub d_name: Option<String>,
    pub d_phone: Option<String>,
    pub d_photo_file_id: Option<i64>,
    pub d_avatar_color: Option<String>,
    pub d_avatar_icon: Option<String>,
    pub v_model: Option<String>,
    pub v_color: Option<String>,
    pub v_plate: Option<String>,
    pub v_type: Option<String>,
    pub v_wheelchair_ok: Option<i64>,
    pub v_low_step: Option<i64>,
    pub v_child_seat: Option<i64>,
    pub distance_km: Option<i64>,
    pub reimbursement_amount_cents: Option<i64>,
    pub reimbursement_excluded: i64,
    pub mileage_receipt_needed: i64,
    pub event_title: Option<String>,
    pub readiness_status: Option<String>,
    pub readiness_updated_at: Option<String>,
    pub delay_minutes: Option<i64>,
    pub arrived_at_gate_at: Option<String>,
    pub supper_choice: Option<String>,
    pub is_proxy: i64,
    pub rider_name: String,
    pub rider_phone: String,
    pub rider_relationship: String,
    pub leg: String,
    pub paired_ride_id: Option<i64>,
    /// The group the rider joined the event as (visitors: the visitor group).
    pub as_group_id: Option<i64>,
    pub as_group_name: Option<String>,
    /// The group drivers are matched on: `as_group_id`, or the host's group for a visitor.
    pub match_group_id: Option<i64>,
    pub event_created_by: Option<i64>,
    pub event_is_all: bool,
    pub event_group_ids: Vec<i64>,
    pub event_mileage_claimable: i64,
    /// The area the event is held in: the other end of the route fare.
    pub event_area_name: Option<String>,
    /// The fixed fare for pickup area ↔ event area, if the traffic lead has set one.
    pub route_fare_cents: Option<i64>,
}

pub(super) const RIDE_SELECT: &str = "SELECT r.id, r.passenger_id, r.driver_id, r.event_id, r.trip_id, r.pickup_at, r.pickup_area_id,
    r.pickup_address, r.destination, r.seats, r.assistance, r.notes, r.status, r.needs_attention, r.attention_reason,
    r.started_at, r.picked_up_at, r.completed_at, r.distance_km, r.reimbursement_amount_cents, r.reimbursement_excluded, r.mileage_receipt_needed, r.created_at, r.updated_at,
    a.name AS area_name, p.name AS p_name, p.phone AS p_phone, d.name AS d_name, d.phone AS d_phone,
    d.photo_file_id AS d_photo_file_id, d.avatar_color AS d_avatar_color, d.avatar_icon AS d_avatar_icon,
    v.model AS v_model, v.color AS v_color, v.plate AS v_plate, v.vehicle_type AS v_type,
    v.wheelchair_ok AS v_wheelchair_ok, v.low_step AS v_low_step, v.child_seat AS v_child_seat,
    e.title AS event_title,
    r.readiness_status, r.readiness_updated_at, r.delay_minutes, r.arrived_at_gate_at,
    COALESCE(r.supper_choice, 'unspecified') AS supper_choice,
    r.is_proxy, r.rider_name, r.rider_phone, r.rider_relationship,
    r.leg, r.paired_ride_id,
    r.as_group_id, ag.name AS as_group_name,
    CASE WHEN mg.is_all = 1 THEN NULL ELSE mg.id END AS match_group_id,
    e.created_by AS event_created_by,
    COALESCE(eg_agg.event_is_all, false) AS event_is_all,
    COALESCE(eg_agg.event_group_ids, '{}'::BIGINT[]) AS event_group_ids,
    COALESCE(e.mileage_claimable, 0) AS event_mileage_claimable,
    ea.name AS event_area_name,
    af.amount_cents AS route_fare_cents
    FROM rides r
    JOIN areas a ON a.id = r.pickup_area_id
    JOIN users p ON p.id = r.passenger_id
    LEFT JOIN users d ON d.id = r.driver_id
    LEFT JOIN vehicles v ON v.user_id = r.driver_id AND v.is_active = 1
    LEFT JOIN events e ON e.id = r.event_id
    LEFT JOIN groups ag ON ag.id = r.as_group_id
    LEFT JOIN areas ea ON ea.id = e.area_id
    LEFT JOIN area_fares af ON e.area_id IS NOT NULL
        AND af.area_a_id = LEAST(r.pickup_area_id, e.area_id)
        AND af.area_b_id = GREATEST(r.pickup_area_id, e.area_id)
    LEFT JOIN LATERAL (
        SELECT vp.host_group_id
        FROM visitor_passes vp
        WHERE vp.ride_id = r.id
        ORDER BY vp.id DESC LIMIT 1
    ) vp_latest ON TRUE
    LEFT JOIN groups mg ON mg.id = COALESCE(vp_latest.host_group_id, r.as_group_id)
    LEFT JOIN LATERAL (
        SELECT bool_or(g.is_all = 1) AS event_is_all,
               array_agg(eg.group_id) AS event_group_ids
        FROM event_groups eg
        JOIN groups g ON g.id = eg.group_id
        WHERE eg.event_id = r.event_id
    ) eg_agg ON r.event_id IS NOT NULL";

#[derive(sqlx::FromRow, Debug)]
pub(super) struct RideLight {
    pub(super) id: i64,
    pub(super) passenger_id: i64,
    pub(super) driver_id: Option<i64>,
    pub(super) trip_id: Option<i64>,
    pub(super) status: String,
    pub(super) picked_up_at: Option<String>,
    pub(super) destination: String,
    pub(super) event_created_by: Option<i64>,
}

pub(super) async fn load_ride_light(
    st: &AppState,
    lang: crate::i18n::Lang,
    id: i64,
) -> AppResult<RideLight> {
    sqlx::query_as::<_, RideLight>(
        "SELECT r.id, r.passenger_id, r.driver_id, r.trip_id, r.status, r.picked_up_at,
                r.destination, e.created_by AS event_created_by
         FROM rides r
         LEFT JOIN events e ON e.id = r.event_id
         WHERE r.id = $1",
    )
    .bind(id)
    .fetch_optional(&st.db)
    .await?
    .ok_or_else(|| not_found(lang))
}

pub async fn get_trip(
    State(st): State<AppState>,
    u: CurrentUser,
    axum::extract::Path(id): axum::extract::Path<i64>,
) -> AppResult<Json<Value>> {
    let row: Option<(
        i64,
        Option<i64>,
        Option<i64>,
        Option<i64>,
        String,
        String,
        Option<f64>,
        Option<String>,
        Option<String>,
        String,
        String,
    )> = sqlx::query_as(
        "SELECT id, driver_id, vehicle_id, event_id, leg, status, estimated_km, started_at, completed_at, created_at, updated_at
         FROM trips WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(&st.db)
    .await?;
    let Some((
        tid,
        driver_id,
        vehicle_id,
        event_id,
        leg,
        status,
        estimated_km,
        started_at,
        completed_at,
        created_at,
        updated_at,
    )) = row
    else {
        return Err(not_found(u.lang));
    };

    let member_of_trip: bool = sqlx::query_scalar(
        "SELECT EXISTS (
             SELECT 1 FROM rides WHERE trip_id = $1 AND (passenger_id = $2 OR driver_id = $2)
         )",
    )
    .bind(tid)
    .bind(u.id)
    .fetch_one(&st.db)
    .await?;
    let staff_view = u.can(Page::AdminRides, Act::View) || u.can(Page::AdminPlan, Act::View);
    let staff = if !staff_view {
        false
    } else if u.traffic_is_global() {
        true
    } else if let Some(eid) = event_id {
        // Scoped cell leaders and non-global custom roles may only view trips for events they created.
        let creator: Option<i64> =
            sqlx::query_scalar("SELECT created_by FROM events WHERE id = $1")
                .bind(eid)
                .fetch_optional(&st.db)
                .await?;
        creator == Some(u.id)
    } else {
        false
    };
    if !member_of_trip && !staff {
        return Err(crate::error::forbidden(
            u.lang,
            crate::i18n::ErrorKey::Forbidden,
        ));
    }

    let ride_ids: Vec<i64> =
        sqlx::query_scalar("SELECT id FROM rides WHERE trip_id = $1 ORDER BY id")
            .bind(tid)
            .fetch_all(&st.db)
            .await?;

    Ok(Json(json!({
        "id": tid,
        "driver_id": driver_id,
        "vehicle_id": vehicle_id,
        "event_id": event_id,
        "leg": leg,
        "status": status,
        "estimated_km": estimated_km,
        "started_at": started_at,
        "completed_at": completed_at,
        "created_at": created_at,
        "updated_at": updated_at,
        "ride_ids": ride_ids,
    })))
}

pub async fn load_ride(st: &AppState, lang: Lang, id: i64) -> AppResult<RideRow> {
    sqlx::query_as::<_, RideRow>(crate::dyn_sql!("{RIDE_SELECT} WHERE r.id = $1"))
        .bind(id)
        .fetch_optional(&st.db)
        .await?
        .ok_or(not_found(lang))
}

pub(super) async fn load_ride_on(
    conn: &mut sqlx::PgConnection,
    lang: Lang,
    id: i64,
) -> AppResult<RideRow> {
    sqlx::query_as::<_, RideRow>(crate::dyn_sql!("{RIDE_SELECT} WHERE r.id = $1"))
        .bind(id)
        .fetch_optional(&mut *conn)
        .await?
        .ok_or(not_found(lang))
}

/// The fixed driver fare for a ride's route, for rides to a mileage-claimable event held
/// in a known area. `amount_cents` is null while the traffic lead has not priced the pair.
fn route_fare(
    r: &RideRow,
    is_passenger: bool,
    is_driver: bool,
    staff: bool,
    u: &CurrentUser,
) -> Value {
    if r.reimbursement_excluded == 1 {
        return Value::Null;
    }
    let sees_event = staff
        || crate::audience::sees_event(
            u,
            r.event_created_by.unwrap_or(0),
            r.event_is_all,
            &r.event_group_ids,
        );
    let shown =
        sees_event && (is_driver || staff || (!is_passenger && u.can(Page::Drive, Act::View)));
    match (&r.event_area_name, r.event_mileage_claimable == 1 && shown) {
        (Some(to), true) => json!({
            "from": r.area_name,
            "to": to,
            "amount_cents": r.route_fare_cents,
        }),
        _ => Value::Null,
    }
}

/// Role-aware projection. Implements 按身份保护个人资料:
/// - home address only to the passenger, staff, and the assigned driver once approved;
/// - driver phone/vehicle to the passenger once a driver has chosen them;
/// - passenger phone to the driver once approved.
pub fn ride_json(r: &RideRow, u: &CurrentUser) -> Value {
    let is_passenger = r.passenger_id == u.id;
    let is_driver = r.driver_id == Some(u.id);
    let staff = traffic_can(u, r, Act::View);
    let approved = matches!(r.status.as_str(), "confirmed" | "in_progress");
    let show_address = is_passenger || staff || (is_driver && approved);
    let show_contact = is_passenger || staff || (is_driver && approved);
    let is_proxy = r.is_proxy == 1;
    let proxy = if is_proxy {
        Some(json!({
            "is_proxy": true,
            "rider_name": r.rider_name,
            "rider_phone": if show_contact { Some(r.rider_phone.clone()) } else { None },
            "rider_relationship": r.rider_relationship,
            "booker_name": r.p_name,
            "booker_phone": if show_contact { Some(r.p_phone.clone()) } else { None },
        }))
    } else {
        None
    };
    let driver = r.driver_id.map(|id| {
        json!({
            "id": id,
            "name": r.d_name,
            "photo_file_id": r.d_photo_file_id,
            "avatar_color": r.d_avatar_color,
            "avatar_icon": r.d_avatar_icon,
            "phone": if is_driver || staff || (is_passenger && approved) { r.d_phone.clone() } else { None },
            "vehicle": r.v_model.as_ref().map(|m| json!({
                "model": m,
                "color": r.v_color,
                "plate": r.v_plate,
                "type": r.v_type,
                "wheelchair_ok": r.v_wheelchair_ok.unwrap_or(0) == 1,
                "low_step": r.v_low_step.unwrap_or(0) == 1,
                "child_seat": r.v_child_seat.unwrap_or(0) == 1,
            })),
        })
    });
    json!({
        "id": r.id,
        "status": r.status,
        "leg": r.leg,
        "paired_ride_id": r.paired_ride_id,
        "pickup_at": r.pickup_at,
        "area": {"id": r.pickup_area_id, "name": r.area_name},
        "pickup_address": if show_address { Some(r.pickup_address.clone()) } else { None },
        "destination": if !show_address && r.leg == "return" {
            r.area_name.clone()
        } else {
            r.destination.clone()
        },
        "seats": r.seats,
        "assistance": r.assistance,
        "notes": if show_address { r.notes.clone() } else { String::new() },
        // Someone who may not see the event (an admin-assigned driver from outside its
        // groups, say) learns only that it is a church event.
        "event": r.event_id.map(|id| {
            let sees = is_passenger
                || staff
                || crate::audience::sees_event(u, r.event_created_by.unwrap_or(0), r.event_is_all, &r.event_group_ids);
            if sees {
                json!({"id": id, "title": r.event_title, "mileage_claimable": r.event_mileage_claimable == 1})
            } else {
                json!({"id": null, "title": null, "private": true})
            }
        }),
        "as_group": r.as_group_id.map(|id| json!({"id": id, "name": r.as_group_name})),
        "trip_id": r.trip_id,
        // The fixed fare the church pays the driver for this route (pickup area ↔ event
        // area). Shown to drivers and staff, not the rider: riders pay no fare.
        "route_fare": route_fare(r, is_passenger, is_driver, staff, u),
        "distance_km": r.distance_km,
        "reimbursement_amount_cents": r.reimbursement_amount_cents,
        "reimbursement_excluded": r.reimbursement_excluded == 1,
        "mileage_receipt_needed": r.mileage_receipt_needed == 1,
        "readiness_status": r.readiness_status.as_deref().unwrap_or("unconfirmed"),
        "readiness_updated_at": r.readiness_updated_at,
        "delay_minutes": r.delay_minutes.unwrap_or(0),
        "arrived_at_gate_at": r.arrived_at_gate_at,
        "supper_choice": r.supper_choice.as_deref().unwrap_or("unspecified"),
        "is_proxy": is_proxy,
        "proxy": proxy,
        "passenger": {
            "id": r.passenger_id,
            "name": if is_proxy && !r.rider_name.is_empty() {
                format!("{} (由 {} 代订)", r.rider_name, r.p_name)
            } else {
                r.p_name.clone()
            },
            "phone": if show_contact { Some(r.p_phone.clone()) } else { None },
        },
        "driver": driver,
        "needs_attention": r.needs_attention == 1,
        "attention_reason": if staff || is_passenger || is_driver { r.attention_reason.clone() } else { String::new() },
        "started_at": r.started_at,
        "picked_up_at": r.picked_up_at,
        "completed_at": r.completed_at,
        "created_at": r.created_at,
        "updated_at": r.updated_at,
        "viewer": {
            "is_passenger": is_passenger, "is_driver": is_driver, "is_staff": staff,
        },
    })
}

pub(super) fn can_view(r: &RideRow, u: &CurrentUser) -> bool {
    r.passenger_id == u.id
        || r.driver_id == Some(u.id)
        || traffic_can(u, r, Act::View)
        || (u.can(Page::Drive, Act::View)
            && r.status == "pending_driver"
            && crate::audience::drives_for(u, r.match_group_id))
}

/// Global traffic staff (traffic dashboard holders) manage every event. A cell group
/// leader also holds the traffic tools, but only for events they created.
pub(super) fn traffic_scope_ok(u: &CurrentUser, event_created_by: Option<i64>) -> bool {
    u.traffic_is_global() || event_created_by == Some(u.id)
}

/// Traffic-page permission for one ride, honouring the event scope above.
pub(crate) fn traffic_can_scope(u: &CurrentUser, event_created_by: Option<i64>, act: Act) -> bool {
    u.can(Page::AdminRides, act) && traffic_scope_ok(u, event_created_by)
}

/// Traffic-page permission for one ride, honouring the event scope above.
pub(crate) fn traffic_can(u: &CurrentUser, r: &RideRow, act: Act) -> bool {
    traffic_can_scope(u, r.event_created_by, act)
}

/// SQL condition limiting the traffic pages to events the caller created.
pub(super) fn traffic_owned_events_sql(u: &CurrentUser) -> String {
    format!(
        "(r.event_id IN (SELECT id FROM events WHERE created_by = {}))",
        u.id
    )
}

// ---------------- Areas ----------------

#[derive(Deserialize)]
struct PlacesQuery {
    q: String,
}

/// Address autocomplete for the pickup, destination and event location fields.
/// Signed-in members only, so the proxy can't be used by anyone on the internet.
async fn search_places(
    State(st): State<AppState>,
    u: CurrentUser,
    Query(q): Query<PlacesQuery>,
) -> AppResult<Json<Value>> {
    // Per member, and for the whole server: Photon bans by source IP, so it is the
    // total from this server that must stay modest.
    let minute = std::time::Duration::from_secs(60);
    if st
        .limiter
        .check(&format!("places:{}", u.id), 30, minute)
        .is_err()
        || st.limiter.check("places:all", 300, minute).is_err()
    {
        return Ok(Json(json!([])));
    }
    let hits = crate::routing::search_places(&st, &q.q, u.lang.code()).await;
    Ok(Json(json!(hits)))
}

pub(crate) fn assistance_compatible(assistance: &str, wheelchair_ok: i64, child_seat: i64) -> bool {
    let assist = assistance.trim().to_ascii_lowercase();
    let needs_wheelchair = assist.contains("wheelchair")
        || assist.contains("kerusi roda")
        || assistance.contains("轮椅")
        || assistance.contains("輪椅");
    let needs_child_seat = assist.contains("stroller")
        || assist.contains("child")
        || assist.contains("kereta sorong")
        || assistance.contains("婴儿车")
        || assistance.contains("嬰兒車")
        || assistance.contains("儿童座椅")
        || assistance.contains("兒童座椅")
        || assistance.contains("安全座椅");
    (!needs_wheelchair || wheelchair_ok != 0) && (!needs_child_seat || child_seat != 0)
}

async fn list_areas(State(st): State<AppState>, _u: CurrentUser) -> AppResult<Json<Value>> {
    let rows: Vec<(i64, String, i64, i64)> = sqlx::query_as(
        "SELECT a.id, a.name, a.active, COALESCE(ap.photo_count, 0)::BIGINT
         FROM areas a
         LEFT JOIN (SELECT area_id, COUNT(*)::BIGINT AS photo_count FROM area_photos GROUP BY area_id) ap ON ap.area_id = a.id
         ORDER BY a.name",
    )
    .fetch_all(&st.db)
    .await?;
    Ok(Json(json!(rows
        .into_iter()
        .map(|(id, name, a, photos)| json!({
            "id": id, "name": name, "active": a == 1, "photo_count": photos
        }))
        .collect::<Vec<_>>())))
}
