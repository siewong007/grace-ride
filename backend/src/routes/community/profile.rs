//! Member profile update endpoints.

use axum::{
    extract::State,
    http::{header, HeaderMap, HeaderValue},
    response::IntoResponse,
    Json,
};
use axum_extra::extract::{cookie::Cookie, CookieJar};
use serde::Deserialize;
use serde_json::{json, Value};

use crate::auth::{CurrentUser, SESSION_COOKIE, SESSION_COOKIE_SECURE};
use crate::error::{bad, conflict, forbidden, not_found, AppResult};
use crate::i18n::ErrorKey;
use crate::perms::{self, Act, Page};
use crate::state::AppState;
use crate::util::{audit, check_name, check_phone, now};

// ---------------- Profile ----------------

/// Avatar background colours. The client maps each key to a themed CSS class, so no
/// member-supplied colour ever reaches a style attribute.
pub const AVATAR_COLORS: &[&str] = &[
    "purple", "teal", "coral", "pink", "blue", "green", "amber", "gray", "white",
];
/// Avatar icons, drawn by the client from its own icon set.
pub const AVATAR_ICONS: &[&str] = &[
    "car",
    "heart",
    "star",
    "music",
    "sun",
    "leaf",
    "coffee",
    "book",
    "church",
    "bike",
    "smile",
    "flower",
    "grace_car",
    "peace_dove",
    "sunny_cloud",
    "happy_bear",
    "fellowship_cat",
    "joy_puppy",
    "star_lantern",
    "blossom_sprout",
    "grok",
    "muse",
    "initials",
];
/// Custom avatar foreground silhouettes (Bloub mascot shapes).
pub const AVATAR_SHAPES: &[&str] = &[
    "hexagon", "circle", "pebble", "squircle", "capsule", "triangle", "cloud", "droplet",
];
/// Custom avatar background container frames.
pub const AVATAR_BG_SHAPES: &[&str] = &[
    "circle", "squircle", "rounded", "hexagon", "cloud", "pebble",
];
/// Grok Bot Studio clay silhouettes (`grokbots.ai/studio` 8 shapes).
pub const GROKBOT_SHAPES: &[&str] = &[
    "circle", "pebble", "squircle", "capsule", "triangle", "hexagon", "cloud", "droplet",
];
/// Grok Bot Studio facial expressions (`grokbots.ai/studio` 16 faces).
pub const GROKBOT_FACES: &[&str] = &[
    "neutral",
    "attentive",
    "surprised",
    "excited",
    "happy",
    "laughing",
    "angry",
    "sad",
    "scared",
    "suspicious",
    "confused",
    "curious",
    "proud",
    "shy",
    "unimpressed",
    "sleepy",
];
/// Grok Bot Studio clay palette keys (`grokbots.ai/studio` 12 colours).
pub const GROKBOT_COLORS: &[&str] = &[
    "ink",
    "brown",
    "red",
    "orange",
    "amber",
    "green",
    "turquoise",
    "blue",
    "purple",
    "pink",
    "grey",
    "cream",
];

/// Returns whether `raw` is a valid `<bg_color>` or `<bg_color>:<bg_shape>` (empty resets).
pub(crate) fn is_valid_avatar_color(raw: &str) -> bool {
    if raw.is_empty() {
        return true;
    }
    let parts: Vec<&str> = raw.split(':').collect();
    match parts.as_slice() {
        [c] => AVATAR_COLORS.contains(c),
        [c, sh] => (c.is_empty() || AVATAR_COLORS.contains(c)) && AVATAR_BG_SHAPES.contains(sh),
        _ => false,
    }
}

/// Returns whether `raw` is a valid avatar icon, Bloub mascot, or Grok Bot Studio token.
pub(crate) fn is_valid_avatar_icon(raw: &str) -> bool {
    if raw.is_empty() {
        return true;
    }
    let parts: Vec<&str> = raw.split(':').collect();
    match parts.as_slice() {
        ["grokbot"] => true,
        ["grokbot", sh, face, col] => {
            GROKBOT_SHAPES.contains(sh)
                && GROKBOT_FACES.contains(face)
                && GROKBOT_COLORS.contains(col)
        }
        [ic] => AVATAR_ICONS.contains(ic),
        [ic, sh] => AVATAR_ICONS.contains(ic) && !sh.is_empty() && AVATAR_SHAPES.contains(sh),
        [ic, sh, fg] => {
            AVATAR_ICONS.contains(ic)
                && (sh.is_empty() || AVATAR_SHAPES.contains(sh))
                && !fg.is_empty()
                && AVATAR_COLORS.contains(fg)
        }
        _ => false,
    }
}

/// Validates `<bg_color>` or `<bg_color>:<bg_shape>` ("" resets to default neutral circle).
fn check_avatar_color(lang: crate::i18n::Lang, v: &Option<String>) -> AppResult<()> {
    let Some(raw) = v.as_deref() else {
        return Ok(());
    };
    if is_valid_avatar_color(raw) {
        Ok(())
    } else {
        Err(bad(lang, ErrorKey::InvalidAction))
    }
}

/// Validates `<icon>`, `<icon>:<shape>`, `<icon>::<fg_color>`, `<icon>:<shape>:<fg_color>`,
/// or Grok Bot Studio `grokbot` / `grokbot:<shape>:<face>:<color>`.
fn check_avatar_icon(lang: crate::i18n::Lang, v: &Option<String>) -> AppResult<()> {
    let Some(raw) = v.as_deref() else {
        return Ok(());
    };
    if is_valid_avatar_icon(raw) {
        Ok(())
    } else {
        Err(bad(lang, ErrorKey::InvalidAction))
    }
}

#[derive(Deserialize)]
pub(super) struct ProfileIn {
    /// Roughly every field is optional; callers may only send what changes,
    /// e.g. { "lang": "en" } from the language switcher.
    name: Option<String>,
    phone: Option<String>,
    photo_file_id: Option<i64>,
    /// Removes the profile photo; the avatar falls back to the icon or initial.
    clear_photo: Option<bool>,
    /// A key from [`AVATAR_COLORS`]; "" resets to the default background.
    avatar_color: Option<String>,
    /// A key from [`AVATAR_ICONS`]; "" shows the initial instead.
    avatar_icon: Option<String>,
    badges_opt_out: Option<bool>,
    lang: Option<String>,
    readiness_prompt_mins: Option<i64>,
    auto_lock_mins: Option<i64>,
    telegram_chat_id: Option<String>,
    whatsapp_opt_in: Option<bool>,
    push_opt_in: Option<bool>,
    caregiver_user_id: Option<i64>,
    clear_caregiver: Option<bool>,
    /// Hides the Getting started checklist on Home. Only `true` does anything: it is not un-hidden.
    onboarding_dismissed: Option<bool>,
}

pub(super) async fn update_profile(
    State(st): State<AppState>,
    u: CurrentUser,
    Json(req): Json<ProfileIn>,
) -> AppResult<Json<Value>> {
    if let Some(ref name) = req.name {
        check_name(u.lang, name)?;
    }
    if let Some(ref phone) = req.phone {
        check_phone(u.lang, phone)?;
    }
    if let Some(ref lang) = req.lang {
        if lang != "zh" && lang != "en" {
            return Err(bad(u.lang, ErrorKey::LanguageInvalid));
        }
    }
    if let Some(m) = req.readiness_prompt_mins {
        if !(0..=180).contains(&m) {
            return Err(bad(u.lang, ErrorKey::InvalidAction));
        }
    }
    if let Some(m) = req.auto_lock_mins {
        if !(-1..=1440).contains(&m) {
            return Err(bad(u.lang, ErrorKey::InvalidAction));
        }
        if u.perms.privileged() && !(0..=crate::security::PRIVILEGED_MAX_IDLE_MINS).contains(&m) {
            return Err(bad(u.lang, ErrorKey::PrivilegedIdleLockRequired));
        }
    }
    check_avatar_color(u.lang, &req.avatar_color)?;
    check_avatar_icon(u.lang, &req.avatar_icon)?;
    let mut tx = st.db.begin().await?;
    if let Some(f) = req.photo_file_id {
        let (mime,): (String,) =
            sqlx::query_as("SELECT mime FROM files WHERE id=$1 AND owner_id=$2 FOR KEY SHARE")
                .bind(f)
                .bind(u.id)
                .fetch_optional(&mut *tx)
                .await?
                .ok_or_else(|| forbidden(u.lang, ErrorKey::InvalidPhoto))?;
        if !mime.starts_with("image/") {
            return Err(bad(u.lang, ErrorKey::InvalidPhoto));
        }
    }
    if let Some(cg) = req.caregiver_user_id {
        if cg == u.id {
            return Err(bad(u.lang, ErrorKey::InvalidAction));
        }
        let ok: Option<(i64,)> = sqlx::query_as(
            "SELECT cg.id FROM users cg
             WHERE cg.id=$1 AND cg.status='active'
               AND EXISTS (
                   SELECT 1 FROM group_members g1
                   JOIN group_members g2 ON g2.group_id = g1.group_id
                   WHERE g1.user_id = $1 AND g2.user_id = $2
               )",
        )
        .bind(cg)
        .bind(u.id)
        .fetch_optional(&mut *tx)
        .await?;
        if ok.is_none() {
            return Err(bad(u.lang, ErrorKey::InvalidAction));
        }
    }
    let mut tg: Option<String> = None;
    let mut clear_tg_blocked = false;
    if let Some(ref raw_tg) = req.telegram_chat_id {
        let trimmed = raw_tg.trim();
        if trimmed.is_empty() {
            tg = Some(String::new());
            clear_tg_blocked = true;
        } else {
            let current_tg: String =
                sqlx::query_scalar("SELECT COALESCE(telegram_chat_id, '') FROM users WHERE id=$1")
                    .bind(u.id)
                    .fetch_one(&mut *tx)
                    .await?;
            if trimmed != current_tg.trim() {
                return Err(bad(u.lang, ErrorKey::TelegramPairingRequired));
            }
        }
    }
    sqlx::query(
        "UPDATE users SET
            name=COALESCE($1, name),
            phone=COALESCE($2, phone),
            photo_file_id=CASE WHEN $16 THEN NULL ELSE COALESCE($3, photo_file_id) END,
            avatar_color=CASE WHEN $17::TEXT IS NULL THEN avatar_color ELSE NULLIF($17, '') END,
            avatar_icon=CASE WHEN $18::TEXT IS NULL THEN avatar_icon ELSE NULLIF($18, '') END,
            badges_opt_out=COALESCE($4, badges_opt_out),
            lang=COALESCE($5, lang),
            readiness_prompt_mins=COALESCE($6, readiness_prompt_mins),
            auto_lock_mins=COALESCE($7, auto_lock_mins),
            telegram_chat_id=COALESCE($8, telegram_chat_id),
            whatsapp_opt_in=COALESCE($9, whatsapp_opt_in),
            push_opt_in=COALESCE($10, push_opt_in),
            caregiver_user_id=CASE WHEN $11 THEN NULL ELSE COALESCE($12, caregiver_user_id) END,
            onboarding_dismissed_at=CASE WHEN $14 THEN COALESCE(onboarding_dismissed_at, $15) ELSE onboarding_dismissed_at END
         WHERE id=$13",
    )
    .bind(req.name.as_deref().map(str::trim))
    .bind(req.phone.as_deref().map(str::trim))
    .bind(req.photo_file_id)
    .bind(req.badges_opt_out.map(|b| b as i64))
    .bind(req.lang.as_deref())
    .bind(req.readiness_prompt_mins)
    .bind(req.auto_lock_mins)
    .bind(tg.as_deref())
    .bind(req.whatsapp_opt_in.map(|b| b as i64))
    .bind(req.push_opt_in.map(|b| b as i64))
    .bind(req.clear_caregiver.unwrap_or(false))
    .bind(req.caregiver_user_id)
    .bind(u.id)
    .bind(req.onboarding_dismissed == Some(true))
    .bind(now())
    .bind(req.clear_photo.unwrap_or(false))
    .bind(req.avatar_color.as_deref())
    .bind(req.avatar_icon.as_deref())
    .execute(&mut *tx)
    .await?;
    if clear_tg_blocked {
        let _ = sqlx::query(
            "UPDATE user_notification_prefs SET telegram_blocked=0, updated_at=$2 WHERE user_id=$1 AND telegram_blocked=1",
        )
        .bind(u.id)
        .bind(now())
        .execute(&mut *tx)
        .await;
    }
    tx.commit().await?;
    // Which fields were sent, not their values: the log is read by staff.
    let changed: Vec<&str> = [
        ("name", req.name.is_some()),
        ("phone", req.phone.is_some()),
        (
            "photo",
            req.photo_file_id.is_some() || req.clear_photo.unwrap_or(false),
        ),
        (
            "avatar",
            req.avatar_color.is_some() || req.avatar_icon.is_some(),
        ),
        ("badges_opt_out", req.badges_opt_out.is_some()),
        ("lang", req.lang.is_some()),
        ("readiness_prompt", req.readiness_prompt_mins.is_some()),
        ("auto_lock", req.auto_lock_mins.is_some()),
        (
            "alerts",
            req.telegram_chat_id.is_some()
                || req.whatsapp_opt_in.is_some()
                || req.push_opt_in.is_some(),
        ),
        (
            "caregiver",
            req.caregiver_user_id.is_some() || req.clear_caregiver.unwrap_or(false),
        ),
        ("onboarding", req.onboarding_dismissed.is_some()),
    ]
    .into_iter()
    .filter_map(|(k, sent)| sent.then_some(k))
    .collect();
    audit(
        &st.db,
        Some(u.id),
        "profile.update",
        "user",
        Some(u.id),
        changed.join(", "),
    )
    .await;
    Ok(Json(json!({"ok": true})))
}

/// Self-service PDPA data portability export (`GET /api/me/export`).
/// Returns the member's own profile, transport, community, and finance records
/// while excluding credential secrets and other members' protected personal details.
pub(super) async fn export_my_data(
    State(st): State<AppState>,
    u: CurrentUser,
) -> AppResult<impl IntoResponse> {
    #[derive(sqlx::FromRow, serde::Serialize)]
    struct ProfileExport {
        id: i64,
        name: String,
        email: String,
        phone: String,
        photo_file_id: Option<i64>,
        avatar_color: Option<String>,
        avatar_icon: Option<String>,
        roles: String,
        status: String,
        lang: String,
        terms_accepted_at: Option<String>,
        terms_version: i32,
        badges_opt_out: i64,
        carpool_enabled: i64,
        spare_seats: i64,
        readiness_prompt_mins: i64,
        gate_wait_mins: i64,
        auto_lock_mins: i64,
        caregiver_user_id: Option<i64>,
        telegram_chat_id: String,
        whatsapp_opt_in: i64,
        push_opt_in: i64,
        created_at: String,
    }

    let profile: ProfileExport = sqlx::query_as(
        "SELECT id, name, email, phone, photo_file_id, avatar_color, avatar_icon,
                roles, status, lang, terms_accepted_at, terms_version, badges_opt_out,
                carpool_enabled, spare_seats, readiness_prompt_mins, gate_wait_mins,
                auto_lock_mins, caregiver_user_id, telegram_chat_id, whatsapp_opt_in,
                push_opt_in, created_at
         FROM users WHERE id = $1",
    )
    .bind(u.id)
    .fetch_optional(&st.db)
    .await?
    .ok_or_else(|| not_found(u.lang))?;

    let groups: Vec<Value> = sqlx::query_as::<_, (i64, String)>(
        "SELECT g.id, g.name FROM group_members gm
         JOIN groups g ON g.id = gm.group_id
         WHERE gm.user_id = $1 ORDER BY g.id",
    )
    .bind(u.id)
    .fetch_all(&st.db)
    .await?
    .into_iter()
    .map(|(id, name)| json!({ "id": id, "name": name }))
    .collect();

    let family: Option<Value> = sqlx::query_as::<_, (i64, String, String, String)>(
        "SELECT f.id, f.name, CASE WHEN f.owner_id = $1 THEN 'owner' ELSE 'member' END, f.created_at
         FROM family_members fm
         JOIN families f ON f.id = fm.family_id
         WHERE fm.user_id = $1",
    )
    .bind(u.id)
    .fetch_optional(&st.db)
    .await?
    .map(|(id, name, role, created_at)| {
        json!({ "family_id": id, "name": name, "role": role, "created_at": created_at })
    });

    let proxy_riders: Vec<Value> = sqlx::query_as::<
        _,
        (i64, String, String, String, String, Option<i64>, String, String, String),
    >(
        "SELECT id, name, phone, relationship, notes, area_id, pickup_address, gate_notes, created_at
         FROM proxy_riders WHERE user_id = $1 ORDER BY id",
    )
    .bind(u.id)
    .fetch_all(&st.db)
    .await?
    .into_iter()
    .map(
        |(id, name, phone, relationship, notes, area_id, pickup_address, gate_notes, created_at)| {
            json!({
                "id": id,
                "name": name,
                "phone": phone,
                "relationship": relationship,
                "notes": notes,
                "area_id": area_id,
                "pickup_address": pickup_address,
                "gate_notes": gate_notes,
                "created_at": created_at,
            })
        },
    )
    .collect();

    let saved_places: Vec<Value> = sqlx::query_as::<
        _,
        (
            i64,
            String,
            Option<i64>,
            String,
            String,
            Option<f64>,
            Option<f64>,
            i64,
            String,
        ),
    >(
        "SELECT id, label, area_id, address, gate_notes, lat, lng, is_default, created_at
         FROM saved_places WHERE user_id = $1 ORDER BY id",
    )
    .bind(u.id)
    .fetch_all(&st.db)
    .await?
    .into_iter()
    .map(
        |(id, label, area_id, address, gate_notes, lat, lng, is_default, created_at)| {
            json!({
                "id": id,
                "label": label,
                "area_id": area_id,
                "address": address,
                "gate_notes": gate_notes,
                "lat": lat,
                "lng": lng,
                "is_default": is_default == 1,
                "created_at": created_at,
            })
        },
    )
    .collect();

    let driver_areas: Vec<Value> = sqlx::query_as::<_, (i64, String)>(
        "SELECT a.id, a.name FROM driver_areas da
         JOIN areas a ON a.id = da.area_id
         WHERE da.user_id = $1 ORDER BY a.id",
    )
    .bind(u.id)
    .fetch_all(&st.db)
    .await?
    .into_iter()
    .map(|(id, name)| json!({ "id": id, "name": name }))
    .collect();

    let vehicles: Vec<Value> = sqlx::query_as::<
        _,
        (i64, String, String, String, i64, String, i64, i64, i64, i64, String),
    >(
        "SELECT id, model, color, plate, seats, vehicle_type, is_active, wheelchair_ok, low_step, child_seat, created_at
         FROM vehicles WHERE user_id = $1 ORDER BY id",
    )
    .bind(u.id)
    .fetch_all(&st.db)
    .await?
    .into_iter()
    .map(
        |(id, model, color, plate, seats, vehicle_type, is_active, wheelchair_ok, low_step, child_seat, created_at)| {
            json!({
                "id": id,
                "model": model,
                "color": color,
                "plate": plate,
                "seats": seats,
                "vehicle_type": vehicle_type,
                "is_active": is_active == 1,
                "wheelchair_ok": wheelchair_ok == 1,
                "low_step": low_step == 1,
                "child_seat": child_seat == 1,
                "created_at": created_at,
            })
        },
    )
    .collect();

    let event_signups: Vec<Value> = sqlx::query_as::<
        _,
        (
            i64,
            String,
            String,
            String,
            i64,
            i64,
            i64,
            Option<i64>,
            Option<i64>,
            String,
        ),
    >(
        "SELECT es.event_id, e.title, e.starts_at, es.status, es.need_ride, es.self_transport,
                es.offer_drive, es.attended, es.as_group_id, es.created_at
         FROM event_signups es
         JOIN events e ON e.id = es.event_id
         WHERE es.user_id = $1 ORDER BY es.event_id DESC",
    )
    .bind(u.id)
    .fetch_all(&st.db)
    .await?
    .into_iter()
    .map(
        |(
            event_id,
            title,
            starts_at,
            status,
            need_ride,
            self_transport,
            offer_drive,
            attended,
            as_group_id,
            created_at,
        )| {
            json!({
                "event_id": event_id,
                "event_title": title,
                "starts_at": starts_at,
                "status": status,
                "need_ride": need_ride == 1,
                "self_transport": self_transport == 1,
                "offer_drive": offer_drive == 1,
                "attended": attended.map(|v| v == 1),
                "as_group_id": as_group_id,
                "created_at": created_at,
            })
        },
    )
    .collect();

    let rides_as_passenger: Vec<Value> = sqlx::query_as::<
        _,
        (
            i64,
            Option<i64>,
            String,
            i64,
            String,
            String,
            i64,
            String,
            String,
            String,
            String,
            i64,
            String,
            String,
            String,
        ),
    >(
        "SELECT id, event_id, pickup_at, pickup_area_id, pickup_address, destination, seats,
                assistance, notes, status, leg, is_proxy, rider_name, rider_phone, created_at
         FROM rides WHERE passenger_id = $1 ORDER BY id DESC",
    )
    .bind(u.id)
    .fetch_all(&st.db)
    .await?
    .into_iter()
    .map(
        |(
            id,
            event_id,
            pickup_at,
            pickup_area_id,
            pickup_address,
            destination,
            seats,
            assistance,
            notes,
            status,
            leg,
            is_proxy,
            rider_name,
            rider_phone,
            created_at,
        )| {
            json!({
                "id": id,
                "event_id": event_id,
                "pickup_at": pickup_at,
                "pickup_area_id": pickup_area_id,
                "pickup_address": pickup_address,
                "destination": destination,
                "seats": seats,
                "assistance": assistance,
                "notes": notes,
                "status": status,
                "leg": leg,
                "is_proxy": is_proxy == 1,
                "rider_name": rider_name,
                "rider_phone": rider_phone,
                "created_at": created_at,
            })
        },
    )
    .collect();

    let rides_as_driver: Vec<Value> = sqlx::query_as::<
        _,
        (
            i64,
            Option<i64>,
            String,
            i64,
            String,
            String,
            i64,
            String,
            String,
            i64,
            String,
            Option<i64>,
            bool,
            Vec<i64>,
        ),
    >(
        "SELECT r.id, r.event_id, r.pickup_at, r.pickup_area_id, a.name, r.destination, r.seats,
                r.status, r.leg, r.reimbursement_amount_cents, r.created_at,
                e.created_by, COALESCE(eg_agg.event_is_all, false),
                COALESCE(eg_agg.event_group_ids, '{}'::BIGINT[])
         FROM rides r
         JOIN areas a ON a.id = r.pickup_area_id
         LEFT JOIN events e ON e.id = r.event_id
         LEFT JOIN LATERAL (
             SELECT bool_or(g.is_all = 1) AS event_is_all,
                    array_agg(eg.group_id) AS event_group_ids
             FROM event_groups eg
             JOIN groups g ON g.id = eg.group_id
             WHERE eg.event_id = r.event_id
         ) eg_agg ON r.event_id IS NOT NULL
         WHERE r.driver_id = $1
         ORDER BY r.id DESC",
    )
    .bind(u.id)
    .fetch_all(&st.db)
    .await?
    .into_iter()
    .map(
        |(
            id,
            event_id,
            pickup_at,
            pickup_area_id,
            area_name,
            destination,
            seats,
            status,
            leg,
            reimb_cents,
            created_at,
            ev_created_by,
            ev_is_all,
            ev_group_ids,
        )| {
            let show_address = matches!(status.as_str(), "confirmed" | "in_progress");
            let visible_destination = if !show_address && leg == "return" {
                area_name
            } else {
                destination
            };
            let visible_event_id = event_id.filter(|_| {
                crate::audience::sees_event(
                    &u,
                    ev_created_by.unwrap_or(0),
                    ev_is_all,
                    &ev_group_ids,
                )
            });
            json!({
                "id": id,
                "event_id": visible_event_id,
                "pickup_at": pickup_at,
                "pickup_area_id": pickup_area_id,
                "destination": visible_destination,
                "seats": seats,
                "status": status,
                "leg": leg,
                "reimbursement_amount_cents": reimb_cents,
                "created_at": created_at,
            })
        },
    )
    .collect();

    let reimbursements: Vec<Value> = sqlx::query_as::<
        _,
        (i64, String, i64, String, String, String, String, Option<String>, String),
    >(
        "SELECT id, kind, amount_cents, description, payee_name, payee_phone, status, paid_at, created_at
         FROM reimbursements WHERE user_id = $1 ORDER BY id DESC",
    )
    .bind(u.id)
    .fetch_all(&st.db)
    .await?
    .into_iter()
    .map(
        |(id, kind, amount_cents, description, payee_name, payee_phone, status, paid_at, created_at)| {
            json!({
                "id": id,
                "kind": kind,
                "amount_cents": amount_cents,
                "description": description,
                "payee_name": payee_name,
                "payee_phone": payee_phone,
                "status": status,
                "paid_at": paid_at,
                "created_at": created_at,
            })
        },
    )
    .collect();

    let settlement_shares: Vec<Value> = sqlx::query_as::<
        _,
        (
            i64,
            i64,
            String,
            i64,
            i64,
            String,
            String,
            Option<String>,
            String,
            String,
        ),
    >(
        "SELECT ss.id, ss.settlement_id, s.title, ss.amount_cents, ss.paid_cents, ss.status,
                ss.txn_ref, ss.paid_date, ss.note, ss.updated_at
         FROM settlement_shares ss
         JOIN settlements s ON s.id = ss.settlement_id
         WHERE ss.user_id = $1 ORDER BY ss.id DESC",
    )
    .bind(u.id)
    .fetch_all(&st.db)
    .await?
    .into_iter()
    .map(
        |(
            id,
            settlement_id,
            title,
            amount_cents,
            paid_cents,
            status,
            txn_ref,
            paid_date,
            note,
            updated_at,
        )| {
            json!({
                "id": id,
                "settlement_id": settlement_id,
                "settlement_title": title,
                "amount_cents": amount_cents,
                "paid_cents": paid_cents,
                "status": status,
                "txn_ref": txn_ref,
                "paid_date": paid_date,
                "note": note,
                "updated_at": updated_at,
            })
        },
    )
    .collect();

    let help_tickets: Vec<Value> = sqlx::query_as::<_, (i64, Option<i64>, String, String, String)>(
        "SELECT id, ride_id, subject, status, created_at
         FROM help_tickets WHERE user_id = $1 ORDER BY id DESC",
    )
    .bind(u.id)
    .fetch_all(&st.db)
    .await?
    .into_iter()
    .map(|(id, ride_id, subject, status, created_at)| {
        json!({
            "id": id,
            "ride_id": ride_id,
            "subject": subject,
            "status": status,
            "created_at": created_at,
        })
    })
    .collect();

    let notifications: Vec<Value> =
        sqlx::query_as::<_, (i64, String, String, String, String, Option<String>, String)>(
            "SELECT id, title, body, link, category, read_at, created_at
             FROM notifications WHERE user_id = $1 ORDER BY id DESC LIMIT 500",
        )
        .bind(u.id)
        .fetch_all(&st.db)
        .await?
        .into_iter()
        .map(|(id, title, body, link, category, read_at, created_at)| {
            json!({
                "id": id,
                "title": title,
                "body": body,
                "link": link,
                "category": category,
                "read_at": read_at,
                "created_at": created_at,
            })
        })
        .collect();

    let notification_preferences: Option<Value> = sqlx::query_as::<
        _,
        (String, String, String, i64, i64, i64, String),
    >(
        "SELECT muted_categories::text, quiet_hours_start, quiet_hours_end, hide_lock_details,
                driver_remind_mins, telegram_blocked, updated_at
         FROM user_notification_prefs WHERE user_id = $1",
    )
    .bind(u.id)
    .fetch_optional(&st.db)
    .await?
    .map(
        |(muted, q_start, q_end, hide_lock, remind_mins, tg_blocked, updated_at)| {
            json!({
                "muted_categories": serde_json::from_str::<Value>(&muted).unwrap_or_else(|_| json!([])),
                "quiet_hours_start": q_start,
                "quiet_hours_end": q_end,
                "hide_lock_details": hide_lock == 1,
                "driver_remind_mins": remind_mins,
                "telegram_blocked": tg_blocked == 1,
                "updated_at": updated_at,
            })
        },
    );

    let passkeys: Vec<Value> = sqlx::query_as::<_, (i64, String, String, Option<String>)>(
        "SELECT id, label, created_at, last_used FROM passkeys WHERE user_id = $1 ORDER BY id",
    )
    .bind(u.id)
    .fetch_all(&st.db)
    .await?
    .into_iter()
    .map(|(id, label, created_at, last_used)| {
        json!({ "id": id, "label": label, "created_at": created_at, "last_used": last_used })
    })
    .collect();

    let oauth_accounts: Vec<Value> = sqlx::query_as::<_, (String, String, String)>(
        "SELECT provider, email, created_at FROM oauth_accounts WHERE user_id = $1 ORDER BY id",
    )
    .bind(u.id)
    .fetch_all(&st.db)
    .await?
    .into_iter()
    .map(|(provider, email, created_at)| {
        json!({ "provider": provider, "email": email, "created_at": created_at })
    })
    .collect();

    audit(&st.db, Some(u.id), "pdpa.export", "user", Some(u.id), "").await;

    let payload = json!({
        "exported_at": now(),
        "terms_version": crate::routes::auth::TERMS_VERSION,
        "profile": profile,
        "groups": groups,
        "family": family,
        "proxy_riders": proxy_riders,
        "saved_places": saved_places,
        "driver_profile": {
            "carpool_enabled": profile.carpool_enabled == 1,
            "spare_seats": profile.spare_seats,
            "areas": driver_areas,
        },
        "vehicles": vehicles,
        "event_signups": event_signups,
        "rides_as_passenger": rides_as_passenger,
        "rides_as_driver": rides_as_driver,
        "reimbursements": reimbursements,
        "settlement_shares": settlement_shares,
        "help_tickets": help_tickets,
        "notifications": notifications,
        "notification_preferences": notification_preferences,
        "passkeys": passkeys,
        "oauth_accounts": oauth_accounts,
    });

    let mut headers = HeaderMap::new();
    headers.insert(
        header::CONTENT_DISPOSITION,
        HeaderValue::from_static("attachment; filename=\"graceride-my-data.json\""),
    );
    Ok((headers, Json(payload)))
}

#[derive(Deserialize)]
pub struct ErasureRequest {
    pub reason: Option<String>,
    pub deactivate_now: Option<bool>,
}

/// PDPA self-service erasure / account deactivation request (`POST /api/me/erasure-request`).
/// Records an audit trail entry, notifies member admins, and optionally deactivates the account immediately.
pub async fn request_erasure(
    State(st): State<AppState>,
    jar: CookieJar,
    u: CurrentUser,
    Json(req): Json<ErasureRequest>,
) -> AppResult<(CookieJar, Json<Value>)> {
    let reason: String = req
        .reason
        .unwrap_or_default()
        .trim()
        .chars()
        .take(500)
        .collect();
    let deactivate = req.deactivate_now.unwrap_or(false);

    let out_jar = if deactivate {
        let mut tx = st.db.begin().await?;
        sqlx::query(
            "SELECT pg_advisory_xact_lock(hashtextextended('grace_ride_roles_mutation', 0))",
        )
        .execute(&mut *tx)
        .await?;
        let caller_roles_raw: Option<String> = sqlx::query_scalar(
            "SELECT roles FROM users WHERE id = $1 AND status = 'active' FOR UPDATE",
        )
        .bind(u.id)
        .fetch_optional(&mut *tx)
        .await?;
        let Some(caller_roles_raw) = caller_roles_raw else {
            return Err(not_found(u.lang));
        };
        let caller_roles = perms::parse_roles(&caller_roles_raw);
        let caller_perms = perms::for_roles(&mut *tx, &caller_roles).await?;
        let caller_is_superadmin = perms::is_superadmin(&caller_roles);
        let caller_has_role_admin = caller_perms.has(Page::AdminRoles, Act::Update);
        let caller_has_member_admin = caller_perms.has(Page::AdminMembers, Act::Update);

        if caller_is_superadmin || caller_has_role_admin || caller_has_member_admin {
            let super_cond = perms::sql_has_role("ou", perms::SUPERADMIN_ROLE);
            let role_adm_cond = perms::sql_holds("ou", perms::Perm(Page::AdminRoles, Act::Update));
            let mem_adm_cond = perms::sql_holds("ou", perms::Perm(Page::AdminMembers, Act::Update));
            let (has_other_superadmin, has_other_role_admin, has_other_any_admin): (bool, bool, bool) =
                sqlx::query_as(crate::dyn_sql!(
                    "SELECT
                        EXISTS (SELECT 1 FROM users ou WHERE ou.id <> $1 AND {super_cond}),
                        EXISTS (SELECT 1 FROM users ou WHERE ou.id <> $1 AND ({super_cond} OR {role_adm_cond})),
                        EXISTS (SELECT 1 FROM users ou WHERE ou.id <> $1 AND ({super_cond} OR {role_adm_cond} OR {mem_adm_cond}))"
                ))
                .bind(u.id)
                .fetch_one(&mut *tx)
                .await?;
            if (caller_is_superadmin && !has_other_superadmin)
                || (caller_has_role_admin && !has_other_role_admin)
                || ((caller_has_member_admin || caller_has_role_admin) && !has_other_any_admin)
            {
                return Err(conflict(u.lang, ErrorKey::LastActiveAdmin));
            }
        }

        sqlx::query(
            "UPDATE users
             SET status = 'disabled', calendar_token_hash = NULL, telegram_chat_id = ''
             WHERE id = $1",
        )
        .bind(u.id)
        .execute(&mut *tx)
        .await?;
        sqlx::query(
            "UPDATE invites SET expires_at = $2 WHERE kind = 'recovery' AND user_id = $1 AND used_at IS NULL",
        )
        .bind(u.id)
        .bind(crate::util::minutes_ago(1))
        .execute(&mut *tx)
        .await?;
        for q in [
            "DELETE FROM sessions WHERE user_id = $1",
            "DELETE FROM auth_challenges WHERE user_id = $1",
            "DELETE FROM password_reset_tokens WHERE user_id = $1",
            "DELETE FROM passkey_resets WHERE user_id = $1",
            "DELETE FROM oauth_states WHERE user_id = $1",
            "DELETE FROM telegram_link_tokens WHERE user_id = $1",
            "DELETE FROM push_subscriptions WHERE user_id = $1",
            "DELETE FROM mobile_push_tokens WHERE user_id = $1",
        ] {
            sqlx::query(q).bind(u.id).execute(&mut *tx).await?;
        }

        crate::workflow::set_tx_actor_context(
            &mut tx,
            Some(u.id),
            Some("会员提交账号删除请求并停用 / Member requested deactivation"),
        )
        .await?;
        let released_rides: Vec<(i64, i64, String)> = sqlx::query_as(
            "UPDATE rides
             SET status = 'pending_driver', driver_id = NULL, trip_id = NULL,
                 needs_attention = CASE WHEN status IN ('confirmed','pending_driver_confirm') THEN 1 ELSE 0 END,
                 attention_reason = '原司机已提交账号停用请求，需重新安排',
                 updated_at = $2
             WHERE driver_id = $1
               AND status IN ('pending_passenger','pending_approval','pending_driver_confirm','confirmed')
             RETURNING id, passenger_id, status",
        )
        .bind(u.id)
        .bind(now())
        .fetch_all(&mut *tx)
        .await?;
        sqlx::query(
            "UPDATE plan_visitors
             SET driver_id = NULL
             WHERE driver_id = $1
               AND event_id IN (SELECT id FROM events WHERE status = 'published')",
        )
        .bind(u.id)
        .execute(&mut *tx)
        .await?;

        tx.commit().await?;
        st.session_cache.invalidate_user(u.id);
        crate::stream::revoke_user(u.id);

        for (ride_id, passenger_id, _) in released_rides {
            crate::util::notify(
                &st.db,
                passenger_id,
                ("司机已停用账号", "Driver deactivated account"),
                (
                    &format!("{} 已停用账号，工作人员正在为您重新安排司机", u.name),
                    &format!(
                        "{} deactivated their account; coordinators are arranging another driver",
                        u.name
                    ),
                ),
                &format!("/rides/{ride_id}"),
            )
            .await;
        }

        jar.remove(Cookie::build(SESSION_COOKIE).path("/").build())
            .remove(
                Cookie::build(SESSION_COOKIE_SECURE)
                    .path("/")
                    .secure(true)
                    .build(),
            )
    } else {
        jar
    };

    let detail = if reason.is_empty() {
        format!("deactivate_now={deactivate}")
    } else {
        format!("deactivate_now={deactivate}; reason={reason}")
    };
    audit(
        &st.db,
        Some(u.id),
        "pdpa.erasure_request",
        "user",
        Some(u.id),
        &detail,
    )
    .await;

    let (zh_title, en_title) = if deactivate {
        (
            "会员请求删除数据并已停用账号",
            "Member requested erasure and deactivated account",
        )
    } else {
        (
            "会员提交个人数据删除请求",
            "Member submitted PDPA erasure request",
        )
    };
    let zh_body = format!(
        "{}（#{}）提交了删除/注销请求{}",
        u.name,
        u.id,
        if reason.is_empty() {
            String::new()
        } else {
            format!("：{reason}")
        }
    );
    let en_body = format!(
        "{} (#{}) requested account/data erasure{}",
        u.name,
        u.id,
        if reason.is_empty() {
            String::new()
        } else {
            format!(": {reason}")
        }
    );
    crate::util::notify_perm(
        &st.db,
        Page::AdminMembers,
        Act::Update,
        (zh_title, en_title),
        (&zh_body, &en_body),
        "/admin/members",
    )
    .await;

    Ok((
        out_jar,
        Json(json!({ "ok": true, "deactivated": deactivate })),
    ))
}
