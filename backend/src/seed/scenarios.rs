use chrono::{Datelike, Duration, Weekday};
use serde_json::json;
use sqlx::PgPool;
use std::path::Path;

use super::bootstrap::insert_reference_data;
use super::helpers::{
    ensure_demo_batches, insert_member, kl, next_weekday, sync_identity_sequences, Rng,
    MINIMAL_PNG, SCENARIO_EVENT_ID_BASE, SCENARIO_ID_BASE,
};
use super::{DEMO_PASSWORD, SCENARIO_BATCH};
use crate::perms::{Act, Page, Perm};
use crate::routes::auth::hash_password;
use crate::util::{in_days, local_now, now, today_local};

/// Comprehensive scenario fixtures stamped with `SCENARIO_BATCH` covering every feature,
/// state transition, table, hierarchy, and workflow without colliding with `seed_core`,
/// `seed_edge`, or `seed_scale`.
pub async fn seed_scenarios(db: &PgPool) -> anyhow::Result<()> {
    seed_scenarios_with_uploads(db, None).await
}

/// Like [`seed_scenarios`], and when `uploads_dir` is provided, writes real minimal PNG
/// artifacts for all seeded `files` rows so `/api/files/{id}` downloads succeed end-to-end.
pub async fn seed_scenarios_with_uploads(
    db: &PgPool,
    uploads_dir: Option<&Path>,
) -> anyhow::Result<()> {
    insert_reference_data(db).await?;
    ensure_demo_batches(db).await?;
    crate::perms::sync(db).await?;

    let pw = hash_password(DEMO_PASSWORD).map_err(|e| anyhow::anyhow!("{e}"))?;
    let now_ts = now();
    let today = today_local();
    let mut rng = Rng::new();

    // --- 1. Custom non-system role (must exist before inserting users referencing it) ---
    sqlx::query(
        "INSERT INTO roles (key, name, description, is_system, created_at)
         VALUES ('c_scen_usher', '司事接待组', 'Scenario custom usher role for event check-in & ride lookup', 0, $1)
         ON CONFLICT (key) DO UPDATE SET name = EXCLUDED.name, description = EXCLUDED.description",
    )
    .bind(&now_ts)
    .execute(db)
    .await?;
    for perm in [
        Perm(Page::Events, Act::View).key(),
        Perm(Page::Events, Act::Update).key(),
        Perm(Page::Rides, Act::View).key(),
    ] {
        sqlx::query("INSERT INTO role_permissions (role_key, permission) VALUES ('c_scen_usher', $1) ON CONFLICT DO NOTHING")
            .bind(perm)
            .execute(db)
            .await?;
    }

    // --- 1b. Scenario custom Code Setup items (active + retired) ---
    for (gkey, code, len, lzh, lms, icon, color, order, active) in [
        (
            "event_kind",
            "fellowship",
            "Fellowship Meal",
            "团契聚餐",
            "Jamuan",
            "utensils",
            "info",
            50i32,
            true,
        ),
        (
            "event_kind",
            "legacy_retreat",
            "Legacy Retreat (Retired)",
            "旧退修会（已停用）",
            "Retret Lama",
            "bookOpen",
            "neutral",
            95,
            false,
        ),
        (
            "vehicle_type",
            "mpv",
            "7-Seater MPV",
            "七人休旅车",
            "MPV 7 Tempat Duduk",
            "van",
            "info",
            15,
            true,
        ),
        (
            "ride_assistance",
            "walker",
            "Walking Frame",
            "助行架",
            "Rangka Berjalan",
            "other",
            "warning",
            25,
            true,
        ),
    ] {
        sqlx::query(
            "INSERT INTO code_items (group_key, code, label_en, label_zh, label_ms, icon, color_token, sort_order, is_default, is_active, is_system, metadata, updated_at)
             VALUES ($1,$2,$3,$4,$5,$6,$7,$8,FALSE,$9,FALSE,'{}'::jsonb,$10)
             ON CONFLICT (group_key, code) DO UPDATE SET
                 label_en=EXCLUDED.label_en, label_zh=EXCLUDED.label_zh,
                 is_active=EXCLUDED.is_active, updated_at=EXCLUDED.updated_at",
        )
        .bind(gkey)
        .bind(code)
        .bind(len)
        .bind(lzh)
        .bind(lms)
        .bind(icon)
        .bind(color)
        .bind(order)
        .bind(active)
        .bind(&now_ts)
        .execute(db)
        .await?;
    }

    // --- 2. Scenario users (91001..=91018) ---
    let super_id = SCENARIO_ID_BASE; // 91001
    let admin_id = SCENARIO_ID_BASE + 1; // 91002
    let lead_id = SCENARIO_ID_BASE + 2; // 91003
    let transport_id = SCENARIO_ID_BASE + 3; // 91004
    let fin_creator_id = SCENARIO_ID_BASE + 4; // 91005
    let fin_payer_id = SCENARIO_ID_BASE + 5; // 91006
    let carpool_driver_id = SCENARIO_ID_BASE + 6; // 91007
    let single_driver_id = SCENARIO_ID_BASE + 7; // 91008
    let elder_id = SCENARIO_ID_BASE + 8; // 91009
    let caregiver_id = SCENARIO_ID_BASE + 9; // 91010
    let fam_member_id = SCENARIO_ID_BASE + 10; // 91011
    let fam_applicant_id = SCENARIO_ID_BASE + 11; // 91012
    let usher_id = SCENARIO_ID_BASE + 12; // 91013
    let pending_id = SCENARIO_ID_BASE + 13; // 91014
    let oauth_id = SCENARIO_ID_BASE + 14; // 91015
    let traffic_member_id = SCENARIO_ID_BASE + 15; // 91016
    let cell_leader_id = SCENARIO_ID_BASE + 16; // 91017
    let terms_v3_id = SCENARIO_ID_BASE + 17; // 91018

    let scen_users = [
        (
            super_id,
            "Scenario Superadmin",
            "scen.superadmin@example.org",
            "012-310 9101",
            "superadmin",
            "active",
            "zh",
            1i64,
            4i64,
            true,
            true,
        ),
        (
            admin_id,
            "Scenario Admin",
            "scen.admin@example.org",
            "012-310 9102",
            "admin",
            "active",
            "zh",
            0,
            1,
            true,
            false,
        ),
        (
            lead_id,
            "Scenario Traffic Lead",
            "scen.trafficlead@example.org",
            "012-310 9103",
            "traffic_head,driver",
            "active",
            "zh",
            1,
            3,
            true,
            false,
        ),
        (
            transport_id,
            "Scenario Transport",
            "scen.transport@example.org",
            "012-310 9104",
            "transport,driver",
            "active",
            "zh",
            0,
            2,
            false,
            false,
        ),
        (
            fin_creator_id,
            "Scenario Finance Maker",
            "scen.finance1@example.org",
            "012-310 9105",
            "finance",
            "active",
            "zh",
            0,
            1,
            true,
            false,
        ),
        (
            fin_payer_id,
            "Scenario Finance Checker",
            "scen.finance2@example.org",
            "012-310 9106",
            "finance",
            "active",
            "en",
            0,
            1,
            true,
            false,
        ),
        (
            carpool_driver_id,
            "Scenario Carpool Driver",
            "scen.carpool@example.org",
            "012-310 9107",
            "driver",
            "active",
            "zh",
            1,
            6,
            false,
            false,
        ),
        (
            single_driver_id,
            "Scenario Single Driver",
            "scen.driver@example.org",
            "012-310 9108",
            "driver",
            "active",
            "zh",
            0,
            1,
            false,
            false,
        ),
        (
            elder_id,
            "Scenario Elder",
            "scen.elder@example.org",
            "012-310 9109",
            "",
            "active",
            "zh",
            0,
            1,
            false,
            false,
        ),
        (
            caregiver_id,
            "Scenario Caregiver",
            "scen.caregiver@example.org",
            "012-310 9110",
            "",
            "active",
            "zh",
            0,
            1,
            false,
            false,
        ),
        (
            fam_member_id,
            "Scenario Family Member",
            "scen.familymember@example.org",
            "012-310 9111",
            "",
            "active",
            "zh",
            0,
            1,
            false,
            false,
        ),
        (
            fam_applicant_id,
            "Scenario Family Applicant",
            "scen.familyapplicant@example.org",
            "012-310 9112",
            "",
            "active",
            "zh",
            0,
            1,
            false,
            false,
        ),
        (
            usher_id,
            "Scenario Usher",
            "scen.usher@example.org",
            "012-310 9113",
            "c_scen_usher",
            "active",
            "en",
            0,
            1,
            false,
            false,
        ),
        (
            pending_id,
            "Scenario Pending",
            "scen.pending@example.org",
            "012-310 9114",
            "",
            "pending",
            "zh",
            0,
            1,
            false,
            false,
        ),
        (
            oauth_id,
            "Scenario OAuth EN",
            "scen.oauth@example.org",
            "012-310 9115",
            "",
            "active",
            "en",
            0,
            1,
            false,
            false,
        ),
        (
            traffic_member_id,
            "Scenario Traffic Member",
            "scen.trafficmember@example.org",
            "012-310 9116",
            "traffic_member,driver",
            "active",
            "zh",
            0,
            2,
            true,
            false,
        ),
        (
            cell_leader_id,
            "Scenario Cell Leader",
            "scen.cellleader@example.org",
            "012-310 9117",
            "cell_leader,driver",
            "active",
            "zh",
            0,
            2,
            true,
            false,
        ),
        (
            terms_v3_id,
            "Scenario Terms V3",
            "scen.termsv3@example.org",
            "012-310 9118",
            "",
            "active",
            "en",
            0,
            1,
            false,
            false,
        ),
    ];

    for (uid, name, email, phone, roles, status, lang, carpool, spare, totp, passkey) in scen_users
    {
        insert_member(
            db,
            &mut rng,
            uid,
            name,
            email,
            phone,
            roles,
            status,
            SCENARIO_BATCH,
            &pw,
            totp,
            passkey,
        )
        .await;
        sqlx::query(
            "UPDATE users SET lang=$1, carpool_enabled=$2, spare_seats=$3, avatar_color='green', avatar_icon='car' WHERE id=$4",
        )
        .bind(lang)
        .bind(carpool)
        .bind(spare)
        .bind(uid)
        .execute(db)
        .await?;
    }
    // Showcase every valid avatar mode, security preference, channel opt-in, and terms v3 gate.
    for (uid, av_color, av_icon) in [
        (super_id, "blue:squircle", "grace_car:pebble:blue"),
        (lead_id, "purple:hexagon", "grokbot:hexagon:proud:purple"),
        (
            carpool_driver_id,
            "teal:squircle",
            "grokbot:pebble:excited:turquoise",
        ),
        (elder_id, "coral:cloud", "peace_dove:cloud:coral"),
        (
            caregiver_id,
            "amber:rounded",
            "grokbot:squircle:happy:amber",
        ),
        (usher_id, "teal:circle", "initials"),
        (traffic_member_id, "blue", "star_lantern:circle:blue"),
        (cell_leader_id, "green:pebble", "heart"),
    ] {
        sqlx::query("UPDATE users SET avatar_color=$1, avatar_icon=$2 WHERE id=$3")
            .bind(av_color)
            .bind(av_icon)
            .bind(uid)
            .execute(db)
            .await?;
    }
    // Deterministic dev backup codes for TOTP unlock/recovery (`SCEN-2026`, `GRACE-001`, `GRACE-002`, `GRACE-003`)
    for uid in [super_id, fin_creator_id] {
        let hashes: Vec<String> = ["SCEN2026", "GRACE001", "GRACE002", "GRACE003"]
            .iter()
            .map(|norm| crate::auth::hash_token(&format!("backup:{uid}:{norm}")))
            .collect();
        sqlx::query("UPDATE users SET totp_backup_codes=$1 WHERE id=$2")
            .bind(serde_json::to_string(&hashes)?)
            .bind(uid)
            .execute(db)
            .await?;
    }
    sqlx::query("UPDATE users SET auto_lock_mins=5 WHERE id=$1")
        .bind(admin_id)
        .execute(db)
        .await?;
    sqlx::query(
        "UPDATE users SET readiness_prompt_mins=60, gate_wait_mins=10, caregiver_user_id=$1, onboarding_dismissed_at=$2, calendar_token_hash=$3, whatsapp_opt_in=1 WHERE id=$4",
    )
    .bind(caregiver_id)
    .bind(&now_ts)
    .bind(crate::auth::hash_token("scen-cal-token-91009-0001"))
    .bind(elder_id)
    .execute(db)
    .await?;
    sqlx::query("UPDATE users SET auto_lock_mins=-1 WHERE id=$1")
        .bind(caregiver_id)
        .execute(db)
        .await?;
    sqlx::query("UPDATE users SET telegram_chat_id='910070001', whatsapp_opt_in=1, push_opt_in=1 WHERE id=$1")
        .bind(carpool_driver_id)
        .execute(db)
        .await?;
    sqlx::query("UPDATE users SET push_opt_in=0, badges_opt_out=1 WHERE id=$1")
        .bind(single_driver_id)
        .execute(db)
        .await?;
    sqlx::query("UPDATE users SET password_hash=NULL WHERE id=$1")
        .bind(oauth_id)
        .execute(db)
        .await?;
    sqlx::query("UPDATE users SET terms_version=3 WHERE id=$1")
        .bind(terms_v3_id)
        .execute(db)
        .await?;

    // Biometric credentials (attested & unattested), OAuth links (OAuth-only & password+TOTP dual), passkey resets
    let bio_pubkey: Vec<u8> = vec![0x04; 65];
    for (bid, uid, cid, label, attested) in [
        (
            SCENARIO_ID_BASE,
            super_id,
            "scen-bio-cred-91001-01",
            "Scenario Pixel 9",
            true,
        ),
        (
            SCENARIO_ID_BASE + 1,
            lead_id,
            "scen-bio-cred-91003-02",
            "Scenario Unattested Device",
            false,
        ),
    ] {
        sqlx::query(
            "INSERT INTO biometric_credentials (id, user_id, cred_id, public_key, label, attested, created_at, updated_at)
             VALUES ($1,$2,$3,$4,$5,$6,$7,$7) ON CONFLICT (cred_id) DO NOTHING",
        )
        .bind(bid)
        .bind(uid)
        .bind(cid)
        .bind(&bio_pubkey)
        .bind(label)
        .bind(attested)
        .bind(&now_ts)
        .execute(db)
        .await?;
    }
    for (oid, uid, sub, email) in [
        (
            SCENARIO_ID_BASE,
            oauth_id,
            "scen-google-91015",
            "scen.oauth@example.org",
        ),
        (
            SCENARIO_ID_BASE + 1,
            admin_id,
            "scen-google-91002",
            "scen.admin@example.org",
        ),
    ] {
        sqlx::query(
            "INSERT INTO oauth_accounts (id, user_id, provider, provider_user_id, email, created_at)
             VALUES ($1,$2,'google',$3,$4,$5)
             ON CONFLICT (provider, provider_user_id) DO NOTHING",
        )
        .bind(oid)
        .bind(uid)
        .bind(sub)
        .bind(email)
        .bind(&now_ts)
        .execute(db)
        .await?;
    }
    // Leader-issued passkey resets: 1 awaiting second leader approval, 1 approved active token
    sqlx::query(
        "INSERT INTO passkey_resets (user_id, requested_by, approved_by, token_hash, expires_at)
         VALUES ($1,$2,NULL,NULL,$3)
         ON CONFLICT (user_id) DO UPDATE SET requested_by=EXCLUDED.requested_by, approved_by=NULL, token_hash=NULL, expires_at=EXCLUDED.expires_at",
    )
    .bind(transport_id)
    .bind(super_id)
    .bind(in_days(1))
    .execute(db)
    .await?;
    sqlx::query(
        "INSERT INTO passkey_resets (user_id, requested_by, approved_by, token_hash, expires_at)
         VALUES ($1,$2,$2,$3,$4)
         ON CONFLICT (user_id) DO UPDATE SET requested_by=EXCLUDED.requested_by, approved_by=EXCLUDED.approved_by, token_hash=EXCLUDED.token_hash, expires_at=EXCLUDED.expires_at",
    )
    .bind(usher_id)
    .bind(admin_id)
    .bind(crate::auth::hash_token("scen-passkey-reset-91013"))
    .bind(in_days(1))
    .execute(db)
    .await?;

    // --- 3. Hierarchical sub-groups & group memberships ---
    let (college_gid,): (i64,) = sqlx::query_as(
        "INSERT INTO groups (name, description, is_all, parent_id, is_visitor, demo_batch)
         VALUES ('青年团契 · 大学组', 'Sub-group under 青年团契', 0, 2, 0, $1)
         ON CONFLICT (name) DO UPDATE SET parent_id = EXCLUDED.parent_id, description = EXCLUDED.description
         RETURNING id",
    )
    .bind(SCENARIO_BATCH)
    .fetch_one(db)
    .await?;
    let (freshman_gid,): (i64,) = sqlx::query_as(
        "INSERT INTO groups (name, description, is_all, parent_id, is_visitor, demo_batch)
         VALUES ('大学组 · 新生迎新', 'Grandchild group for hierarchy tests', 0, $1, 0, $2)
         ON CONFLICT (name) DO UPDATE SET parent_id = EXCLUDED.parent_id, description = EXCLUDED.description
         RETURNING id",
    )
    .bind(college_gid)
    .bind(SCENARIO_BATCH)
    .fetch_one(db)
    .await?;

    for (uid, gid) in [
        (super_id, 1i64),
        (admin_id, 1),
        (lead_id, 2),
        (lead_id, 3),
        (transport_id, 2),
        (carpool_driver_id, 2),
        (carpool_driver_id, 3),
        (single_driver_id, college_gid),
        (elder_id, college_gid),
        (caregiver_id, freshman_gid),
        (fam_member_id, freshman_gid),
        (usher_id, 2),
        (oauth_id, 1),
        (traffic_member_id, 2),
        (traffic_member_id, 3),
        (cell_leader_id, 2),
        (cell_leader_id, college_gid),
        (terms_v3_id, 1),
    ] {
        sqlx::query("INSERT INTO group_members (group_id, user_id, demo_batch) VALUES ($1,$2,$3) ON CONFLICT DO NOTHING")
            .bind(gid)
            .bind(uid)
            .bind(SCENARIO_BATCH)
            .execute(db)
            .await?;
    }

    // --- 4. Files & optional PNG materialization ---
    if let Some(dir) = uploads_dir {
        std::fs::create_dir_all(dir)?;
    }
    let scen_files = [
        (
            SCENARIO_ID_BASE,
            super_id,
            "scen_avatar_super.png",
            "super_avatar.png",
        ),
        (
            SCENARIO_ID_BASE + 1,
            admin_id,
            "scen_area_pj.png",
            "pj_area.png",
        ),
        (
            SCENARIO_ID_BASE + 2,
            admin_id,
            "scen_area_ss2.png",
            "ss2_area.png",
        ),
        (
            SCENARIO_ID_BASE + 3,
            lead_id,
            "scen_event_cover.png",
            "event_cover.png",
        ),
        (
            SCENARIO_ID_BASE + 4,
            carpool_driver_id,
            "scen_reimb_grab.png",
            "grab_receipt.png",
        ),
        (
            SCENARIO_ID_BASE + 5,
            single_driver_id,
            "scen_reimb_mileage.png",
            "toll_receipt.png",
        ),
        (
            SCENARIO_ID_BASE + 6,
            lead_id,
            "scen_settle_qr.png",
            "duitnow_qr.png",
        ),
        (
            SCENARIO_ID_BASE + 7,
            lead_id,
            "scen_settle_item.png",
            "court_receipt.png",
        ),
        (
            SCENARIO_ID_BASE + 8,
            elder_id,
            "scen_settle_proof.png",
            "payment_proof.png",
        ),
        (
            SCENARIO_ID_BASE + 9,
            usher_id,
            "scen_help_guide.png",
            "screenshot.png",
        ),
        (
            SCENARIO_ID_BASE + 10,
            traffic_member_id,
            "scen_area_ut_gate2.png",
            "ut_gate2.png",
        ),
        (
            SCENARIO_ID_BASE + 11,
            lead_id,
            "scen_area_um.png",
            "um_landmark.png",
        ),
    ];
    for (fid, owner_id, stored_name, orig_name) in scen_files {
        if let Some(dir) = uploads_dir {
            std::fs::write(dir.join(stored_name), MINIMAL_PNG)?;
        }
        sqlx::query(
            "INSERT INTO files (id, owner_id, stored_name, mime, original_name, size, demo_batch, created_at)
             VALUES ($1,$2,$3,'image/png',$4,$5,$6,$7)
             ON CONFLICT (id) DO UPDATE SET stored_name=EXCLUDED.stored_name, size=EXCLUDED.size, demo_batch=EXCLUDED.demo_batch",
        )
        .bind(fid)
        .bind(owner_id)
        .bind(stored_name)
        .bind(orig_name)
        .bind(MINIMAL_PNG.len() as i64)
        .bind(SCENARIO_BATCH)
        .bind(&now_ts)
        .execute(db)
        .await?;
    }
    sqlx::query("UPDATE users SET photo_file_id = $1 WHERE id IN ($2, $3)")
        .bind(SCENARIO_ID_BASE)
        .bind(super_id)
        .bind(carpool_driver_id)
        .execute(db)
        .await?;

    // --- 5. Vehicles, driver areas, area fares, area photos, geocode cache ---
    sqlx::query("UPDATE vehicles SET is_active = 0 WHERE user_id IN ($1, $2, $3, $4, $5, $6)")
        .bind(lead_id)
        .bind(transport_id)
        .bind(carpool_driver_id)
        .bind(single_driver_id)
        .bind(traffic_member_id)
        .bind(cell_leader_id)
        .execute(db)
        .await?;
    for (uid, model, color, plate, seats, vtype, wc, ls, cs, active) in [
        (
            carpool_driver_id,
            "Toyota Vellfire",
            "白色",
            "SCN 7001",
            7i64,
            "standard",
            1i64,
            1i64,
            1i64,
            1i64,
        ),
        (
            carpool_driver_id,
            "Perodua Bezza",
            "银色",
            "SCN 7002",
            5,
            "standard",
            0,
            0,
            0,
            0,
        ),
        (
            single_driver_id,
            "Hyundai Staria",
            "灰色",
            "SCN 8001",
            8,
            "other",
            1,
            0,
            1,
            1,
        ),
        (
            lead_id,
            "Honda CR-V",
            "蓝色",
            "SCN 3001",
            5,
            "standard",
            0,
            1,
            0,
            1,
        ),
        (
            transport_id,
            "Proton X70",
            "黑色",
            "SCN 4001",
            5,
            "standard",
            0,
            0,
            0,
            1,
        ),
        (
            traffic_member_id,
            "Perodua Alza",
            "银色",
            "SCN 6001",
            7,
            "mpv",
            0,
            1,
            1,
            1,
        ),
        (
            cell_leader_id,
            "Toyota Corolla Cross",
            "白色",
            "SCN 9001",
            5,
            "standard",
            0,
            0,
            0,
            1,
        ),
    ] {
        sqlx::query(
            "INSERT INTO vehicles (user_id, model, color, plate, seats, demo_batch, vehicle_type, wheelchair_ok, low_step, child_seat, is_active, updated_at)
             VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12)
             ON CONFLICT (user_id, plate) DO UPDATE SET
                 model=EXCLUDED.model, color=EXCLUDED.color, seats=EXCLUDED.seats,
                 vehicle_type=EXCLUDED.vehicle_type, wheelchair_ok=EXCLUDED.wheelchair_ok,
                 low_step=EXCLUDED.low_step, child_seat=EXCLUDED.child_seat,
                 is_active=EXCLUDED.is_active, demo_batch=EXCLUDED.demo_batch, updated_at=EXCLUDED.updated_at",
        )
        .bind(uid)
        .bind(model)
        .bind(color)
        .bind(plate)
        .bind(seats)
        .bind(SCENARIO_BATCH)
        .bind(vtype)
        .bind(wc)
        .bind(ls)
        .bind(cs)
        .bind(active)
        .bind(&now_ts)
        .execute(db)
        .await?;
    }
    for (uid, aid) in [
        (lead_id, 1i64),
        (lead_id, 2),
        (transport_id, 1),
        (transport_id, 3),
        (carpool_driver_id, 1),
        (carpool_driver_id, 2),
        (carpool_driver_id, 4),
        (carpool_driver_id, 5),
        (single_driver_id, 1),
        (single_driver_id, 6),
        (traffic_member_id, 1),
        (traffic_member_id, 2),
        (traffic_member_id, 3),
        (cell_leader_id, 1),
        (cell_leader_id, 2),
    ] {
        sqlx::query("INSERT INTO driver_areas (user_id, area_id, demo_batch) VALUES ($1,$2,$3) ON CONFLICT DO NOTHING")
            .bind(uid)
            .bind(aid)
            .bind(SCENARIO_BATCH)
            .execute(db)
            .await?;
    }
    // Multi-period effective-dated fares (`area_fare_history` WITHOUT OVERLAPS) for (1,2) & (1,3)
    {
        let mut tx = db.begin().await?;
        sqlx::query("SELECT set_config('app.actor_id', $1, true)")
            .bind(admin_id.to_string())
            .execute(&mut *tx)
            .await?;
        for (a, b, periods) in [
            (
                1i64,
                2i64,
                [
                    ("2025-01-01", 1000i64),
                    ("2026-01-01", 1200),
                    ("2026-07-01", 1400),
                ],
            ),
            (
                1i64,
                3i64,
                [
                    ("2025-01-01", 1200i64),
                    ("2026-01-01", 1500),
                    ("2026-07-01", 1800),
                ],
            ),
        ] {
            for (eff_date, cents) in periods {
                sqlx::query("SELECT set_config('app.fare_effective_date', $1, true)")
                    .bind(eff_date)
                    .execute(&mut *tx)
                    .await?;
                sqlx::query(
                    "INSERT INTO area_fares (area_a_id, area_b_id, amount_cents, updated_at)
                     VALUES ($1,$2,$3,$4)
                     ON CONFLICT (area_a_id, area_b_id) DO UPDATE SET amount_cents=EXCLUDED.amount_cents, updated_at=EXCLUDED.updated_at",
                )
                .bind(a)
                .bind(b)
                .bind(cents)
                .bind(&now_ts)
                .execute(&mut *tx)
                .await?;
            }
        }
        tx.commit().await?;
    }
    for a in 1i64..=6 {
        for b in a..=6 {
            if a == 1 && (b == 2 || b == 3) {
                continue;
            }
            let cents = if a == b { 500 } else { 800 + (b - a) * 300 };
            sqlx::query(
                "INSERT INTO area_fares (area_a_id, area_b_id, amount_cents, updated_at)
                 VALUES ($1,$2,$3,$4)
                 ON CONFLICT (area_a_id, area_b_id) DO UPDATE SET amount_cents=EXCLUDED.amount_cents, updated_at=EXCLUDED.updated_at",
            )
            .bind(a)
            .bind(b)
            .bind(cents)
            .bind(&now_ts)
            .execute(db)
            .await?;
        }
    }
    for (id, area_id, file_id, caption, sort_order, owner_id) in [
        (
            SCENARIO_ID_BASE,
            1i64,
            SCENARIO_ID_BASE + 1,
            "PJ Church North Entrance",
            0i64,
            admin_id,
        ),
        (
            SCENARIO_ID_BASE + 1,
            2,
            SCENARIO_ID_BASE + 2,
            "SS2 Pickup Landmark",
            0,
            admin_id,
        ),
        (
            SCENARIO_ID_BASE + 2,
            1,
            SCENARIO_ID_BASE + 10,
            "UT Side Gate 2 Landmark",
            1,
            traffic_member_id,
        ),
        (
            SCENARIO_ID_BASE + 3,
            3,
            SCENARIO_ID_BASE + 11,
            "UM Main Bus Stop",
            0,
            lead_id,
        ),
    ] {
        sqlx::query(
            "INSERT INTO area_photos (id, area_id, file_id, caption, sort_order, created_by, demo_batch, created_at, updated_at)
             VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$8)
             ON CONFLICT (file_id) DO UPDATE SET caption=EXCLUDED.caption, sort_order=EXCLUDED.sort_order, created_by=EXCLUDED.created_by",
        )
        .bind(id)
        .bind(area_id)
        .bind(file_id)
        .bind(caption)
        .bind(sort_order)
        .bind(owner_id)
        .bind(SCENARIO_BATCH)
        .bind(&now_ts)
        .execute(db)
        .await?;
    }
    for (q, lat, lng, approx) in [
        ("PJ State CMC 教会", 3.1069f64, 101.6458f64, false),
        ("PJ 室内羽球馆", 3.1125, 101.6305, false),
        ("Sunway Pyramid 保龄球馆", 3.0733, 101.6075, true),
    ] {
        sqlx::query(
            "INSERT INTO geocode_cache (query, lat, lng, approx, updated_at)
             VALUES ($1,$2,$3,$4,$5) ON CONFLICT (query) DO NOTHING",
        )
        .bind(q)
        .bind(lat)
        .bind(lng)
        .bind(approx)
        .bind(&now_ts)
        .execute(db)
        .await?;
    }

    // --- 6. Scenario events (9101..=9112) & signups ---
    let ev_draft = SCENARIO_EVENT_ID_BASE; // 9101
    let ev_pub = SCENARIO_EVENT_ID_BASE + 1; // 9102
    let ev_full = SCENARIO_EVENT_ID_BASE + 2; // 9103
    let ev_finished = SCENARIO_EVENT_ID_BASE + 3; // 9104
    let ev_cancelled = SCENARIO_EVENT_ID_BASE + 4; // 9105
    let ev_series2 = SCENARIO_EVENT_ID_BASE + 5; // 9106
    let ev_today = SCENARIO_EVENT_ID_BASE + 6; // 9107
    let ev_no_attend = SCENARIO_EVENT_ID_BASE + 7; // 9108
    let ev_cell_leader = SCENARIO_EVENT_ID_BASE + 8; // 9109
    let ev_past_month = SCENARIO_EVENT_ID_BASE + 9; // 9110
    let ev_past_quarter = SCENARIO_EVENT_ID_BASE + 10; // 9111
    let ev_past_q2 = SCENARIO_EVENT_ID_BASE + 11; // 9112
    let next_sun = next_weekday(today, Weekday::Sun);
    let past_day = today - Duration::days(12);
    let past_month_day = today - Duration::days(35);
    let past_quarter_day = today - Duration::days(68);
    let past_q2_day = today - Duration::days(98);
    let tomorrow = today + Duration::days(1);
    let local_curr = local_now();
    let today_1h_ago = local_curr - Duration::hours(1);
    let today_start_at = if today_1h_ago.date_naive() == today {
        today_1h_ago.format("%Y-%m-%dT%H:%M").to_string()
    } else {
        kl(today, 0, 5)
    };
    let plus_6h_at = (local_curr + Duration::hours(6))
        .format("%Y-%m-%dT%H:%M")
        .to_string();
    let plus_7h_at = (local_curr + Duration::hours(7))
        .format("%Y-%m-%dT%H:%M")
        .to_string();

    let scen_events = [
        (
            ev_draft,
            "草稿：青年交流营",
            "other",
            "Draft scenario event",
            kl(tomorrow + Duration::days(10), 9, 0),
            "PJ State CMC 教会",
            30i64,
            "draft",
            None::<&str>,
            None::<&str>,
            0i64,
            Some(1i64),
            None::<i64>,
            Some("📝"),
            1i64,
            lead_id,
        ),
        (
            ev_pub,
            "场景主日崇拜与宵夜团契",
            "other",
            "Full transport + mileage + check-in event",
            kl(next_sun, 9, 30),
            "PJ State CMC 教会",
            50,
            "published",
            Some("SCEN26"),
            Some("scen-series-1"),
            1,
            Some(1),
            Some(SCENARIO_ID_BASE + 3),
            Some("church"),
            1,
            lead_id,
        ),
        (
            ev_full,
            "场景满额皮划艇",
            "kayak",
            "Full capacity waitlist event",
            kl(tomorrow + Duration::days(3), 8, 0),
            "Putrajaya 湖畔",
            2,
            "published",
            None,
            None,
            0,
            Some(6),
            None,
            Some("waves"),
            1,
            lead_id,
        ),
        (
            ev_finished,
            "场景已结束羽毛球赛",
            "badminton",
            "Completed event for post-event reports & settlements",
            kl(past_day, 19, 30),
            "PJ 室内羽球馆",
            16,
            "finished",
            Some("SCENFIN"),
            None,
            1,
            Some(2),
            None,
            Some("trophy"),
            1,
            lead_id,
        ),
        (
            ev_cancelled,
            "场景已取消保龄球",
            "bowling",
            "Cancelled scenario event",
            kl(tomorrow + Duration::days(4), 14, 0),
            "Sunway Pyramid 保龄球馆",
            12,
            "cancelled",
            None,
            None,
            0,
            Some(4),
            None,
            Some("🎳"),
            1,
            lead_id,
        ),
        (
            ev_series2,
            "场景主日崇拜与宵夜团契 · 下周",
            "other",
            "Series follow-up event",
            kl(next_sun + Duration::days(7), 9, 30),
            "PJ State CMC 教会",
            50,
            "published",
            Some("SCEN27"),
            Some("scen-series-1"),
            1,
            Some(1),
            None,
            Some("church"),
            1,
            lead_id,
        ),
        (
            ev_today,
            "今日主日崇拜与宵夜团契",
            "other",
            "Active today event for EventTodayBanner, live QR check-in, return whiteboard & dispersal",
            today_start_at.clone(),
            "PJ State CMC 教会",
            60,
            "published",
            Some("TODAY26"),
            Some("scen-series-1"),
            1,
            Some(1),
            Some(SCENARIO_ID_BASE + 3),
            Some("church"),
            1,
            lead_id,
        ),
        (
            ev_no_attend,
            "场景团契聚餐（免签到）",
            "fellowship",
            "Published custom-kind event with attendance disabled",
            kl(tomorrow + Duration::days(5), 18, 30),
            "社区中心礼堂",
            25,
            "published",
            None,
            None,
            0,
            Some(2),
            None,
            Some("utensils"),
            0,
            lead_id,
        ),
        (
            ev_cell_leader,
            "大学组小组查经",
            "fellowship",
            "Cell-leader owned event within 24h for scoped traffic & unmatched alerts",
            plus_7h_at.clone(),
            "PJ State CMC 副堂",
            20,
            "published",
            Some("CELL26"),
            None,
            1,
            Some(1),
            None,
            Some("users"),
            1,
            cell_leader_id,
        ),
        (
            ev_past_month,
            "上月退修会（历史停用类型）",
            "legacy_retreat",
            "Prior-month finished event referencing deactivated code item",
            kl(past_month_day, 9, 0),
            "PJ State CMC 教会",
            40,
            "finished",
            Some("PAST35"),
            None,
            1,
            Some(1),
            None,
            Some("bookOpen"),
            1,
            lead_id,
        ),
        (
            ev_past_quarter,
            "上季公园晨走",
            "walk",
            "Prior-quarter finished walk event for quarterly reports",
            kl(past_quarter_day, 7, 30),
            "Taman Jaya 公园入口",
            30,
            "finished",
            Some("PAST68"),
            None,
            1,
            Some(4),
            None,
            Some("footprints"),
            1,
            lead_id,
        ),
        (
            ev_past_q2,
            "季度羽球交流赛",
            "badminton",
            "Earlier quarter finished event for 4-month badge & trend history",
            kl(past_q2_day, 19, 30),
            "PJ 室内羽球馆",
            16,
            "finished",
            Some("PAST98"),
            None,
            1,
            Some(2),
            None,
            Some("trophy"),
            1,
            lead_id,
        ),
    ];
    for (
        eid,
        title,
        kind,
        desc,
        starts_at,
        loc,
        cap,
        status,
        code,
        series,
        mileage,
        area_id,
        photo_id,
        icon,
        att_en,
        creator,
    ) in scen_events
    {
        sqlx::query(
            "INSERT INTO events (id, title, kind, description, starts_at, location, capacity, cost_note, created_by, signup_deadline, status, demo_batch, attendance_enabled, checkin_code, series_id, mileage_claimable, area_id, photo_file_id, icon)
             VALUES ($1,$2,$3,$4,$5,$6,$7,'RM15 预算',$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,$18)
             ON CONFLICT (id) DO UPDATE SET
                 title=EXCLUDED.title, kind=EXCLUDED.kind, starts_at=EXCLUDED.starts_at, status=EXCLUDED.status,
                 attendance_enabled=EXCLUDED.attendance_enabled, checkin_code=EXCLUDED.checkin_code,
                 photo_file_id=EXCLUDED.photo_file_id, icon=EXCLUDED.icon, created_by=EXCLUDED.created_by,
                 demo_batch=EXCLUDED.demo_batch",
        )
        .bind(eid)
        .bind(title)
        .bind(kind)
        .bind(desc)
        .bind(&starts_at)
        .bind(loc)
        .bind(cap)
        .bind(creator)
        .bind(format!("{}T00:01", &starts_at[..10]))
        .bind(status)
        .bind(SCENARIO_BATCH)
        .bind(att_en)
        .bind(code)
        .bind(series)
        .bind(mileage)
        .bind(area_id)
        .bind(photo_id)
        .bind(icon)
        .execute(db)
        .await?;
    }
    for (eid, gid) in [
        (ev_draft, 2i64),
        (ev_pub, college_gid),
        (ev_pub, 3),
        (ev_full, 1),
        (ev_finished, 2),
        (ev_finished, 3),
        (ev_cancelled, 2),
        (ev_series2, college_gid),
        (ev_today, 1),
        (ev_today, 2),
        (ev_today, 3),
        (ev_no_attend, 2),
        (ev_cell_leader, 2),
        (ev_cell_leader, college_gid),
        (ev_past_month, 1),
        (ev_past_month, 2),
        (ev_past_quarter, 1),
        (ev_past_quarter, 3),
        (ev_past_q2, 2),
        (ev_past_q2, 3),
    ] {
        sqlx::query("INSERT INTO event_groups (event_id, group_id, demo_batch) VALUES ($1,$2,$3) ON CONFLICT DO NOTHING")
            .bind(eid)
            .bind(gid)
            .bind(SCENARIO_BATCH)
            .execute(db)
            .await?;
    }
    for (eid, gid) in [(ev_pub, 2i64), (ev_pub, 3), (ev_today, 2), (ev_today, 3)] {
        sqlx::query("INSERT INTO event_attribution_groups (event_id, group_id) VALUES ($1,$2) ON CONFLICT DO NOTHING")
            .bind(eid)
            .bind(gid)
            .execute(db)
            .await?;
    }
    for (
        eid,
        uid,
        status,
        need_ride,
        offer_drive,
        offer_seats,
        self_tr,
        attended,
        as_grp,
        pass_code,
    ) in [
        (
            ev_pub,
            elder_id,
            "going",
            1i64,
            0i64,
            0i64,
            0i64,
            Some(1i64),
            Some(college_gid),
            Some("PASS9102"),
        ),
        (
            ev_pub,
            caregiver_id,
            "going",
            1,
            0,
            0,
            0,
            Some(1),
            Some(freshman_gid),
            Some("PASS9103"),
        ),
        (
            ev_pub,
            fam_member_id,
            "going",
            0,
            0,
            0,
            1,
            None,
            Some(freshman_gid),
            None,
        ),
        (
            ev_pub,
            carpool_driver_id,
            "going",
            0,
            1,
            4,
            0,
            Some(1),
            Some(2),
            None,
        ),
        (
            ev_pub,
            single_driver_id,
            "going",
            0,
            1,
            1,
            0,
            None,
            Some(college_gid),
            None,
        ),
        (
            ev_pub,
            oauth_id,
            "waitlist",
            0,
            0,
            0,
            0,
            None,
            Some(1),
            None,
        ),
        (
            ev_pub,
            fam_applicant_id,
            "cancelled",
            0,
            0,
            0,
            0,
            None,
            Some(1),
            None,
        ),
        (ev_full, elder_id, "going", 0, 0, 0, 0, None, Some(1), None),
        (
            ev_full,
            caregiver_id,
            "going",
            0,
            0,
            0,
            0,
            None,
            Some(1),
            None,
        ),
        (
            ev_full,
            fam_member_id,
            "waitlist",
            0,
            0,
            0,
            0,
            None,
            Some(1),
            None,
        ),
        (
            ev_finished,
            elder_id,
            "going",
            1,
            0,
            0,
            0,
            Some(1),
            Some(2),
            None,
        ),
        (
            ev_finished,
            caregiver_id,
            "going",
            1,
            0,
            0,
            0,
            Some(1),
            Some(3),
            None,
        ),
        (
            ev_finished,
            carpool_driver_id,
            "going",
            0,
            1,
            3,
            0,
            Some(1),
            Some(2),
            None,
        ),
        (
            ev_finished,
            usher_id,
            "going",
            0,
            0,
            0,
            1,
            Some(0),
            Some(2),
            None,
        ),
        (
            ev_today,
            elder_id,
            "going",
            1,
            0,
            0,
            0,
            Some(1),
            Some(2),
            Some("PASSTODAY1"),
        ),
        (
            ev_today,
            caregiver_id,
            "going",
            1,
            0,
            0,
            0,
            Some(1),
            Some(3),
            Some("PASSTODAY2"),
        ),
        (
            ev_today,
            fam_member_id,
            "going",
            1,
            0,
            0,
            0,
            Some(1),
            Some(2),
            None,
        ),
        (
            ev_today,
            carpool_driver_id,
            "going",
            0,
            1,
            4,
            0,
            Some(1),
            Some(2),
            None,
        ),
        (
            ev_today,
            single_driver_id,
            "going",
            0,
            1,
            2,
            0,
            Some(1),
            Some(3),
            None,
        ),
        (
            ev_today,
            usher_id,
            "going",
            0,
            0,
            0,
            1,
            None,
            Some(2),
            Some("PASSTODAY3"),
        ),
        (
            ev_cell_leader,
            elder_id,
            "going",
            1,
            0,
            0,
            0,
            None,
            Some(2),
            None,
        ),
        (
            ev_cell_leader,
            caregiver_id,
            "going",
            1,
            0,
            0,
            0,
            None,
            Some(college_gid),
            None,
        ),
        (
            ev_cell_leader,
            cell_leader_id,
            "going",
            0,
            1,
            2,
            0,
            None,
            Some(college_gid),
            None,
        ),
        (
            ev_past_month,
            elder_id,
            "going",
            1,
            0,
            0,
            0,
            Some(1),
            Some(2),
            None,
        ),
        (
            ev_past_month,
            fam_member_id,
            "going",
            1,
            0,
            0,
            0,
            Some(1),
            Some(2),
            None,
        ),
        (
            ev_past_month,
            carpool_driver_id,
            "going",
            0,
            1,
            4,
            0,
            Some(1),
            Some(2),
            None,
        ),
        (
            ev_past_quarter,
            elder_id,
            "going",
            1,
            0,
            0,
            0,
            Some(1),
            Some(3),
            None,
        ),
        (
            ev_past_quarter,
            carpool_driver_id,
            "going",
            0,
            1,
            4,
            0,
            Some(1),
            Some(3),
            None,
        ),
        (
            ev_past_quarter,
            single_driver_id,
            "going",
            0,
            1,
            1,
            0,
            Some(1),
            Some(1),
            None,
        ),
        (
            ev_past_q2,
            elder_id,
            "going",
            1,
            0,
            0,
            0,
            Some(1),
            Some(2),
            None,
        ),
        (
            ev_past_q2,
            caregiver_id,
            "going",
            1,
            0,
            0,
            0,
            Some(1),
            Some(3),
            None,
        ),
        (
            ev_past_q2,
            carpool_driver_id,
            "going",
            0,
            1,
            4,
            0,
            Some(1),
            Some(2),
            None,
        ),
    ] {
        sqlx::query(
            "INSERT INTO event_signups (event_id, user_id, status, need_ride, offer_drive, offer_seats, self_transport, attended, as_group_id, pass_code, demo_batch)
             VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11)
             ON CONFLICT (event_id, user_id) DO UPDATE SET
                 status=EXCLUDED.status, need_ride=EXCLUDED.need_ride, offer_drive=EXCLUDED.offer_drive,
                 offer_seats=EXCLUDED.offer_seats, self_transport=EXCLUDED.self_transport,
                 attended=EXCLUDED.attended, pass_code=EXCLUDED.pass_code, demo_batch=EXCLUDED.demo_batch",
        )
        .bind(eid)
        .bind(uid)
        .bind(status)
        .bind(need_ride)
        .bind(offer_drive)
        .bind(offer_seats)
        .bind(self_tr)
        .bind(attended)
        .bind(as_grp)
        .bind(pass_code)
        .bind(SCENARIO_BATCH)
        .execute(db)
        .await?;
    }

    // --- 7. Rides (91001..=91036): all 10 statuses, both legs, paired rides, all assistance codes, today/unmatched/multi-month history, locations, chat ---
    let mut ride_ids = Vec::with_capacity(36);
    for offset in 0..36 {
        ride_ids.push(SCENARIO_ID_BASE + offset);
    }
    let future_pickup = kl(next_sun, 8, 30);
    let return_pickup = kl(next_sun, 12, 15);
    let past_pickup = kl(past_day, 18, 45);
    let past_night_pickup = kl(past_day, 21, 30);
    let past_month_night = kl(past_month_day, 21, 30);
    let past_quarter_pickup = kl(past_quarter_day, 7, 0);
    let past_q2_pickup = kl(past_q2_day, 19, 0);
    let today_ret_pickup = kl(today, 22, 15);
    let soon_pickup = kl(tomorrow, 9, 0);

    #[allow(clippy::type_complexity)]
    let scen_rides: Vec<(
        i64,
        i64,
        Option<i64>,
        Option<i64>,
        &str,
        i64,
        &str,
        &str,
        i64,
        &str,
        &str,
        &str,
        Option<i64>,
        &str,
        Option<&str>,
        i64,
        &str,
        i64,
        &str,
        Option<i64>,
        &str,
        &str,
        i64,
        i64,
        i64,
        Option<i64>,
        &str,
        &str,
        &str,
    )> = vec![
        (
            ride_ids[0],
            elder_id,
            None,
            Some(ev_pub),
            &future_pickup,
            1,
            "No 18, Jalan PJ 1",
            "PJ State CMC 教会",
            1,
            "wheelchair",
            "Needs ramp",
            "pending_driver",
            None,
            "outbound",
            None,
            1,
            "unconfirmed",
            0,
            "direct_home",
            Some(college_gid),
            "",
            "",
            0,
            0,
            1,
            None,
            "",
            "",
            "",
        ),
        (
            ride_ids[1],
            caregiver_id,
            Some(single_driver_id),
            Some(ev_pub),
            &future_pickup,
            2,
            "Jalan SS2/24",
            "PJ State CMC 教会",
            1,
            "",
            "",
            "pending_passenger",
            None,
            "outbound",
            None,
            0,
            "unconfirmed",
            0,
            "unspecified",
            Some(freshman_gid),
            "",
            "",
            0,
            0,
            0,
            None,
            "",
            "",
            "",
        ),
        (
            ride_ids[2],
            fam_member_id,
            Some(single_driver_id),
            Some(ev_pub),
            &soon_pickup,
            2,
            "Jalan SS2/25",
            "PJ State CMC 教会",
            1,
            "",
            "",
            "pending_approval",
            None,
            "outbound",
            None,
            0,
            "ready",
            0,
            "unspecified",
            Some(freshman_gid),
            "",
            "",
            0,
            0,
            0,
            None,
            "",
            "",
            "",
        ),
        (
            ride_ids[3],
            elder_id,
            Some(carpool_driver_id),
            Some(ev_pub),
            &soon_pickup,
            1,
            "No 18, Jalan PJ 1",
            "PJ State CMC 教会",
            1,
            "",
            "",
            "pending_driver_confirm",
            None,
            "outbound",
            None,
            1,
            "ready",
            0,
            "unspecified",
            Some(college_gid),
            "",
            "",
            0,
            0,
            0,
            None,
            "",
            "",
            "",
        ),
        (
            ride_ids[4],
            elder_id,
            Some(carpool_driver_id),
            Some(ev_pub),
            &future_pickup,
            1,
            "No 18, Jalan PJ 1",
            "PJ State CMC 教会",
            1,
            "wheelchair",
            "Paired outbound",
            "confirmed",
            Some(SCENARIO_ID_BASE),
            "outbound",
            Some("ready"),
            0,
            "ready",
            0,
            "unspecified",
            Some(college_gid),
            "approved for Sunday",
            "",
            0,
            0,
            1,
            Some(caregiver_id),
            "Elder Parent",
            "012-310 9199",
            "parent",
        ),
        (
            ride_ids[5],
            elder_id,
            Some(carpool_driver_id),
            Some(ev_pub),
            &return_pickup,
            1,
            "PJ State CMC 教会",
            "宵夜团契 · SS2",
            1,
            "wheelchair",
            "Paired return supper",
            "confirmed",
            Some(SCENARIO_ID_BASE + 5),
            "return",
            Some("delayed_5m"),
            0,
            "delayed_5m",
            5,
            "supper",
            Some(college_gid),
            "return supper leg",
            "",
            0,
            0,
            0,
            Some(caregiver_id),
            "Elder Parent",
            "012-310 9199",
            "parent",
        ),
        (
            ride_ids[6],
            caregiver_id,
            Some(single_driver_id),
            Some(ev_pub),
            &soon_pickup,
            2,
            "Jalan SS2/24",
            "PJ State CMC 教会",
            1,
            "",
            "Live trip now",
            "in_progress",
            Some(SCENARIO_ID_BASE + 1),
            "outbound",
            Some("delayed_10m"),
            0,
            "delayed_10m",
            10,
            "direct_home",
            Some(freshman_gid),
            "on the way",
            "",
            0,
            0,
            0,
            None,
            "",
            "",
            "",
        ),
        (
            ride_ids[7],
            caregiver_id,
            Some(carpool_driver_id),
            Some(ev_pub),
            &return_pickup,
            2,
            "PJ State CMC 教会",
            "Jalan SS2/24",
            1,
            "",
            "Return direct home",
            "completed",
            Some(SCENARIO_ID_BASE + 2),
            "return",
            Some("ready"),
            0,
            "ready",
            0,
            "direct_home",
            Some(freshman_gid),
            "",
            "",
            0,
            1,
            0,
            None,
            "",
            "",
            "",
        ),
        (
            ride_ids[8],
            fam_member_id,
            Some(carpool_driver_id),
            Some(ev_pub),
            &return_pickup,
            4,
            "PJ State CMC 教会",
            "SS15",
            1,
            "",
            "Unspecified return excluded",
            "completed",
            Some(SCENARIO_ID_BASE + 3),
            "return",
            Some("ready"),
            0,
            "ready",
            0,
            "unspecified",
            Some(freshman_gid),
            "",
            "",
            1,
            0,
            0,
            None,
            "",
            "",
            "",
        ),
        (
            ride_ids[9],
            usher_id,
            Some(single_driver_id),
            Some(ev_pub),
            &return_pickup,
            1,
            "PJ State CMC 教会",
            "PJ New Town",
            1,
            "",
            "Cancelled by passenger",
            "cancelled",
            None,
            "return",
            Some("unable_to_join"),
            0,
            "unable_to_join",
            0,
            "supper",
            Some(2),
            "",
            "",
            0,
            0,
            0,
            None,
            "",
            "",
            "",
        ),
        (
            ride_ids[10],
            oauth_id,
            Some(single_driver_id),
            Some(ev_finished),
            &past_pickup,
            2,
            "SS2 Gate",
            "PJ 室内羽球馆",
            1,
            "",
            "",
            "no_show",
            None,
            "outbound",
            None,
            0,
            "unconfirmed",
            0,
            "unspecified",
            Some(1),
            "",
            "",
            0,
            0,
            0,
            None,
            "",
            "",
            "",
        ),
        (
            ride_ids[11],
            caregiver_id,
            Some(single_driver_id),
            Some(ev_finished),
            &past_pickup,
            2,
            "SS2 Gate",
            "PJ 室内羽球馆",
            1,
            "",
            "",
            "alt_transport",
            None,
            "outbound",
            None,
            0,
            "unable_to_join",
            0,
            "unspecified",
            Some(3),
            "",
            "",
            0,
            0,
            0,
            None,
            "",
            "",
            "",
        ),
        (
            ride_ids[12],
            elder_id,
            Some(carpool_driver_id),
            Some(ev_pub),
            &future_pickup,
            1,
            "Visitor Pickup 1",
            "PJ State CMC 教会",
            1,
            "",
            "Visitor open unclaimed",
            "pending_driver",
            None,
            "outbound",
            None,
            0,
            "unconfirmed",
            0,
            "unspecified",
            Some(4),
            "",
            "",
            0,
            0,
            1,
            None,
            "Visitor One",
            "012-319 0001",
            "visitor",
        ),
        (
            ride_ids[13],
            caregiver_id,
            Some(single_driver_id),
            Some(ev_pub),
            &soon_pickup,
            2,
            "Visitor Pickup 2",
            "PJ State CMC 教会",
            1,
            "",
            "Visitor claimed live",
            "in_progress",
            Some(SCENARIO_ID_BASE + 4),
            "outbound",
            Some("ready"),
            0,
            "ready",
            0,
            "unspecified",
            Some(4),
            "",
            "",
            0,
            0,
            1,
            None,
            "Visitor Two",
            "012-319 0002",
            "visitor",
        ),
        (
            ride_ids[14],
            fam_member_id,
            Some(carpool_driver_id),
            Some(ev_finished),
            &past_pickup,
            2,
            "Visitor Pickup 3",
            "PJ 室内羽球馆",
            1,
            "",
            "Visitor completed",
            "completed",
            Some(SCENARIO_ID_BASE + 2),
            "outbound",
            Some("ready"),
            0,
            "ready",
            0,
            "unspecified",
            Some(4),
            "",
            "",
            0,
            0,
            1,
            None,
            "Visitor Three",
            "012-319 0003",
            "visitor",
        ),
        (
            ride_ids[15],
            usher_id,
            None,
            Some(ev_cancelled),
            &soon_pickup,
            1,
            "Visitor Pickup 4",
            "Sunway Pyramid 保龄球馆",
            1,
            "",
            "Cancelled event visitor",
            "cancelled",
            None,
            "outbound",
            None,
            0,
            "unable_to_join",
            0,
            "unspecified",
            Some(4),
            "",
            "",
            0,
            0,
            1,
            None,
            "Visitor Four",
            "012-319 0004",
            "visitor",
        ),
        // 91017: Unmatched < 24h ride on cell_leader-owned event with custom 'walker' assistance
        (
            ride_ids[16],
            elder_id,
            None,
            Some(ev_cell_leader),
            &plus_6h_at,
            1,
            "No 18, Jalan PJ 1",
            "PJ State CMC 副堂",
            1,
            "walker",
            "Unmatched within 24h",
            "pending_driver",
            None,
            "outbound",
            None,
            1,
            "unconfirmed",
            0,
            "unspecified",
            Some(2),
            "unmatched 24h",
            "",
            0,
            0,
            0,
            None,
            "",
            "",
            "",
        ),
        // 91018: 'stroller' assistance sharing outbound carpool trip 91001 with ride 91005
        (
            ride_ids[17],
            fam_member_id,
            Some(carpool_driver_id),
            Some(ev_pub),
            &future_pickup,
            1,
            "No 22, Jalan PJ 3",
            "PJ State CMC 教会",
            1,
            "stroller",
            "Carpool stroller",
            "confirmed",
            Some(SCENARIO_ID_BASE),
            "outbound",
            Some("ready"),
            0,
            "ready",
            0,
            "unspecified",
            Some(freshman_gid),
            "",
            "",
            0,
            0,
            0,
            None,
            "",
            "",
            "",
        ),
        // 91019: 'oxygen' assistance open request
        (
            ride_ids[18],
            caregiver_id,
            None,
            Some(ev_pub),
            &soon_pickup,
            2,
            "Jalan SS2/24",
            "PJ State CMC 教会",
            1,
            "oxygen",
            "Portable oxygen cylinder",
            "pending_driver",
            None,
            "outbound",
            None,
            0,
            "unconfirmed",
            0,
            "unspecified",
            Some(freshman_gid),
            "",
            "",
            0,
            0,
            0,
            None,
            "",
            "",
            "",
        ),
        // 91020: 'other' assistance on cell_leader event
        (
            ride_ids[19],
            caregiver_id,
            Some(cell_leader_id),
            Some(ev_cell_leader),
            &plus_7h_at,
            2,
            "Jalan SS2/24",
            "PJ State CMC 副堂",
            1,
            "other",
            "Needs front seat",
            "confirmed",
            Some(SCENARIO_ID_BASE + 6),
            "outbound",
            Some("ready"),
            0,
            "ready",
            0,
            "unspecified",
            Some(college_gid),
            "",
            "",
            0,
            0,
            0,
            None,
            "",
            "",
            "",
        ),
        // 91021 & 91022: Today event completed outbound carpool trip (91008)
        (
            ride_ids[20],
            elder_id,
            Some(carpool_driver_id),
            Some(ev_today),
            &today_start_at,
            1,
            "No 18, Jalan PJ 1",
            "PJ State CMC 教会",
            1,
            "wheelchair",
            "Today outbound completed",
            "completed",
            Some(SCENARIO_ID_BASE + 7),
            "outbound",
            Some("ready"),
            0,
            "ready",
            0,
            "unspecified",
            Some(2),
            "",
            "",
            0,
            0,
            0,
            None,
            "",
            "",
            "",
        ),
        (
            ride_ids[21],
            caregiver_id,
            Some(carpool_driver_id),
            Some(ev_today),
            &today_start_at,
            2,
            "Jalan SS2/24",
            "PJ State CMC 教会",
            1,
            "",
            "Today outbound carpool 2",
            "completed",
            Some(SCENARIO_ID_BASE + 7),
            "outbound",
            Some("ready"),
            0,
            "ready",
            0,
            "unspecified",
            Some(3),
            "",
            "",
            0,
            0,
            0,
            None,
            "",
            "",
            "",
        ),
        // 91023: Today event live in-progress ride with Caregiver Safe-Arrival pass
        (
            ride_ids[22],
            fam_member_id,
            Some(single_driver_id),
            Some(ev_today),
            &today_start_at,
            2,
            "Jalan SS2/25",
            "PJ State CMC 教会",
            1,
            "",
            "Today live ride",
            "in_progress",
            Some(SCENARIO_ID_BASE + 8),
            "outbound",
            Some("delayed_5m"),
            0,
            "delayed_5m",
            15,
            "unspecified",
            Some(2),
            "",
            "",
            0,
            0,
            0,
            None,
            "",
            "",
            "",
        ),
        // 91024..=91026: Today event Return Whiteboard legs (supper, direct_home, unspecified + blank dest)
        (
            ride_ids[23],
            elder_id,
            Some(carpool_driver_id),
            Some(ev_today),
            &today_ret_pickup,
            1,
            "PJ State CMC 教会",
            "SS2 宵夜团契",
            1,
            "",
            "Today return supper",
            "confirmed",
            Some(SCENARIO_ID_BASE + 9),
            "return",
            Some("ready"),
            0,
            "ready",
            0,
            "supper",
            Some(2),
            "",
            "",
            0,
            0,
            0,
            None,
            "",
            "",
            "",
        ),
        (
            ride_ids[24],
            caregiver_id,
            Some(carpool_driver_id),
            Some(ev_today),
            &today_ret_pickup,
            2,
            "PJ State CMC 教会",
            "Jalan SS2/24",
            1,
            "",
            "Today return direct home",
            "confirmed",
            Some(SCENARIO_ID_BASE + 9),
            "return",
            Some("ready"),
            0,
            "ready",
            0,
            "direct_home",
            Some(3),
            "",
            "",
            0,
            0,
            0,
            None,
            "",
            "",
            "",
        ),
        (
            ride_ids[25],
            fam_member_id,
            Some(carpool_driver_id),
            Some(ev_today),
            &today_ret_pickup,
            2,
            "PJ State CMC 教会",
            "",
            1,
            "",
            "Today return needs drop-off confirm",
            "confirmed",
            Some(SCENARIO_ID_BASE + 9),
            "return",
            Some("unconfirmed"),
            0,
            "unconfirmed",
            0,
            "unspecified",
            Some(2),
            "",
            "",
            0,
            0,
            0,
            None,
            "",
            "",
            "",
        ),
        // 91027: Cancelled first-class trip (trip 91011)
        (
            ride_ids[26],
            usher_id,
            Some(single_driver_id),
            Some(ev_cancelled),
            &soon_pickup,
            1,
            "PJ Gate",
            "Sunway Pyramid 保龄球馆",
            1,
            "",
            "Cancelled trip",
            "cancelled",
            Some(SCENARIO_ID_BASE + 10),
            "outbound",
            Some("unable_to_join"),
            0,
            "unable_to_join",
            0,
            "unspecified",
            Some(2),
            "",
            "",
            0,
            0,
            0,
            None,
            "",
            "",
            "",
        ),
        // 91028..=91033: Historical multi-month completed rides for reports & badge tiers
        (
            ride_ids[27],
            elder_id,
            Some(carpool_driver_id),
            Some(ev_finished),
            &past_night_pickup,
            1,
            "No 18, Jalan PJ 1",
            "PJ 室内羽球馆",
            1,
            "",
            "Night carpool -12d A",
            "completed",
            Some(SCENARIO_ID_BASE + 11),
            "return",
            Some("ready"),
            0,
            "ready",
            0,
            "supper",
            Some(2),
            "",
            "",
            0,
            0,
            0,
            None,
            "",
            "",
            "",
        ),
        (
            ride_ids[28],
            caregiver_id,
            Some(carpool_driver_id),
            Some(ev_finished),
            &past_night_pickup,
            2,
            "Jalan SS2/24",
            "PJ 室内羽球馆",
            1,
            "",
            "Night carpool -12d B",
            "completed",
            Some(SCENARIO_ID_BASE + 11),
            "return",
            Some("ready"),
            0,
            "ready",
            0,
            "supper",
            Some(3),
            "",
            "",
            0,
            0,
            0,
            None,
            "",
            "",
            "",
        ),
        (
            ride_ids[29],
            elder_id,
            Some(carpool_driver_id),
            Some(ev_past_month),
            &past_month_night,
            1,
            "No 18, Jalan PJ 1",
            "PJ State CMC 教会",
            1,
            "",
            "Past month night -35d A",
            "completed",
            Some(SCENARIO_ID_BASE + 12),
            "return",
            Some("ready"),
            0,
            "ready",
            0,
            "supper",
            Some(2),
            "",
            "",
            0,
            0,
            0,
            None,
            "",
            "",
            "",
        ),
        (
            ride_ids[30],
            fam_member_id,
            Some(carpool_driver_id),
            Some(ev_past_month),
            &past_month_night,
            2,
            "Jalan SS2/25",
            "PJ State CMC 教会",
            1,
            "",
            "Past month night -35d B",
            "completed",
            Some(SCENARIO_ID_BASE + 12),
            "return",
            Some("ready"),
            0,
            "ready",
            0,
            "supper",
            Some(2),
            "",
            "",
            0,
            0,
            0,
            None,
            "",
            "",
            "",
        ),
        (
            ride_ids[31],
            elder_id,
            Some(carpool_driver_id),
            Some(ev_past_quarter),
            &past_quarter_pickup,
            4,
            "Subang SS15",
            "Taman Jaya 公园入口",
            1,
            "",
            "Past quarter -68d",
            "completed",
            Some(SCENARIO_ID_BASE + 13),
            "outbound",
            Some("ready"),
            0,
            "ready",
            0,
            "unspecified",
            Some(3),
            "",
            "",
            0,
            0,
            0,
            None,
            "",
            "",
            "",
        ),
        (
            ride_ids[32],
            caregiver_id,
            Some(carpool_driver_id),
            Some(ev_past_q2),
            &past_q2_pickup,
            2,
            "Jalan SS2/24",
            "PJ 室内羽球馆",
            1,
            "",
            "Earlier quarter -98d",
            "completed",
            Some(SCENARIO_ID_BASE + 14),
            "outbound",
            Some("ready"),
            0,
            "ready",
            0,
            "unspecified",
            Some(2),
            "",
            "",
            0,
            0,
            0,
            None,
            "",
            "",
            "",
        ),
        (
            ride_ids[33],
            elder_id,
            Some(single_driver_id),
            Some(ev_past_q2),
            &past_q2_pickup,
            1,
            "No 18, Jalan PJ 1",
            "PJ 室内羽球馆",
            1,
            "",
            "Earlier quarter single driver -98d",
            "completed",
            Some(SCENARIO_ID_BASE + 15),
            "outbound",
            Some("ready"),
            0,
            "ready",
            0,
            "unspecified",
            Some(2),
            "",
            "",
            0,
            0,
            0,
            None,
            "",
            "",
            "",
        ),
        (
            ride_ids[34],
            fam_member_id,
            Some(single_driver_id),
            Some(ev_past_quarter),
            &past_quarter_pickup,
            2,
            "Jalan SS2/25",
            "Taman Jaya 公园入口",
            1,
            "",
            "Past quarter single driver -68d",
            "completed",
            Some(SCENARIO_ID_BASE + 16),
            "outbound",
            Some("ready"),
            0,
            "ready",
            0,
            "unspecified",
            Some(3),
            "",
            "",
            0,
            0,
            0,
            None,
            "",
            "",
            "",
        ),
        (
            ride_ids[35],
            caregiver_id,
            Some(traffic_member_id),
            Some(ev_pub),
            &future_pickup,
            3,
            "UM Gate",
            "PJ State CMC 教会",
            1,
            "",
            "Traffic member MPV ride",
            "confirmed",
            Some(SCENARIO_ID_BASE + 17),
            "outbound",
            Some("ready"),
            0,
            "ready",
            0,
            "unspecified",
            Some(2),
            "",
            "",
            0,
            0,
            0,
            None,
            "",
            "",
            "",
        ),
    ];

    for (
        rid,
        pid,
        did,
        eid,
        p_at,
        area_id,
        p_addr,
        dest,
        seats,
        assist,
        notes,
        status,
        trip_id,
        leg,
        _readiness_hint,
        needs_att,
        readiness_st,
        delay_mins,
        supper,
        as_gid,
        attn_reason,
        _unused,
        reimb_excl,
        mileage_rec,
        is_proxy,
        _cg,
        r_name,
        r_phone,
        r_rel,
    ) in scen_rides
    {
        let started_at = matches!(status, "in_progress" | "completed").then_some(p_at.to_string());
        let picked_at = (status == "completed").then_some(p_at.to_string());
        let completed_at = (status == "completed").then_some(p_at.to_string());
        let arrived_at = (status == "in_progress").then_some(now_ts.clone());
        let approved_by = trip_id.map(|_| lead_id);
        sqlx::query(
            "INSERT INTO rides (id, passenger_id, driver_id, event_id, pickup_at, pickup_area_id,
                 pickup_address, destination, seats, assistance, notes, status, needs_attention,
                 attention_reason, approved_by, trip_id, started_at, picked_up_at, completed_at,
                 arrived_at_gate_at, readiness_status, readiness_updated_at, delay_minutes,
                 supper_choice, leg, as_group_id, reimbursement_excluded, mileage_receipt_needed,
                 is_proxy, rider_name, rider_phone, rider_relationship, distance_km, reimbursement_amount_cents,
                 demo_batch, created_at, updated_at)
             VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,$18,$19,$20,$21,$22,$23,$24,$25,$26,$27,$28,$29,$30,$31,$32,12,1800,$33,$34,$34)
             ON CONFLICT (id) DO UPDATE SET
                 driver_id=EXCLUDED.driver_id, status=EXCLUDED.status, trip_id=EXCLUDED.trip_id,
                 supper_choice=EXCLUDED.supper_choice, readiness_status=EXCLUDED.readiness_status,
                 demo_batch=EXCLUDED.demo_batch, updated_at=EXCLUDED.updated_at",
        )
        .bind(rid)
        .bind(pid)
        .bind(did)
        .bind(eid)
        .bind(p_at)
        .bind(area_id)
        .bind(p_addr)
        .bind(dest)
        .bind(seats)
        .bind(assist)
        .bind(notes)
        .bind(status)
        .bind(needs_att)
        .bind(attn_reason)
        .bind(approved_by)
        .bind(trip_id)
        .bind(started_at)
        .bind(picked_at)
        .bind(completed_at)
        .bind(arrived_at)
        .bind(readiness_st)
        .bind(&now_ts)
        .bind(delay_mins)
        .bind(supper)
        .bind(leg)
        .bind(as_gid)
        .bind(reimb_excl)
        .bind(mileage_rec)
        .bind(is_proxy)
        .bind(r_name)
        .bind(r_phone)
        .bind(r_rel)
        .bind(SCENARIO_BATCH)
        .bind(&now_ts)
        .execute(db)
        .await?;
    }
    sqlx::query("UPDATE rides SET paired_ride_id = $1 WHERE id = $2")
        .bind(ride_ids[5])
        .bind(ride_ids[4])
        .execute(db)
        .await?;
    sqlx::query("UPDATE rides SET paired_ride_id = $1 WHERE id = $2")
        .bind(ride_ids[4])
        .bind(ride_ids[5])
        .execute(db)
        .await?;
    sqlx::query("UPDATE rides SET paired_ride_id = $1 WHERE id = $2")
        .bind(ride_ids[23])
        .bind(ride_ids[20])
        .execute(db)
        .await?;
    sqlx::query("UPDATE rides SET paired_ride_id = $1 WHERE id = $2")
        .bind(ride_ids[20])
        .bind(ride_ids[23])
        .execute(db)
        .await?;
    for (tid_off, km) in [
        (0i64, 11.4f64),
        (1, 8.6),
        (2, 14.8),
        (5, 9.2),
        (7, 13.5),
        (8, 7.9),
        (9, 16.2),
    ] {
        sqlx::query("UPDATE trips SET estimated_km = $1 WHERE id = $2")
            .bind(km)
            .bind(SCENARIO_ID_BASE + tid_off)
            .execute(db)
            .await?;
    }

    // Live locations & chat
    for (did, lat, lng) in [
        (carpool_driver_id, 3.1180f64, 101.6220f64),
        (single_driver_id, 3.1245, 101.6310),
    ] {
        sqlx::query(
            "INSERT INTO driver_locations (driver_id, lat, lng, heading, demo_batch, updated_at)
             VALUES ($1,$2,$3,90.0,$4,$5)
             ON CONFLICT (driver_id) DO UPDATE SET lat=EXCLUDED.lat, lng=EXCLUDED.lng, updated_at=EXCLUDED.updated_at",
        )
        .bind(did)
        .bind(lat)
        .bind(lng)
        .bind(SCENARIO_BATCH)
        .bind(&now_ts)
        .execute(db)
        .await?;
    }
    sqlx::query(
        "INSERT INTO passenger_locations (ride_id, lat, lng, updated_at)
         VALUES ($1, 3.1210, 101.6260, $2) ON CONFLICT (ride_id) DO UPDATE SET lat=EXCLUDED.lat, lng=EXCLUDED.lng, updated_at=EXCLUDED.updated_at",
    )
    .bind(ride_ids[6])
    .bind(&now_ts)
    .execute(db)
    .await?;
    for (mid, tid, uid, body) in [
        (
            SCENARIO_ID_BASE,
            SCENARIO_ID_BASE,
            None::<i64>,
            "Scenario trip chat opened.",
        ),
        (
            SCENARIO_ID_BASE + 1,
            SCENARIO_ID_BASE,
            Some(carpool_driver_id),
            "Will pick up at north gate on time.",
        ),
        (
            SCENARIO_ID_BASE + 2,
            SCENARIO_ID_BASE,
            Some(elder_id),
            "Got it, thank you!",
        ),
        (
            SCENARIO_ID_BASE + 3,
            SCENARIO_ID_BASE + 1,
            Some(single_driver_id),
            "Approaching SS2 now.",
        ),
        (
            SCENARIO_ID_BASE + 4,
            SCENARIO_ID_BASE,
            Some(fam_member_id),
            "Bringing foldable stroller, thanks!",
        ),
        (
            SCENARIO_ID_BASE + 5,
            SCENARIO_ID_BASE + 8,
            Some(single_driver_id),
            "Arrived at SS2 guardhouse!",
        ),
    ] {
        sqlx::query(
            "INSERT INTO ride_messages (id, trip_id, user_id, body, demo_batch, created_at)
             VALUES ($1,$2,$3,$4,$5,$6) ON CONFLICT (id) DO NOTHING",
        )
        .bind(mid)
        .bind(tid)
        .bind(uid)
        .bind(body)
        .bind(SCENARIO_BATCH)
        .bind(&now_ts)
        .execute(db)
        .await?;
    }
    for (mid, uid, emoji) in [
        (SCENARIO_ID_BASE + 1, elder_id, "👍"),
        (SCENARIO_ID_BASE + 1, fam_member_id, "🙏"),
        (SCENARIO_ID_BASE + 4, carpool_driver_id, "❤️"),
    ] {
        sqlx::query(
            "INSERT INTO ride_message_reactions (message_id, user_id, emoji, created_at, updated_at)
             VALUES ($1,$2,$3,$4,$4) ON CONFLICT (message_id, user_id) DO NOTHING",
        )
        .bind(mid)
        .bind(uid)
        .bind(emoji)
        .bind(&now_ts)
        .execute(db)
        .await?;
    }
    for (tid, uid, deliv, read) in [
        (
            SCENARIO_ID_BASE,
            elder_id,
            SCENARIO_ID_BASE + 4,
            SCENARIO_ID_BASE + 1,
        ),
        (
            SCENARIO_ID_BASE,
            carpool_driver_id,
            SCENARIO_ID_BASE + 4,
            SCENARIO_ID_BASE + 4,
        ),
        (
            SCENARIO_ID_BASE,
            fam_member_id,
            SCENARIO_ID_BASE + 2,
            SCENARIO_ID_BASE,
        ),
    ] {
        sqlx::query(
            "INSERT INTO ride_chat_reads (trip_id, user_id, last_delivered_id, last_read_id, created_at, updated_at)
             VALUES ($1,$2,$3,$4,$5,$5) ON CONFLICT (trip_id, user_id) DO UPDATE SET last_delivered_id=EXCLUDED.last_delivered_id, last_read_id=EXCLUDED.last_read_id",
        )
        .bind(tid)
        .bind(uid)
        .bind(deliv)
        .bind(read)
        .bind(&now_ts)
        .execute(db)
        .await?;
    }

    // --- 8. Proxy riders, plan visitors, plan/ride drafts, visitor & caregiver passes ---
    for (prid, owner, name, phone, rel, notes, area_id, addr, gate, cg) in [
        (
            SCENARIO_ID_BASE,
            caregiver_id,
            "Elder Parent",
            "012-310 9199",
            "parent",
            "Wheelchair ramp needed",
            1i64,
            "No 18, Jalan PJ 1",
            "North guardhouse ramp",
            Some(caregiver_id),
        ),
        (
            SCENARIO_ID_BASE + 1,
            elder_id,
            "Grandma Lim",
            "012-310 9198",
            "grandparent",
            "Low-step seat preferred",
            2,
            "Jalan SS2/24",
            "Wait at front porch",
            Some(caregiver_id),
        ),
        (
            SCENARIO_ID_BASE + 2,
            fam_member_id,
            "Spouse Tan",
            "012-310 9197",
            "spouse",
            "Saturday fellowship",
            4,
            "SS15 Subang Jaya",
            "",
            None,
        ),
    ] {
        sqlx::query(
            "INSERT INTO proxy_riders (id, user_id, name, phone, relationship, notes, area_id, pickup_address, gate_notes, caregiver_user_id, created_at, updated_at)
             VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$11)
             ON CONFLICT (id) DO UPDATE SET
                 area_id=EXCLUDED.area_id, pickup_address=EXCLUDED.pickup_address,
                 gate_notes=EXCLUDED.gate_notes, caregiver_user_id=EXCLUDED.caregiver_user_id,
                 updated_at=EXCLUDED.updated_at",
        )
        .bind(prid)
        .bind(owner)
        .bind(name)
        .bind(phone)
        .bind(rel)
        .bind(notes)
        .bind(area_id)
        .bind(addr)
        .bind(gate)
        .bind(cg)
        .bind(&now_ts)
        .execute(db)
        .await?;
    }
    for (pvid, name, leg, did) in [
        (
            SCENARIO_ID_BASE,
            "Plan Visitor Alpha",
            "outbound",
            Some(carpool_driver_id),
        ),
        (
            SCENARIO_ID_BASE + 1,
            "Plan Visitor Beta",
            "return",
            Some(single_driver_id),
        ),
        (
            SCENARIO_ID_BASE + 2,
            "Plan Visitor Unassigned",
            "outbound",
            None,
        ),
        (
            SCENARIO_ID_BASE + 3,
            "Plan Visitor Detour",
            "return",
            Some(traffic_member_id),
        ),
    ] {
        sqlx::query(
            "INSERT INTO plan_visitors (id, event_id, name, phone, notes, area_id, pickup_address, seats, leg, driver_id, created_by, created_at, updated_at, demo_batch)
             VALUES ($1,$2,$3,'012-318 0001','Scenario plan visitor',1,'PJ Gate',1,$4,$5,$6,$7,$7,$8)
             ON CONFLICT (id) DO NOTHING",
        )
        .bind(pvid)
        .bind(ev_pub)
        .bind(name)
        .bind(leg)
        .bind(did)
        .bind(lead_id)
        .bind(&now_ts)
        .bind(SCENARIO_BATCH)
        .execute(db)
        .await?;
    }
    let draft_assignments = json!([
        { "ride_id": ride_ids[0], "driver_id": carpool_driver_id },
        { "ride_id": ride_ids[3], "driver_id": carpool_driver_id }
    ])
    .to_string();
    let draft_visitors = json!([{
        "name": "Draft Plan Visitor",
        "phone": "012-318 9999",
        "notes": "Wheelchair access",
        "area_id": 1,
        "pickup_address": "PJ Gate",
        "seats": 1,
        "leg": "outbound",
        "driver_id": carpool_driver_id
    }])
    .to_string();
    for (did, ver, label, status, locked_by, sub_by, rev_by, rev_note) in [
        (
            SCENARIO_ID_BASE,
            1i64,
            "v1 Superseded",
            "superseded",
            None::<i64>,
            Some(transport_id),
            Some(lead_id),
            "Superseded by v3 approved plan",
        ),
        (
            SCENARIO_ID_BASE + 1,
            2,
            "v2 Returned",
            "returned",
            None,
            Some(transport_id),
            Some(lead_id),
            "Please add return-leg pairing for elder",
        ),
        (
            SCENARIO_ID_BASE + 2,
            3,
            "v3 Approved",
            "approved",
            None,
            Some(transport_id),
            Some(lead_id),
            "Approved for Sunday broadcast",
        ),
        (
            SCENARIO_ID_BASE + 3,
            4,
            "v4 Pending Approval",
            "pending_approval",
            None,
            Some(transport_id),
            None,
            "",
        ),
        (
            SCENARIO_ID_BASE + 4,
            5,
            "v5 Active Locked Draft",
            "draft",
            Some(lead_id),
            None,
            None,
            "",
        ),
    ] {
        let lock_exp = locked_by.map(|_| in_days(1));
        sqlx::query(
            "INSERT INTO event_plan_drafts (id, event_id, version, label, status, assignments, visitors, created_by, updated_by, locked_by, locked_at, lock_expires_at, submitted_by, submitted_at, reviewed_by, reviewed_at, review_notes, created_at, updated_at)
             VALUES ($1,$2,$3,$4,$5,$6::jsonb,$7::jsonb,$8,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,$17)
             ON CONFLICT (id) DO UPDATE SET
                 assignments=EXCLUDED.assignments, visitors=EXCLUDED.visitors,
                 submitted_by=EXCLUDED.submitted_by, submitted_at=EXCLUDED.submitted_at,
                 reviewed_by=EXCLUDED.reviewed_by, reviewed_at=EXCLUDED.reviewed_at,
                 review_notes=EXCLUDED.review_notes, updated_at=EXCLUDED.updated_at",
        )
        .bind(did)
        .bind(ev_pub)
        .bind(ver)
        .bind(label)
        .bind(status)
        .bind(&draft_assignments)
        .bind(&draft_visitors)
        .bind(lead_id)
        .bind(locked_by)
        .bind(locked_by.map(|_| now_ts.clone()))
        .bind(lock_exp)
        .bind(sub_by)
        .bind(sub_by.map(|_| now_ts.clone()))
        .bind(rev_by)
        .bind(rev_by.map(|_| now_ts.clone()))
        .bind(rev_note)
        .bind(&now_ts)
        .execute(db)
        .await?;
    }
    for (
        rcd_id,
        ride_id,
        ver,
        action,
        driver_opt,
        reimb_excl,
        status,
        locked_by,
        sub_by,
        rev_by,
        rev_note,
    ) in [
        (
            SCENARIO_ID_BASE,
            ride_ids[0],
            1i64,
            "reassign",
            Some(carpool_driver_id),
            None::<i64>,
            "draft",
            Some(transport_id),
            None::<i64>,
            None::<i64>,
            "",
        ),
        (
            SCENARIO_ID_BASE + 1,
            ride_ids[1],
            1,
            "approve",
            None,
            None,
            "pending_approval",
            None,
            Some(transport_id),
            None,
            "",
        ),
        (
            SCENARIO_ID_BASE + 2,
            ride_ids[2],
            1,
            "return",
            None,
            None,
            "returned",
            None,
            Some(transport_id),
            Some(lead_id),
            "Confirm passenger readiness first",
        ),
        (
            SCENARIO_ID_BASE + 3,
            ride_ids[3],
            1,
            "alt_transport",
            None,
            None,
            "approved",
            None,
            Some(transport_id),
            Some(lead_id),
            "Approved alt transport switch",
        ),
        (
            SCENARIO_ID_BASE + 4,
            ride_ids[8],
            1,
            "reimbursement_excluded",
            None,
            Some(1i64),
            "superseded",
            None,
            Some(transport_id),
            Some(lead_id),
            "Superseded by manual exclusion",
        ),
    ] {
        sqlx::query(
            "INSERT INTO ride_change_drafts (id, ride_id, version, action, driver_id, reason, reimbursement_excluded, status, created_by, updated_by, locked_by, locked_at, lock_expires_at, submitted_by, submitted_at, reviewed_by, reviewed_at, review_notes, created_at, updated_at)
             VALUES ($1,$2,$3,$4,$5,'Scenario draft change',$6,$7,$8,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,$17)
             ON CONFLICT (id) DO UPDATE SET
                 locked_by=EXCLUDED.locked_by, locked_at=EXCLUDED.locked_at, lock_expires_at=EXCLUDED.lock_expires_at,
                 submitted_by=EXCLUDED.submitted_by, submitted_at=EXCLUDED.submitted_at,
                 reviewed_by=EXCLUDED.reviewed_by, reviewed_at=EXCLUDED.reviewed_at,
                 review_notes=EXCLUDED.review_notes, updated_at=EXCLUDED.updated_at",
        )
        .bind(rcd_id)
        .bind(ride_id)
        .bind(ver)
        .bind(action)
        .bind(driver_opt)
        .bind(reimb_excl)
        .bind(status)
        .bind(transport_id)
        .bind(locked_by)
        .bind(locked_by.map(|_| now_ts.clone()))
        .bind(locked_by.map(|_| in_days(1)))
        .bind(sub_by)
        .bind(sub_by.map(|_| now_ts.clone()))
        .bind(rev_by)
        .bind(rev_by.map(|_| now_ts.clone()))
        .bind(rev_note)
        .bind(&now_ts)
        .execute(db)
        .await?;
    }

    // Visitor passes (all 5 closed_reason values) + claimed visitor session + caregiver passes
    let pass_open_tok = crate::auth::hash_token("scen-visit-pass-open-91001-000000000000000000000");
    let pass_claimed_tok =
        crate::auth::hash_token("scen-visit-pass-used-91002-000000000000000000000");
    let pass_sess_tok = crate::auth::hash_token("scen-visit-sess-91002-token-00000000000000000000");
    for (vpid, tok, ev, r_opt, name, claimed, closed, reason) in [
        (
            SCENARIO_ID_BASE,
            pass_open_tok,
            ev_pub,
            Some(ride_ids[12]),
            "Visitor One",
            None::<String>,
            None::<String>,
            None::<&str>,
        ),
        (
            SCENARIO_ID_BASE + 1,
            pass_claimed_tok,
            ev_pub,
            Some(ride_ids[13]),
            "Visitor Two",
            Some(now_ts.clone()),
            None,
            None,
        ),
        (
            SCENARIO_ID_BASE + 2,
            crate::auth::hash_token("scen-visit-pass-done-91003-000000000000000000000"),
            ev_finished,
            Some(ride_ids[14]),
            "Visitor Three",
            Some(now_ts.clone()),
            Some(now_ts.clone()),
            Some("completed"),
        ),
        (
            SCENARIO_ID_BASE + 3,
            crate::auth::hash_token("scen-visit-pass-revk-91004-000000000000000000000"),
            ev_pub,
            Some(ride_ids[9]),
            "Visitor Revoked",
            None,
            Some(now_ts.clone()),
            Some("revoked"),
        ),
        (
            SCENARIO_ID_BASE + 4,
            crate::auth::hash_token("scen-visit-pass-expd-91005-000000000000000000000"),
            ev_cancelled,
            Some(ride_ids[15]),
            "Visitor Cancelled",
            None,
            Some(now_ts.clone()),
            Some("cancelled"),
        ),
        (
            SCENARIO_ID_BASE + 5,
            crate::auth::hash_token("scen-visit-pass-time-91006-000000000000000000000"),
            ev_finished,
            Some(ride_ids[14]),
            "Visitor Expired",
            None,
            Some(now_ts.clone()),
            Some("expired"),
        ),
        (
            SCENARIO_ID_BASE + 6,
            crate::auth::hash_token("scen-visit-pass-reis-91007-000000000000000000000"),
            ev_pub,
            Some(ride_ids[12]),
            "Visitor Reissued",
            None,
            Some(now_ts.clone()),
            Some("reissued"),
        ),
    ] {
        sqlx::query(
            "INSERT INTO visitor_passes (id, token_hash, event_id, host_id, host_group_id, ride_id, name, phone, valid_from, valid_until, claimed_at, closed_at, closed_reason, created_at)
             VALUES ($1,$2,$3,$4,$5,$6,$7,'012-319 0000',$8,$9,$10,$11,$12,$8)
             ON CONFLICT (id) DO NOTHING",
        )
        .bind(vpid)
        .bind(tok)
        .bind(ev)
        .bind(caregiver_id)
        .bind(freshman_gid)
        .bind(r_opt)
        .bind(name)
        .bind(&now_ts)
        .bind(in_days(14))
        .bind(claimed)
        .bind(closed)
        .bind(reason)
        .execute(db)
        .await?;
    }
    sqlx::query(
        "INSERT INTO visitor_sessions (token_hash, pass_id, expires_at)
         VALUES ($1,$2,$3) ON CONFLICT (token_hash) DO NOTHING",
    )
    .bind(pass_sess_tok)
    .bind(SCENARIO_ID_BASE + 1)
    .bind(in_days(7))
    .execute(db)
    .await?;
    for (cpid, tok, rid, valid_until, closed) in [
        (
            SCENARIO_ID_BASE,
            crate::auth::hash_token("scen-caregiver-open-91001"),
            ride_ids[4],
            in_days(7),
            None::<String>,
        ),
        (
            SCENARIO_ID_BASE + 1,
            crate::auth::hash_token("scen-caregiver-closed-91002"),
            ride_ids[4],
            in_days(7),
            Some(now_ts.clone()),
        ),
        (
            SCENARIO_ID_BASE + 2,
            crate::auth::hash_token("scen-caregiver-today-91003"),
            ride_ids[22],
            in_days(1),
            None,
        ),
        (
            SCENARIO_ID_BASE + 3,
            crate::auth::hash_token("scen-caregiver-expired-91004"),
            ride_ids[4],
            kl(today - Duration::days(1), 23, 59),
            None,
        ),
    ] {
        sqlx::query(
            "INSERT INTO caregiver_passes (id, token_hash, ride_id, created_by, label, valid_until, closed_at, created_at)
             VALUES ($1,$2,$3,$4,'Caregiver Link',$5,$6,$7) ON CONFLICT (id) DO NOTHING",
        )
        .bind(cpid)
        .bind(tok)
        .bind(rid)
        .bind(caregiver_id)
        .bind(valid_until)
        .bind(closed)
        .bind(&now_ts)
        .execute(db)
        .await?;
    }

    // --- 9. Families, invites, recovery requests ---
    sqlx::query(
        "INSERT INTO families (id, name, owner_id, created_at) VALUES ($1,'ScenarioTan Family',$2,$3) ON CONFLICT (id) DO NOTHING",
    )
    .bind(SCENARIO_ID_BASE)
    .bind(caregiver_id)
    .bind(&now_ts)
    .execute(db)
    .await?;
    for uid in [caregiver_id, fam_member_id, elder_id] {
        sqlx::query(
            "INSERT INTO family_members (family_id, user_id, created_at) VALUES ($1,$2,$3) ON CONFLICT (family_id, user_id) DO NOTHING",
        )
        .bind(SCENARIO_ID_BASE)
        .bind(uid)
        .bind(&now_ts)
        .execute(db)
        .await?;
    }
    sqlx::query(
        "INSERT INTO family_requests (id, family_id, user_id, created_at) VALUES ($1,$2,$3,$4) ON CONFLICT (id) DO NOTHING",
    )
    .bind(SCENARIO_ID_BASE)
    .bind(SCENARIO_ID_BASE)
    .bind(fam_applicant_id)
    .bind(&now_ts)
    .execute(db)
    .await?;
    for (iid, kind, email, phone, fam_opt, user_opt, used_at, expires_at) in [
        (
            SCENARIO_ID_BASE,
            "invite",
            "scen.invite1@example.org",
            "",
            None::<i64>,
            None::<i64>,
            None::<String>,
            in_days(5),
        ),
        (
            SCENARIO_ID_BASE + 1,
            "family",
            "scen.familymember@example.org",
            "012-310 9111",
            Some(SCENARIO_ID_BASE),
            Some(fam_member_id),
            Some(now_ts.clone()),
            in_days(5),
        ),
        (
            SCENARIO_ID_BASE + 2,
            "recovery",
            "scen.elder@example.org",
            "",
            None,
            Some(elder_id),
            None,
            kl(today - Duration::days(2), 12, 0),
        ),
    ] {
        sqlx::query(
            "INSERT INTO invites (id, token, kind, email, phone, name, roles, group_ids, user_id, created_by, expires_at, used_at, family_id, demo_batch, created_at)
             VALUES ($1,$2,$3,$4,$5,'Invited Member','member','[1]'::jsonb,$6,$7,$8,$9,$10,$11,$12)
             ON CONFLICT (id) DO NOTHING",
        )
        .bind(iid)
        .bind(crate::auth::hash_token(&format!("scen-invite-tok-{iid}")))
        .bind(kind)
        .bind(email)
        .bind(phone)
        .bind(user_opt)
        .bind(admin_id)
        .bind(expires_at)
        .bind(used_at)
        .bind(fam_opt)
        .bind(SCENARIO_BATCH)
        .bind(&now_ts)
        .execute(db)
        .await?;
    }
    for (rqid, email, status, resolved_by) in [
        (
            SCENARIO_ID_BASE,
            "scen.elder@example.org",
            "pending",
            None::<i64>,
        ),
        (
            SCENARIO_ID_BASE + 1,
            "scen.usher@example.org",
            "approved",
            Some(admin_id),
        ),
        (
            SCENARIO_ID_BASE + 2,
            "scen.pending@example.org",
            "rejected",
            Some(admin_id),
        ),
        (
            SCENARIO_ID_BASE + 3,
            "scen.transport@example.org",
            "awaiting_second",
            Some(admin_id),
        ),
        (
            SCENARIO_ID_BASE + 4,
            "scen.usher@example.org",
            "superseded",
            Some(admin_id),
        ),
    ] {
        sqlx::query(
            "INSERT INTO recovery_requests (id, email, reason, status, resolved_by, created_at)
             VALUES ($1,$2,'Lost passkey on phone',$3,$4,$5) ON CONFLICT (id) DO NOTHING",
        )
        .bind(rqid)
        .bind(email)
        .bind(status)
        .bind(resolved_by)
        .bind(&now_ts)
        .execute(db)
        .await?;
    }

    // --- 10. Financial SoD flows: payout_batches, reimbursements, settlements ---
    let paid_month = format!("{:04}-{:02}", today.year(), today.month());
    sqlx::query(
        "INSERT INTO payout_batches (id, month, title, total_cents, claim_count, status, paid_ref, created_by, paid_by, paid_at, created_at)
         VALUES ($1,$2,'Scenario Open Batch',2500,1,'open','',$3,NULL,NULL,$4)
         ON CONFLICT (id) DO NOTHING",
    )
    .bind(SCENARIO_ID_BASE)
    .bind(&paid_month)
    .bind(fin_creator_id)
    .bind(&now_ts)
    .execute(db)
    .await?;
    sqlx::query(
        "INSERT INTO payout_batches (id, month, title, total_cents, claim_count, status, paid_ref, created_by, paid_by, paid_at, created_at)
         VALUES ($1,$2,'Scenario Paid Batch',5700,2,'paid','SCEN-BATCH-2026',$3,$4,$5,$5)
         ON CONFLICT (id) DO NOTHING",
    )
    .bind(SCENARIO_ID_BASE + 1)
    .bind(&paid_month)
    .bind(fin_creator_id)
    .bind(fin_payer_id)
    .bind(&now_ts)
    .execute(db)
    .await?;

    let overdue_ts = kl(today - Duration::days(10), 10, 0);
    let past_month_ts = kl(past_month_day, 22, 0);
    let past_quarter_ts = kl(past_quarter_day, 10, 0);
    #[allow(clippy::type_complexity)]
    let scen_reimbs: Vec<(
        i64,
        i64,
        Option<i64>,
        i64,
        &str,
        Option<i64>,
        &str,
        Option<i64>,
        i64,
        &str,
        Option<i64>,
        Option<String>,
        &str,
        &str,
        Option<i64>,
        Option<i64>,
        Option<i64>,
        Option<i64>,
        &str,
    )> = vec![
        (
            SCENARIO_ID_BASE,
            elder_id,
            Some(ride_ids[0]),
            1800,
            "Pending Grab claim",
            Some(SCENARIO_ID_BASE + 4),
            "pending",
            None,
            0,
            "",
            None,
            None,
            "grab",
            "standard",
            None,
            Some(ev_pub),
            None,
            None,
            &now_ts,
        ),
        (
            SCENARIO_ID_BASE + 1,
            elder_id,
            None,
            2200,
            "Returned Grab claim",
            Some(SCENARIO_ID_BASE + 4),
            "returned",
            Some(transport_id),
            0,
            "",
            None,
            None,
            "grab",
            "standard",
            None,
            Some(ev_pub),
            None,
            None,
            &now_ts,
        ),
        (
            SCENARIO_ID_BASE + 2,
            caregiver_id,
            None,
            1200,
            "Rejected Grab claim",
            Some(SCENARIO_ID_BASE + 4),
            "rejected",
            Some(transport_id),
            0,
            "",
            None,
            None,
            "grab",
            "standard",
            None,
            Some(ev_pub),
            None,
            None,
            &now_ts,
        ),
        (
            SCENARIO_ID_BASE + 3,
            carpool_driver_id,
            None,
            2500,
            "Approved Grab in open batch",
            Some(SCENARIO_ID_BASE + 4),
            "approved",
            Some(lead_id),
            1,
            "",
            None,
            None,
            "grab",
            "direct_return",
            Some(SCENARIO_ID_BASE),
            Some(ev_pub),
            None,
            None,
            &now_ts,
        ),
        (
            SCENARIO_ID_BASE + 4,
            single_driver_id,
            None,
            1900,
            "Overdue unbatched approved dispersal claim",
            Some(SCENARIO_ID_BASE + 5),
            "approved",
            Some(transport_id),
            0,
            "",
            None,
            None,
            "mileage",
            "direct_return",
            None,
            Some(ev_finished),
            None,
            Some(2),
            &overdue_ts,
        ),
        (
            SCENARIO_ID_BASE + 5,
            carpool_driver_id,
            Some(ride_ids[7]),
            3200,
            "Paid mileage supper claim",
            Some(SCENARIO_ID_BASE + 5),
            "paid",
            Some(lead_id),
            1,
            "SCEN-DNT-01",
            Some(fin_payer_id),
            Some(now_ts.clone()),
            "mileage",
            "supper",
            Some(SCENARIO_ID_BASE + 1),
            Some(ev_finished),
            None,
            Some(2),
            &now_ts,
        ),
        (
            SCENARIO_ID_BASE + 6,
            single_driver_id,
            None,
            2500,
            "Paid visitor special allowance",
            None,
            "paid",
            Some(transport_id),
            1,
            "SCEN-DNT-02",
            Some(fin_payer_id),
            Some(now_ts.clone()),
            "visitor_special",
            "standard",
            Some(SCENARIO_ID_BASE + 1),
            Some(ev_pub),
            Some(SCENARIO_ID_BASE + 1),
            None,
            &now_ts,
        ),
        (
            SCENARIO_ID_BASE + 7,
            carpool_driver_id,
            None,
            3500,
            "Pending visitor special request",
            None,
            "pending",
            None,
            0,
            "",
            None,
            None,
            "visitor_special",
            "standard",
            None,
            Some(ev_pub),
            Some(SCENARIO_ID_BASE),
            None,
            &now_ts,
        ),
        (
            SCENARIO_ID_BASE + 8,
            carpool_driver_id,
            None,
            1400,
            "Today post-event supper dispersal",
            None,
            "approved",
            Some(lead_id),
            1,
            "",
            None,
            None,
            "mileage",
            "supper",
            None,
            Some(ev_today),
            None,
            Some(4),
            &now_ts,
        ),
        (
            SCENARIO_ID_BASE + 9,
            traffic_member_id,
            None,
            12500,
            "High-amount (>RM100) visitor special detour",
            None,
            "pending",
            None,
            0,
            "",
            None,
            None,
            "visitor_special",
            "standard",
            None,
            Some(ev_pub),
            Some(SCENARIO_ID_BASE + 3),
            None,
            &now_ts,
        ),
        (
            SCENARIO_ID_BASE + 10,
            carpool_driver_id,
            None,
            1400,
            "Prior-month paid dispersal mileage",
            Some(SCENARIO_ID_BASE + 5),
            "paid",
            Some(lead_id),
            1,
            "SCEN-M-01",
            Some(fin_payer_id),
            Some(past_month_ts.clone()),
            "mileage",
            "direct_return",
            Some(SCENARIO_ID_BASE + 1),
            Some(ev_past_month),
            None,
            Some(2),
            &past_month_ts,
        ),
        (
            SCENARIO_ID_BASE + 11,
            single_driver_id,
            None,
            1800,
            "Prior-quarter paid dispersal mileage",
            Some(SCENARIO_ID_BASE + 5),
            "paid",
            Some(lead_id),
            1,
            "SCEN-Q-01",
            Some(fin_payer_id),
            Some(past_quarter_ts.clone()),
            "mileage",
            "direct_return",
            Some(SCENARIO_ID_BASE + 1),
            Some(ev_past_quarter),
            None,
            Some(4),
            &past_quarter_ts,
        ),
    ];
    for (
        rid,
        uid,
        ride_id,
        amt,
        desc,
        rec_fid,
        status,
        rev_by,
        verified,
        paid_ref,
        paid_by,
        paid_at,
        kind,
        ttype,
        batch_id,
        ev_id,
        pv_id,
        dest_area_id,
        upd_at,
    ) in scen_reimbs
    {
        let req_by = (kind == "visitor_special").then_some(lead_id);
        let special_reason = if kind == "visitor_special" {
            "Late-night detour for elderly visitor"
        } else {
            ""
        };
        sqlx::query(
            "INSERT INTO reimbursements (id, user_id, ride_id, amount_cents, description, receipt_file_id, payee_name, payee_phone, status, review_note, reviewed_by, payee_verified, paid_ref, paid_by, paid_at, kind, event_id, destination_area_id, trip_type, batch_id, plan_visitor_id, special_reason, requested_by, demo_batch, created_at, updated_at)
             VALUES ($1,$2,$3,$4,$5,$6,'Scenario Payee','012-310 9107',$7,'Scenario note',$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,$18,$19,$20,$21,$22,$22)
             ON CONFLICT (id) DO UPDATE SET
                 destination_area_id=EXCLUDED.destination_area_id, updated_at=EXCLUDED.updated_at",
        )
        .bind(rid)
        .bind(uid)
        .bind(ride_id)
        .bind(amt)
        .bind(desc)
        .bind(rec_fid)
        .bind(status)
        .bind(rev_by)
        .bind(verified)
        .bind(paid_ref)
        .bind(paid_by)
        .bind(paid_at)
        .bind(kind)
        .bind(ev_id)
        .bind(dest_area_id)
        .bind(ttype)
        .bind(batch_id)
        .bind(pv_id)
        .bind(special_reason)
        .bind(req_by)
        .bind(SCENARIO_BATCH)
        .bind(upd_at)
        .execute(db)
        .await?;
    }

    // Settlements (draft, published, closed; equal & custom; all 4 share statuses with accurate paid_cents; revisions)
    sqlx::query(
        "INSERT INTO settlements (id, event_id, created_by, title, split_mode, subsidy_cents, payee_name, payee_account, payee_qr_file_id, due_date, status, version, demo_batch, created_at, updated_at)
         VALUES ($1,$2,$3,'场景活动费用分摊','custom',500,'Traffic Lead','DNT-SCEN',$4,$5,'published',2,$6,$7,$7)
         ON CONFLICT (id) DO NOTHING",
    )
    .bind(SCENARIO_ID_BASE)
    .bind(ev_finished)
    .bind(lead_id)
    .bind(Some(SCENARIO_ID_BASE + 6))
    .bind(in_days(7))
    .bind(SCENARIO_BATCH)
    .bind(&now_ts)
    .execute(db)
    .await?;
    sqlx::query(
        "INSERT INTO settlements (id, event_id, created_by, title, split_mode, subsidy_cents, payee_name, payee_account, payee_qr_file_id, due_date, status, version, demo_batch, created_at, updated_at)
         VALUES ($1,$2,$3,'今日活动费用草稿','equal',0,'Traffic Lead','DNT-SCEN',NULL,$4,'draft',1,$5,$6,$6)
         ON CONFLICT (id) DO NOTHING",
    )
    .bind(SCENARIO_ID_BASE + 1)
    .bind(ev_today)
    .bind(lead_id)
    .bind(in_days(5))
    .bind(SCENARIO_BATCH)
    .bind(&now_ts)
    .execute(db)
    .await?;
    sqlx::query(
        "INSERT INTO settlements (id, event_id, created_by, title, split_mode, subsidy_cents, payee_name, payee_account, payee_qr_file_id, due_date, status, version, demo_batch, created_at, updated_at)
         VALUES ($1,$2,$3,'上月退修会已结账单','equal',0,'Traffic Lead','DNT-SCEN',$4,$5,'closed',1,$6,$7,$7)
         ON CONFLICT (id) DO NOTHING",
    )
    .bind(SCENARIO_ID_BASE + 2)
    .bind(ev_past_month)
    .bind(lead_id)
    .bind(Some(SCENARIO_ID_BASE + 6))
    .bind(kl(past_month_day + Duration::days(5), 23, 59))
    .bind(SCENARIO_BATCH)
    .bind(&past_month_ts)
    .execute(db)
    .await?;
    for (si_id, sid, label, amt, rec) in [
        (
            SCENARIO_ID_BASE,
            SCENARIO_ID_BASE,
            "Court Rental",
            3500i64,
            Some(SCENARIO_ID_BASE + 7),
        ),
        (
            SCENARIO_ID_BASE + 1,
            SCENARIO_ID_BASE,
            "Refreshments",
            1500,
            None,
        ),
        (
            SCENARIO_ID_BASE + 2,
            SCENARIO_ID_BASE + 1,
            "Supper Catering Draft",
            6000,
            None,
        ),
        (
            SCENARIO_ID_BASE + 3,
            SCENARIO_ID_BASE + 2,
            "Hall Booking",
            4000,
            Some(SCENARIO_ID_BASE + 7),
        ),
    ] {
        sqlx::query(
            "INSERT INTO settlement_items (id, settlement_id, label, amount_cents, receipt_file_id, demo_batch)
             VALUES ($1,$2,$3,$4,$5,$6) ON CONFLICT (id) DO NOTHING",
        )
        .bind(si_id)
        .bind(sid)
        .bind(label)
        .bind(amt)
        .bind(rec)
        .bind(SCENARIO_BATCH)
        .execute(db)
        .await?;
    }
    for (sh_id, sid, uid, amt, paid_c, status, proof, txn, note) in [
        (
            SCENARIO_ID_BASE,
            SCENARIO_ID_BASE,
            elder_id,
            1500i64,
            1500i64,
            "pending",
            Some(SCENARIO_ID_BASE + 8),
            "SCEN-TXN-91001",
            "",
        ),
        (
            SCENARIO_ID_BASE + 1,
            SCENARIO_ID_BASE,
            caregiver_id,
            1500,
            1500,
            "confirmed",
            None,
            "SCEN-TXN-91002",
            "",
        ),
        (
            SCENARIO_ID_BASE + 2,
            SCENARIO_ID_BASE,
            usher_id,
            1500,
            1000,
            "needs_info",
            None,
            "SCEN-TXN-91003",
            "Bill revised from RM10 to RM15; please top up RM5",
        ),
        (
            SCENARIO_ID_BASE + 3,
            SCENARIO_ID_BASE,
            fam_member_id,
            1500,
            0,
            "unpaid",
            None,
            "",
            "",
        ),
        (
            SCENARIO_ID_BASE + 4,
            SCENARIO_ID_BASE + 2,
            elder_id,
            2000,
            2000,
            "confirmed",
            Some(SCENARIO_ID_BASE + 8),
            "SCEN-TXN-91005",
            "",
        ),
        (
            SCENARIO_ID_BASE + 5,
            SCENARIO_ID_BASE + 2,
            fam_member_id,
            2000,
            2000,
            "confirmed",
            None,
            "SCEN-TXN-91006",
            "",
        ),
    ] {
        sqlx::query(
            "INSERT INTO settlement_shares (id, settlement_id, user_id, amount_cents, paid_cents, status, proof_file_id, txn_ref, paid_date, note, demo_batch, updated_at)
             VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$9)
             ON CONFLICT (id) DO UPDATE SET
                 paid_cents=EXCLUDED.paid_cents, status=EXCLUDED.status, note=EXCLUDED.note, updated_at=EXCLUDED.updated_at",
        )
        .bind(sh_id)
        .bind(sid)
        .bind(uid)
        .bind(amt)
        .bind(paid_c)
        .bind(status)
        .bind(proof)
        .bind(txn)
        .bind(&now_ts)
        .bind(note)
        .bind(SCENARIO_BATCH)
        .execute(db)
        .await?;
    }
    for (rev_id, sid, ver, snap, reason) in [
        (
            SCENARIO_ID_BASE,
            SCENARIO_ID_BASE,
            1i64,
            r#"{"title":"场景活动费用分摊","total_cents":4500}"#,
            "Scenario initial publish",
        ),
        (
            SCENARIO_ID_BASE + 1,
            SCENARIO_ID_BASE,
            2,
            r#"{"title":"场景活动费用分摊","total_cents":5000}"#,
            "Added court water bottle cost",
        ),
    ] {
        sqlx::query(
            "INSERT INTO settlement_revisions (id, settlement_id, version, snapshot, reason, created_by, demo_batch, created_at)
             VALUES ($1,$2,$3,$4::jsonb,$5,$6,$7,$8) ON CONFLICT (id) DO NOTHING",
        )
        .bind(rev_id)
        .bind(sid)
        .bind(ver)
        .bind(snap)
        .bind(reason)
        .bind(lead_id)
        .bind(SCENARIO_BATCH)
        .bind(&now_ts)
        .execute(db)
        .await?;
    }

    // Multi-step entity_status_history timelines across ride, reimbursement, event, settlement
    sqlx::query(
        "DELETE FROM entity_status_history
         WHERE ((entity_type = 'ride' AND entity_id = $1)
             OR (entity_type = 'reimbursement' AND entity_id = $2)
             OR (entity_type = 'event' AND entity_id = $3)
             OR (entity_type = 'settlement' AND entity_id = $4))
           AND (id < $5 OR id > $6)",
    )
    .bind(ride_ids[20])
    .bind(SCENARIO_ID_BASE + 5)
    .bind(ev_finished)
    .bind(SCENARIO_ID_BASE + 2)
    .bind(SCENARIO_ID_BASE + 100)
    .bind(SCENARIO_ID_BASE + 116)
    .execute(db)
    .await?;
    for (idx, (etype, eid, from_s, to_s, actor, reason)) in [
        (
            "ride",
            ride_ids[20],
            None::<&str>,
            "pending_driver",
            Some(elder_id),
            "Booked today service ride",
        ),
        (
            "ride",
            ride_ids[20],
            Some("pending_driver"),
            "pending_passenger",
            Some(carpool_driver_id),
            "Driver offered pickup",
        ),
        (
            "ride",
            ride_ids[20],
            Some("pending_passenger"),
            "pending_approval",
            Some(elder_id),
            "Passenger accepted offer",
        ),
        (
            "ride",
            ride_ids[20],
            Some("pending_approval"),
            "confirmed",
            Some(lead_id),
            "Traffic lead approved",
        ),
        (
            "ride",
            ride_ids[20],
            Some("confirmed"),
            "in_progress",
            Some(carpool_driver_id),
            "Departed for pickup",
        ),
        (
            "ride",
            ride_ids[20],
            Some("in_progress"),
            "completed",
            Some(carpool_driver_id),
            "Arrived at church",
        ),
        (
            "reimbursement",
            SCENARIO_ID_BASE + 5,
            None,
            "pending",
            Some(carpool_driver_id),
            "Submitted supper mileage",
        ),
        (
            "reimbursement",
            SCENARIO_ID_BASE + 5,
            Some("pending"),
            "returned",
            Some(lead_id),
            "Attach receipt photo",
        ),
        (
            "reimbursement",
            SCENARIO_ID_BASE + 5,
            Some("returned"),
            "pending",
            Some(carpool_driver_id),
            "Resubmitted with receipt",
        ),
        (
            "reimbursement",
            SCENARIO_ID_BASE + 5,
            Some("pending"),
            "approved",
            Some(lead_id),
            "Verified against fare sheet",
        ),
        (
            "reimbursement",
            SCENARIO_ID_BASE + 5,
            Some("approved"),
            "paid",
            Some(fin_payer_id),
            "Paid in SCEN-BATCH-2026",
        ),
        (
            "event",
            ev_finished,
            None,
            "draft",
            Some(lead_id),
            "Created draft tournament",
        ),
        (
            "event",
            ev_finished,
            Some("draft"),
            "published",
            Some(lead_id),
            "Published to Sports & Youth",
        ),
        (
            "event",
            ev_finished,
            Some("published"),
            "finished",
            Some(lead_id),
            "Event completed",
        ),
        (
            "settlement",
            SCENARIO_ID_BASE + 2,
            None,
            "draft",
            Some(lead_id),
            "Prepared hall split",
        ),
        (
            "settlement",
            SCENARIO_ID_BASE + 2,
            Some("draft"),
            "published",
            Some(lead_id),
            "Published to participants",
        ),
        (
            "settlement",
            SCENARIO_ID_BASE + 2,
            Some("published"),
            "closed",
            Some(lead_id),
            "All shares confirmed",
        ),
    ]
    .into_iter()
    .enumerate()
    {
        sqlx::query(
            "INSERT INTO entity_status_history (id, entity_type, entity_id, from_status, to_status, changed_by, reason, changed_at)
             VALUES ($1,$2,$3,$4,$5,$6,$7,$8) ON CONFLICT (id) DO NOTHING",
        )
        .bind(SCENARIO_ID_BASE + 100 + idx as i64)
        .bind(etype)
        .bind(eid)
        .bind(from_s)
        .bind(to_s)
        .bind(actor)
        .bind(reason)
        .bind(&now_ts)
        .execute(db)
        .await?;
    }

    // --- 11. Saved places, recurring schedules, badges, announcements, push, deliveries, help, guide, audit ---
    for (sp_id, uid, label, area_id, addr, lat, lng, def) in [
        (
            SCENARIO_ID_BASE,
            elder_id,
            "Home (PJ)",
            1i64,
            "No 18, Jalan PJ 1",
            Some(3.11f64),
            Some(101.62f64),
            1i64,
        ),
        (
            SCENARIO_ID_BASE + 1,
            elder_id,
            "Clinic (SS2)",
            2,
            "Jalan SS2/24 Clinic",
            Some(3.118),
            Some(101.625),
            0,
        ),
        (
            SCENARIO_ID_BASE + 2,
            caregiver_id,
            "Parents House (No Pin)",
            2,
            "Jalan SS2/24",
            None,
            None,
            1,
        ),
    ] {
        sqlx::query(
            "INSERT INTO saved_places (id, user_id, label, area_id, address, gate_notes, lat, lng, is_default, created_at, updated_at)
             VALUES ($1,$2,$3,$4,$5,'Wait at north guardhouse',$6,$7,$8,$9,$9)
             ON CONFLICT (id) DO NOTHING",
        )
        .bind(sp_id)
        .bind(uid)
        .bind(label)
        .bind(area_id)
        .bind(addr)
        .bind(lat)
        .bind(lng)
        .bind(def)
        .bind(&now_ts)
        .execute(db)
        .await?;
    }
    let today_ymd = today.format("%Y-%m-%d").to_string();
    for (rs_id, uid, kind, label, aid, assist, active, last_gen) in [
        (
            SCENARIO_ID_BASE,
            elder_id,
            "passenger",
            "Sunday Service Pickup",
            1i64,
            "wheelchair",
            1i64,
            Some(today_ymd.as_str()),
        ),
        (
            SCENARIO_ID_BASE + 1,
            carpool_driver_id,
            "driver",
            "Sunday Morning Drive Slot",
            1,
            "",
            1,
            None,
        ),
        (
            SCENARIO_ID_BASE + 2,
            caregiver_id,
            "passenger",
            "Paused Toddler Pickup",
            2,
            "stroller",
            0,
            None,
        ),
    ] {
        sqlx::query(
            "INSERT INTO recurring_ride_schedules (id, user_id, kind, label, weekday, pickup_time, area_id, pickup_address, destination, seats, assistance, notes, lead_days, active, last_generated_date, created_at, updated_at)
             VALUES ($1,$2,$3,$4,0,'08:30',$5,'No 18 Jalan PJ 1','PJ State CMC 教会',1,$6,'',3,$7,$8,$9,$9)
             ON CONFLICT (id) DO UPDATE SET active=EXCLUDED.active, last_generated_date=EXCLUDED.last_generated_date",
        )
        .bind(rs_id)
        .bind(uid)
        .bind(kind)
        .bind(label)
        .bind(aid)
        .bind(assist)
        .bind(active)
        .bind(last_gen)
        .bind(&now_ts)
        .execute(db)
        .await?;
    }
    sqlx::query("DELETE FROM user_badge_icons WHERE badge_key = 'first_drive'")
        .execute(db)
        .await?;
    for (uid, bkey, icon) in [
        (carpool_driver_id, "carpool", "heart"),
        (carpool_driver_id, "regular", "award"),
        (lead_id, "traffic_planner", "badge_route_compass"),
        (elder_id, "member_first_journey", "badge_joy_rider"),
    ] {
        sqlx::query(
            "INSERT INTO user_badge_icons (user_id, badge_key, icon, updated_at, updated_by)
             VALUES ($1,$2,$3,$4,$5)
             ON CONFLICT (user_id, badge_key) DO UPDATE SET icon=EXCLUDED.icon, updated_at=EXCLUDED.updated_at",
        )
        .bind(uid)
        .bind(bkey)
        .bind(icon)
        .bind(&now_ts)
        .bind(admin_id)
        .execute(db)
        .await?;
    }
    for (aid, title, body, pinned, targeted, creator, target_gid) in [
        (
            SCENARIO_ID_BASE,
            "大学组交通群公告",
            "请大学组成员准时在北门等候。",
            0i64,
            1i64,
            lead_id,
            Some(college_gid),
        ),
        (
            SCENARIO_ID_BASE + 1,
            "主日接送停车指引（置顶）",
            "主日当天义工司机请优先停靠北门下客区。",
            1,
            0,
            admin_id,
            None,
        ),
        (
            SCENARIO_ID_BASE + 2,
            "青年团契宵夜拼车提醒",
            "青年团契聚会后如需拼车去宵夜，请在行程详情选择参加宵夜。",
            0,
            1,
            lead_id,
            Some(2),
        ),
        (
            SCENARIO_ID_BASE + 3,
            "新生迎新交通接驳须知",
            "大学组新生请提前确认上车点照片。",
            0,
            1,
            cell_leader_id,
            Some(freshman_gid),
        ),
    ] {
        sqlx::query(
            "INSERT INTO announcements (id, title, body, pinned, targeted, created_by, demo_batch, created_at)
             VALUES ($1,$2,$3,$4,$5,$6,$7,$8) ON CONFLICT (id) DO NOTHING",
        )
        .bind(aid)
        .bind(title)
        .bind(body)
        .bind(pinned)
        .bind(targeted)
        .bind(creator)
        .bind(SCENARIO_BATCH)
        .bind(&now_ts)
        .execute(db)
        .await?;
        if let Some(gid) = target_gid {
            sqlx::query(
                "INSERT INTO announcement_groups (announcement_id, group_id) VALUES ($1,$2) ON CONFLICT (announcement_id, group_id) DO NOTHING",
            )
            .bind(aid)
            .bind(gid)
            .execute(db)
            .await?;
        }
    }
    for (uid, muted, quiet_s, quiet_e, tg_blocked) in [
        (carpool_driver_id, "[]", "23:00", "06:30", 0i64),
        (elder_id, r#"["chat"]"#, "", "", 0),
        (traffic_member_id, r#"["general"]"#, "22:30", "07:00", 1),
    ] {
        sqlx::query(
            "INSERT INTO user_notification_prefs (user_id, muted_categories, quiet_hours_start, quiet_hours_end, hide_lock_details, driver_remind_mins, telegram_blocked, updated_at)
             VALUES ($1,$2::jsonb,$3,$4,1,45,$5,$6)
             ON CONFLICT (user_id) DO UPDATE SET telegram_blocked=EXCLUDED.telegram_blocked",
        )
        .bind(uid)
        .bind(muted)
        .bind(quiet_s)
        .bind(quiet_e)
        .bind(tg_blocked)
        .bind(&now_ts)
        .execute(db)
        .await?;
    }
    sqlx::query(
        "INSERT INTO push_subscriptions (id, user_id, endpoint, p256dh, auth, user_agent, device_label, created_at)
         VALUES ($1,$2,'https://push.example.org/scen/91007','scen-p256dh','scen-auth','Mozilla/5.0','Desktop Chrome',$3)
         ON CONFLICT (id) DO NOTHING",
    )
    .bind(SCENARIO_ID_BASE)
    .bind(carpool_driver_id)
    .bind(&now_ts)
    .execute(db)
    .await?;
    for (mp_id, uid, plat, prov, tok) in [
        (
            SCENARIO_ID_BASE,
            carpool_driver_id,
            "ios",
            "apns",
            "scen-apns-token-91007",
        ),
        (
            SCENARIO_ID_BASE + 1,
            elder_id,
            "android",
            "fcm",
            "scen-fcm-token-91009",
        ),
        (
            SCENARIO_ID_BASE + 2,
            traffic_member_id,
            "android",
            "unifiedpush",
            "scen-up-token-91016",
        ),
    ] {
        sqlx::query(
            "INSERT INTO mobile_push_tokens (id, user_id, platform, provider, token, device_label, created_at)
             VALUES ($1,$2,$3,$4,$5,'Scenario Device',$6) ON CONFLICT (id) DO NOTHING",
        )
        .bind(mp_id)
        .bind(uid)
        .bind(plat)
        .bind(prov)
        .bind(tok)
        .bind(&now_ts)
        .execute(db)
        .await?;
    }
    // Notifications across all 9 categories & all 3 priorities (read + unread)
    for (nid, uid, title, body, link, cat, etype, prio, ent_type, ent_id, read_at) in [
        (
            SCENARIO_ID_BASE,
            elder_id,
            "接送提醒",
            "司机即将抵达北门。",
            "/rides/91005",
            "ride",
            "ride_reminder",
            "urgent",
            "ride",
            Some(ride_ids[4]),
            None::<String>,
        ),
        (
            SCENARIO_ID_BASE + 1,
            elder_id,
            "今日主日崇拜已开始",
            "欢迎使用二维码签到或预约回程。",
            "/events/9107",
            "event",
            "event_started",
            "normal",
            "event",
            Some(ev_today),
            None,
        ),
        (
            SCENARIO_ID_BASE + 2,
            usher_id,
            "账单金额已更新",
            "请核对修订后的分摊差额。",
            "/costs",
            "cost",
            "settlement_revised",
            "urgent",
            "settlement",
            Some(SCENARIO_ID_BASE),
            None,
        ),
        (
            SCENARIO_ID_BASE + 3,
            elder_id,
            "求助工单已回复",
            "交通组已回复您的集合门照片问题。",
            "/help/91001",
            "help",
            "help_replied",
            "normal",
            "help_ticket",
            Some(SCENARIO_ID_BASE),
            Some(now_ts.clone()),
        ),
        (
            SCENARIO_ID_BASE + 4,
            elder_id,
            "主日接送停车指引",
            "请留意北门下客区。",
            "/",
            "announcement",
            "announcement_created",
            "low",
            "announcement",
            Some(SCENARIO_ID_BASE + 1),
            None,
        ),
        (
            SCENARIO_ID_BASE + 5,
            fam_applicant_id,
            "家庭群组申请",
            "Scenario Caregiver 邀请您加入家庭名单。",
            "/me/family",
            "family",
            "family_request",
            "normal",
            "family",
            Some(SCENARIO_ID_BASE),
            None,
        ),
        (
            SCENARIO_ID_BASE + 6,
            super_id,
            "待复核安全请求",
            "有一笔通行密钥重置等待第二位管理员审批。",
            "/admin/members",
            "admin",
            "passkey_reset_pending",
            "urgent",
            "user",
            Some(transport_id),
            None,
        ),
        (
            SCENARIO_ID_BASE + 7,
            elder_id,
            "行程群聊新消息",
            "司机已在群聊回复上车时间。",
            "/rides/91005",
            "chat",
            "trip_chat",
            "low",
            "ride",
            Some(ride_ids[4]),
            Some(now_ts.clone()),
        ),
        (
            SCENARIO_ID_BASE + 8,
            admin_id,
            "系统版本更新",
            "欢迎体验最新季度报表与代码配置功能。",
            "/admin",
            "general",
            "system_info",
            "low",
            "",
            None,
            Some(now_ts.clone()),
        ),
    ] {
        sqlx::query(
            "INSERT INTO notifications (id, user_id, title, body, link, category, event_type, priority, entity_type, entity_id, read_at, demo_batch, created_at)
             VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13) ON CONFLICT (id) DO NOTHING",
        )
        .bind(nid)
        .bind(uid)
        .bind(title)
        .bind(body)
        .bind(link)
        .bind(cat)
        .bind(etype)
        .bind(prio)
        .bind(ent_type)
        .bind(ent_id)
        .bind(read_at)
        .bind(SCENARIO_BATCH)
        .bind(&now_ts)
        .execute(db)
        .await?;
    }
    for (nd_id, channel, status, err) in [
        (SCENARIO_ID_BASE, "mobile_push", "pending", ""),
        (SCENARIO_ID_BASE + 1, "telegram", "retry", "429 retry-after"),
        (SCENARIO_ID_BASE + 2, "web_push", "delivered", ""),
        (
            SCENARIO_ID_BASE + 3,
            "whatsapp_webhook",
            "failed",
            "502 bad gateway",
        ),
        (SCENARIO_ID_BASE + 4, "web_push", "gone", "410 expired"),
    ] {
        sqlx::query(
            "INSERT INTO notification_deliveries (id, notification_id, user_id, channel, target_id, target_ref, title, body, link, category, priority, status, attempts, last_error, created_at)
             VALUES ($1,$2,$3,$4,$5,'scen-ref','Scenario Delivery','Outbox delivery test','/rides/91005','ride','normal',$6,1,$7,$8)
             ON CONFLICT (id) DO NOTHING",
        )
        .bind(nd_id)
        .bind(SCENARIO_ID_BASE)
        .bind(elder_id)
        .bind(channel)
        .bind(SCENARIO_ID_BASE)
        .bind(status)
        .bind(err)
        .bind(&now_ts)
        .execute(db)
        .await?;
    }
    for (ht_id, uid, ride_opt, subj, st_val, assignee) in [
        (
            SCENARIO_ID_BASE,
            elder_id,
            Some(ride_ids[4]),
            "长辈上车指引照片",
            "answered",
            Some(usher_id),
        ),
        (
            SCENARIO_ID_BASE + 1,
            fam_member_id,
            None,
            "如何设置日历订阅链接？",
            "open",
            None,
        ),
        (
            SCENARIO_ID_BASE + 2,
            caregiver_id,
            Some(ride_ids[22]),
            "今日接送可否延后五分钟？",
            "open",
            Some(lead_id),
        ),
        (
            SCENARIO_ID_BASE + 3,
            oauth_id,
            None,
            "已解决：绑定 Google 账号登录",
            "closed",
            Some(lead_id),
        ),
    ] {
        sqlx::query(
            "INSERT INTO help_tickets (id, user_id, ride_id, subject, status, assignee_id, demo_batch, created_at, updated_at)
             VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$8) ON CONFLICT (id) DO NOTHING",
        )
        .bind(ht_id)
        .bind(uid)
        .bind(ride_opt)
        .bind(subj)
        .bind(st_val)
        .bind(assignee)
        .bind(SCENARIO_BATCH)
        .bind(&now_ts)
        .execute(db)
        .await?;
    }
    for (hr_id, tid, uid, body, fid) in [
        (
            SCENARIO_ID_BASE,
            SCENARIO_ID_BASE,
            usher_id,
            "请参考附件中的集合门照片。",
            Some(SCENARIO_ID_BASE + 9),
        ),
        (
            SCENARIO_ID_BASE + 1,
            SCENARIO_ID_BASE + 2,
            lead_id,
            "已通知司机，正在跟进中。",
            None,
        ),
        (
            SCENARIO_ID_BASE + 2,
            SCENARIO_ID_BASE + 3,
            lead_id,
            "账号已验证完成，本求助结案。",
            None,
        ),
    ] {
        sqlx::query(
            "INSERT INTO help_replies (id, ticket_id, user_id, body, file_id, demo_batch, created_at)
             VALUES ($1,$2,$3,$4,$5,$6,$7) ON CONFLICT (id) DO NOTHING",
        )
        .bind(hr_id)
        .bind(tid)
        .bind(uid)
        .bind(body)
        .bind(fid)
        .bind(SCENARIO_BATCH)
        .bind(&now_ts)
        .execute(db)
        .await?;
    }
    let guide_steps = json!([{
        "title_en": "Meet at north gate",
        "title_zh": "北门集合",
        "body_en": "Follow the posted sign photo.",
        "body_zh": "请按附图所示位置等候。",
        "image_file_id": SCENARIO_ID_BASE + 9,
        "link": "/rides"
    }])
    .to_string();
    for (gid, slug, tzh, ten, szh, sen, aud, is_pub, sort) in [
        (
            SCENARIO_ID_BASE,
            "scen-guide-screenshots",
            "场景附图指南",
            "Scenario guide with screenshots",
            "包含步骤截图文件的成员指南",
            "Member guide referencing scenario screenshot file",
            "member",
            true,
            2i32,
        ),
        (
            SCENARIO_ID_BASE + 1,
            "scen-guide-staff-codes",
            "场景职员：代码与功能开关",
            "Scenario staff guide: Code Setup & Flags",
            "示范职员指南与内部路径链接",
            "Published staff guide demonstrating admin links",
            "staff",
            true,
            3,
        ),
        (
            SCENARIO_ID_BASE + 2,
            "scen-guide-draft-unpublished",
            "场景草稿指南（未发布）",
            "Scenario unpublished draft guide",
            "仅指南编辑可见的未发布草稿",
            "Unpublished draft guide visible only to editors",
            "member",
            false,
            99,
        ),
    ] {
        sqlx::query(
            "INSERT INTO guide_workflows (id, slug, title_zh, title_en, summary_zh, summary_en, audience, steps, sort_order, published, updated_by, updated_at)
             VALUES ($1,$2,$3,$4,$5,$6,$7,$8::jsonb,$9,$10,$11,$12)
             ON CONFLICT (id) DO NOTHING",
        )
        .bind(gid)
        .bind(slug)
        .bind(tzh)
        .bind(ten)
        .bind(szh)
        .bind(sen)
        .bind(aud)
        .bind(&guide_steps)
        .bind(sort)
        .bind(is_pub)
        .bind(admin_id)
        .bind(&now_ts)
        .execute(db)
        .await?;
    }
    for (gid, uid, helpful) in [
        (SCENARIO_ID_BASE, elder_id, true),
        (SCENARIO_ID_BASE, fam_member_id, false),
    ] {
        sqlx::query(
            "INSERT INTO guide_feedback (guide_id, user_id, helpful, created_at)
             VALUES ($1,$2,$3,$4) ON CONFLICT (guide_id, user_id) DO NOTHING",
        )
        .bind(gid)
        .bind(uid)
        .bind(helpful)
        .bind(&now_ts)
        .execute(db)
        .await?;
    }
    for (alog_id, actor, action, ent, eid, ename, detail) in [
        (
            SCENARIO_ID_BASE,
            super_id,
            "seed.scenarios",
            "event",
            ev_pub,
            "场景主日崇拜与宵夜团契",
            "Seeded full scenario fixtures",
        ),
        (
            SCENARIO_ID_BASE + 1,
            lead_id,
            "ride.plan_assign",
            "ride",
            ride_ids[4],
            "Scenario Elder",
            "Assigned carpool driver on plan board",
        ),
        (
            SCENARIO_ID_BASE + 2,
            lead_id,
            "ride.plan_assign",
            "ride",
            ride_ids[17],
            "Scenario Family Member",
            "Assigned stroller carpool on plan board",
        ),
        (
            SCENARIO_ID_BASE + 3,
            lead_id,
            "ride.plan_assign",
            "ride",
            ride_ids[20],
            "Scenario Elder",
            "Assigned today outbound ride",
        ),
        (
            SCENARIO_ID_BASE + 4,
            lead_id,
            "ride.plan_assign",
            "ride",
            ride_ids[23],
            "Scenario Elder",
            "Assigned today return ride",
        ),
        (
            SCENARIO_ID_BASE + 5,
            lead_id,
            "ride.plan_assign",
            "ride",
            ride_ids[24],
            "Scenario Caregiver",
            "Assigned today return ride",
        ),
    ] {
        sqlx::query(
            "INSERT INTO audit_logs (id, actor_id, action, entity, entity_id, entity_name, detail, demo_batch, created_at)
             VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9)
             ON CONFLICT (id) DO NOTHING",
        )
        .bind(alog_id)
        .bind(actor)
        .bind(action)
        .bind(ent)
        .bind(eid)
        .bind(ename)
        .bind(detail)
        .bind(SCENARIO_BATCH)
        .bind(&now_ts)
        .execute(db)
        .await?;
    }

    sync_identity_sequences(db).await?;
    tracing::info!("Scenario fixtures seeded ({SCENARIO_BATCH})");
    Ok(())
}
