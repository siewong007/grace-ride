use chrono::Duration;
use sqlx::PgPool;
use std::collections::HashSet;
use std::path::Path;

use super::bootstrap::insert_reference_data;
use super::core::seed_core;
use super::edge::seed_edge_with_uploads;
use super::helpers::{
    analyze_current_schema, ensure_demo_batches, kl, stable_uuid, sync_identity_sequences, Rng,
    ADDRESSES, DESTINATIONS, FAMILY_NAMES, GENERATED_EVENT_ID_BASE, GENERATED_MEMBER_ID_BASE,
    GIVEN_NAMES, SCALE_ENTITY_ID_BASE, VEHICLE_COLORS, VEHICLE_MODELS,
};
use super::scenarios::seed_scenarios_with_uploads;
use super::verify::{seed_verify, SeedVerificationReport};
use super::{DEMO_BATCH, DEMO_PASSWORD, EDGE_BATCH, SCALE_BATCH, SCENARIO_BATCH};
use crate::routes::auth::hash_password;
use crate::util::{now, today_local};

/// Scalable synthetic dataset using bulk `UNNEST` inserts inside one transaction so
/// large benchmarks (`scale` = 1..=50_000 members + proportional vehicles, events,
/// signups, rides, reimbursements, notifications, audit logs) run quickly and cleanly.
pub async fn seed_scale(db: &PgPool, scale: i64) -> anyhow::Result<()> {
    insert_reference_data(db).await?;
    ensure_demo_batches(db).await?;
    crate::perms::sync(db).await?;

    let n = scale.clamp(1, 50_000);
    let pw = hash_password(DEMO_PASSWORD).map_err(|e| anyhow::anyhow!("{e}"))?;
    let now_ts = now();
    let today = today_local();
    let mut rng = Rng::new();
    let mut plate_pool = HashSet::new();
    for p in ["VXX 1234", "WQA 8821", "BPM 3302", "BKS 4410", "VBE 7788"] {
        plate_pool.insert(p.to_string());
    }

    let n_usize = n as usize;
    let mut u_ids = Vec::with_capacity(n_usize);
    let mut u_names = Vec::with_capacity(n_usize);
    let mut u_emails = Vec::with_capacity(n_usize);
    let mut u_phones = Vec::with_capacity(n_usize);
    let mut u_roles = Vec::with_capacity(n_usize);
    let mut u_statuses = Vec::with_capacity(n_usize);
    let mut u_passwords = Vec::with_capacity(n_usize);
    let mut u_uuids = Vec::with_capacity(n_usize);
    let mut u_terms = Vec::with_capacity(n_usize);
    let mut u_carpool = Vec::with_capacity(n_usize);
    let mut u_spare = Vec::with_capacity(n_usize);

    let mut active_drivers = Vec::new();
    let mut active_members = Vec::new();
    let mut v_uids = Vec::new();
    let mut v_models = Vec::new();
    let mut v_colors = Vec::new();
    let mut v_plates = Vec::new();
    let mut v_seats = Vec::new();
    let mut da_uids = Vec::new();
    let mut da_areas = Vec::new();
    let mut gm_gids = Vec::new();
    let mut gm_uids = Vec::new();

    for i in 0..n {
        let id = GENERATED_MEMBER_ID_BASE + i;
        let seq = i + 1;
        let name = format!("{} {}", rng.pick(GIVEN_NAMES), rng.pick(FAMILY_NAMES));
        let email = format!("grdemo{:05}@example.org", id);
        let phone = format!("012-300 {:04}", seq);
        let (roles, status) = if rng.bool(0.03) {
            ("", "disabled")
        } else if rng.bool(0.55) {
            ("", "active")
        } else if rng.bool(0.18 / 0.45) {
            ("driver", "active")
        } else if rng.bool(0.06 / 0.27) {
            ("driver,leader", "active")
        } else if rng.bool(0.08 / 0.21) {
            ("leader", "active")
        } else if rng.bool(0.04 / 0.13) {
            ("transport,driver", "active")
        } else if rng.bool(0.03 / 0.09) {
            ("transport", "active")
        } else if rng.bool(0.02 / 0.06) {
            ("finance", "active")
        } else {
            ("admin", "active")
        };
        let active = status == "active";
        let is_driver = active && roles.contains("driver") && rng.bool(0.90);
        let carpool = if is_driver && rng.bool(0.40) { 1 } else { 0 };
        let spare = if carpool == 1 { rng.range(2, 4) } else { 1 };

        u_ids.push(id);
        u_names.push(name);
        u_emails.push(email);
        u_phones.push(phone);
        u_roles.push(roles.to_string());
        u_statuses.push(status.to_string());
        u_passwords.push(if active { Some(pw.clone()) } else { None });
        u_uuids.push(stable_uuid(id));
        u_terms.push(if active { Some(now_ts.clone()) } else { None });
        u_carpool.push(carpool);
        u_spare.push(spare);

        if active {
            active_members.push(id);
            gm_gids.push(1i64 + (i % 3));
            gm_uids.push(id);
        }
        if is_driver {
            active_drivers.push(id);
            v_uids.push(id);
            v_models.push(rng.pick(VEHICLE_MODELS).to_string());
            v_colors.push(rng.pick(VEHICLE_COLORS).to_string());
            v_plates.push(rng.unique_plate(&mut plate_pool));
            v_seats.push(5i64);
            let mut areas: Vec<i64> = vec![1, 2, 3, 4, 5, 6, 7, 8];
            rng.shuffle(&mut areas);
            for a in areas.into_iter().take(rng.range(1, 4) as usize) {
                da_uids.push(id);
                da_areas.push(a);
            }
        }
    }

    let mut tx = db.begin().await?;
    sqlx::query("SET LOCAL statement_timeout = 0")
        .execute(&mut *tx)
        .await?;
    sqlx::query(
        "INSERT INTO users (id, name, email, phone, roles, status, password_hash, webauthn_uuid, demo_batch, created_at, terms_accepted_at, terms_version, carpool_enabled, spare_seats)
         SELECT t.id, t.name, t.email, t.phone, t.roles, t.status, t.password_hash, t.webauthn_uuid, $12, $13, t.terms_accepted_at, $14, t.carpool_enabled, t.spare_seats
         FROM UNNEST(
             $1::BIGINT[], $2::TEXT[], $3::TEXT[], $4::TEXT[], $5::TEXT[], $6::TEXT[],
             $7::TEXT[], $8::TEXT[], $9::TEXT[], $10::BIGINT[], $11::BIGINT[]
         ) AS t(id, name, email, phone, roles, status, password_hash, webauthn_uuid, terms_accepted_at, carpool_enabled, spare_seats)
         ON CONFLICT (id) DO UPDATE SET
             name=EXCLUDED.name, email=EXCLUDED.email, roles=EXCLUDED.roles,
             status=EXCLUDED.status, carpool_enabled=EXCLUDED.carpool_enabled,
             spare_seats=EXCLUDED.spare_seats, demo_batch=EXCLUDED.demo_batch",
    )
    .bind(&u_ids)
    .bind(&u_names)
    .bind(&u_emails)
    .bind(&u_phones)
    .bind(&u_roles)
    .bind(&u_statuses)
    .bind(&u_passwords)
    .bind(&u_uuids)
    .bind(&u_terms)
    .bind(&u_carpool)
    .bind(&u_spare)
    .bind(SCALE_BATCH)
    .bind(&now_ts)
    .bind(crate::routes::auth::TERMS_VERSION)
    .execute(&mut *tx)
    .await?;

    if !v_uids.is_empty() {
        sqlx::query("UPDATE vehicles SET is_active = 0 WHERE user_id = ANY($1) AND is_active = 1")
            .bind(&v_uids)
            .execute(&mut *tx)
            .await?;
        sqlx::query(
            "INSERT INTO vehicles (user_id, model, color, plate, seats, demo_batch, is_active)
             SELECT u, m, c, p, s, $6, 1
             FROM UNNEST($1::BIGINT[], $2::TEXT[], $3::TEXT[], $4::TEXT[], $5::BIGINT[]) AS t(u, m, c, p, s)
             ON CONFLICT (user_id, plate) DO UPDATE SET model=EXCLUDED.model, is_active=1, demo_batch=EXCLUDED.demo_batch",
        )
        .bind(&v_uids)
        .bind(&v_models)
        .bind(&v_colors)
        .bind(&v_plates)
        .bind(&v_seats)
        .bind(SCALE_BATCH)
        .execute(&mut *tx)
        .await?;
    }
    if !da_uids.is_empty() {
        sqlx::query(
            "INSERT INTO driver_areas (user_id, area_id, demo_batch)
             SELECT u, a, $3 FROM UNNEST($1::BIGINT[], $2::BIGINT[]) AS t(u, a)
             ON CONFLICT DO NOTHING",
        )
        .bind(&da_uids)
        .bind(&da_areas)
        .bind(SCALE_BATCH)
        .execute(&mut *tx)
        .await?;
    }
    if !gm_uids.is_empty() {
        sqlx::query(
            "INSERT INTO group_members (group_id, user_id, demo_batch)
             SELECT g, u, $3 FROM UNNEST($1::BIGINT[], $2::BIGINT[]) AS t(g, u)
             ON CONFLICT DO NOTHING",
        )
        .bind(&gm_gids)
        .bind(&gm_uids)
        .bind(SCALE_BATCH)
        .execute(&mut *tx)
        .await?;
    }

    // Proportional events, signups, rides, reimbursements, notifications, audit_logs
    if !active_members.is_empty() {
        let ev_count = (n / 2).clamp(200, 1000);
        let mut e_ids = Vec::with_capacity(ev_count as usize);
        let mut e_titles = Vec::with_capacity(ev_count as usize);
        let mut e_kinds = Vec::with_capacity(ev_count as usize);
        let mut e_starts = Vec::with_capacity(ev_count as usize);
        let mut e_locs = Vec::with_capacity(ev_count as usize);
        let mut e_caps = Vec::with_capacity(ev_count as usize);
        let mut e_creators = Vec::with_capacity(ev_count as usize);
        let mut e_statuses = Vec::with_capacity(ev_count as usize);
        let mut e_codes = Vec::with_capacity(ev_count as usize);
        let mut eg_eids = Vec::with_capacity(ev_count as usize);
        let mut eg_gids = Vec::with_capacity(ev_count as usize);
        let kinds = ["badminton", "bowling", "kayak", "walk", "other"];
        for ei in 0..ev_count {
            let eid = GENERATED_EVENT_ID_BASE + ei;
            let day_off = (ei % 60) - 30;
            let dt = today + Duration::days(day_off);
            let status = if day_off < -2 {
                "finished"
            } else if ei % 15 == 0 {
                "cancelled"
            } else {
                "published"
            };
            e_ids.push(eid);
            e_titles.push(format!("Scale Event #{eid}"));
            e_kinds.push(kinds[(ei as usize) % kinds.len()].to_string());
            e_starts.push(kl(dt, 9 + (ei as i32 % 10), 0));
            e_locs.push(DESTINATIONS[(ei as usize) % DESTINATIONS.len()].to_string());
            e_caps.push(if ei % 4 == 0 { 0 } else { 20 });
            e_creators.push(active_members[(ei as usize) % active_members.len()]);
            e_statuses.push(status.to_string());
            e_codes.push(format!("SCL{eid:04}"));
            eg_eids.push(eid);
            eg_gids.push(1 + (ei % 3));
        }
        sqlx::query(
            "INSERT INTO events (id, title, kind, description, starts_at, location, capacity, created_by, status, checkin_code, demo_batch, created_at)
             SELECT id, title, kind, title, starts_at, loc, cap, creator, st, code, $10, $11
             FROM UNNEST($1::BIGINT[], $2::TEXT[], $3::TEXT[], $4::TEXT[], $5::TEXT[], $6::BIGINT[], $7::BIGINT[], $8::TEXT[], $9::TEXT[])
             AS t(id, title, kind, starts_at, loc, cap, creator, st, code)
             ON CONFLICT (id) DO UPDATE SET status=EXCLUDED.status, starts_at=EXCLUDED.starts_at, checkin_code=EXCLUDED.checkin_code, demo_batch=EXCLUDED.demo_batch",
        )
        .bind(&e_ids)
        .bind(&e_titles)
        .bind(&e_kinds)
        .bind(&e_starts)
        .bind(&e_locs)
        .bind(&e_caps)
        .bind(&e_creators)
        .bind(&e_statuses)
        .bind(&e_codes)
        .bind(SCALE_BATCH)
        .bind(&now_ts)
        .execute(&mut *tx)
        .await?;
        sqlx::query(
            "INSERT INTO event_groups (event_id, group_id, demo_batch)
             SELECT e, g, $3 FROM UNNEST($1::BIGINT[], $2::BIGINT[]) AS t(e, g) ON CONFLICT DO NOTHING",
        )
        .bind(&eg_eids)
        .bind(&eg_gids)
        .bind(SCALE_BATCH)
        .execute(&mut *tx)
        .await?;

        let signup_target = (n * 2).clamp(400, 60_000) as usize;
        let mut s_eids = Vec::with_capacity(signup_target);
        let mut s_uids = Vec::with_capacity(signup_target);
        let mut s_st = Vec::with_capacity(signup_target);
        let mut s_need = Vec::with_capacity(signup_target);
        let mut s_codes = Vec::with_capacity(signup_target);
        let mut seen_su = HashSet::with_capacity(signup_target);
        for si in 0..signup_target {
            let eid = e_ids[si % e_ids.len()];
            let uid = active_members[(si + (si / e_ids.len())) % active_members.len()];
            if seen_su.insert((eid, uid)) {
                s_eids.push(eid);
                s_uids.push(uid);
                s_st.push(if si % 11 == 0 { "waitlist" } else { "going" });
                s_need.push(i64::from(si % 2 == 0));
                s_codes.push(format!("PS{eid}_{uid}"));
            }
        }
        sqlx::query(
            "INSERT INTO event_signups (event_id, user_id, status, need_ride, pass_code, demo_batch, created_at)
             SELECT e, u, s, nr, pc, $6, $7 FROM UNNEST($1::BIGINT[], $2::BIGINT[], $3::TEXT[], $4::BIGINT[], $5::TEXT[]) AS t(e, u, s, nr, pc)
             ON CONFLICT (event_id, user_id) DO NOTHING",
        )
        .bind(&s_eids)
        .bind(&s_uids)
        .bind(&s_st)
        .bind(&s_need)
        .bind(&s_codes)
        .bind(SCALE_BATCH)
        .bind(&now_ts)
        .execute(&mut *tx)
        .await?;

        let ride_count = (n * 3).min(150_000);
        let rc = ride_count as usize;
        let mut r_ids = Vec::with_capacity(rc);
        let mut r_pids = Vec::with_capacity(rc);
        let mut r_dids: Vec<Option<i64>> = Vec::with_capacity(rc);
        let mut r_eids: Vec<Option<i64>> = Vec::with_capacity(rc);
        let mut r_at = Vec::with_capacity(rc);
        let mut r_area = Vec::with_capacity(rc);
        let mut r_addr = Vec::with_capacity(rc);
        let mut r_dest = Vec::with_capacity(rc);
        let mut r_status = Vec::with_capacity(rc);
        let mut r_trip: Vec<Option<i64>> = Vec::with_capacity(rc);
        let mut r_leg = Vec::with_capacity(rc);
        let ride_statuses = [
            "pending_driver",
            "confirmed",
            "completed",
            "pending_approval",
            "in_progress",
            "cancelled",
            "no_show",
            "pending_driver_confirm",
        ];
        for ri in 0..ride_count {
            let rid = SCALE_ENTITY_ID_BASE + ri;
            let pid = active_members[(ri as usize) % active_members.len()];
            let raw_status = ride_statuses[(ri as usize) % ride_statuses.len()];
            let day_off = (ri % 60) - 30;
            // Cap synthetic in_progress rides (<=2 drivers) so `make seed-full` does not exhaust
            // the default max_live_drivers=10 cap and block drivers from starting real trips.
            let status = if raw_status == "in_progress" && ri >= 16 {
                if day_off <= 0 {
                    "completed"
                } else {
                    "confirmed"
                }
            } else {
                raw_status
            };
            let did = if status == "pending_driver" || active_drivers.is_empty() {
                None
            } else {
                let candidate = active_drivers[(ri as usize) % active_drivers.len()];
                if candidate == pid {
                    active_drivers.iter().copied().find(|&d| d != pid)
                } else {
                    Some(candidate)
                }
            };
            let eid = if ri % 5 == 0 {
                None
            } else {
                Some(e_ids[(ri as usize) % e_ids.len()])
            };
            let dt = today + Duration::days(day_off);
            let pickup_at = format!("{}T{:02}:{:02}:00", dt, 7 + (ri % 13), (ri % 4) * 15);
            let trip = (matches!(status, "confirmed" | "in_progress" | "completed")
                && did.is_some())
            .then_some(rid);
            r_ids.push(rid);
            r_pids.push(pid);
            r_dids.push(did);
            r_eids.push(eid);
            r_at.push(pickup_at);
            r_area.push(1 + (ri % 8));
            r_addr.push(ADDRESSES[(ri as usize) % ADDRESSES.len()].to_string());
            r_dest.push(DESTINATIONS[(ri as usize) % DESTINATIONS.len()].to_string());
            r_status.push(status.to_string());
            r_trip.push(trip);
            r_leg.push(if ri % 3 == 0 { "return" } else { "outbound" });
        }
        sqlx::query(
            "INSERT INTO rides (id, passenger_id, driver_id, event_id, pickup_at, pickup_area_id, pickup_address, destination, seats, status, trip_id, leg, demo_batch, created_at, updated_at)
             SELECT id, p, d, e, at, area, addr, dest, 1, st, trip, leg, $12, $13, $13
             FROM UNNEST($1::BIGINT[], $2::BIGINT[], $3::BIGINT[], $4::BIGINT[], $5::TEXT[], $6::BIGINT[], $7::TEXT[], $8::TEXT[], $9::TEXT[], $10::BIGINT[], $11::TEXT[])
             AS t(id, p, d, e, at, area, addr, dest, st, trip, leg)
             ON CONFLICT (id) DO NOTHING",
        )
        .bind(&r_ids)
        .bind(&r_pids)
        .bind(&r_dids)
        .bind(&r_eids)
        .bind(&r_at)
        .bind(&r_area)
        .bind(&r_addr)
        .bind(&r_dest)
        .bind(&r_status)
        .bind(&r_trip)
        .bind(&r_leg)
        .bind(SCALE_BATCH)
        .bind(&now_ts)
        .execute(&mut *tx)
        .await?;

        let notif_count = n.min(20_000) as usize;
        let mut n_ids = Vec::with_capacity(notif_count);
        let mut n_uids = Vec::with_capacity(notif_count);
        let mut n_read: Vec<Option<String>> = Vec::with_capacity(notif_count);
        for ni in 0..notif_count {
            n_ids.push(SCALE_ENTITY_ID_BASE + ni as i64);
            n_uids.push(active_members[ni % active_members.len()]);
            n_read.push((ni % 2 == 0).then(|| now_ts.clone()));
        }
        sqlx::query(
            "INSERT INTO notifications (id, user_id, title, body, link, read_at, demo_batch, created_at)
             SELECT id, uid, 'Scale Notice', 'Synthetic scale notification', '/rides', rd, $4, $5
             FROM UNNEST($1::BIGINT[], $2::BIGINT[], $3::TEXT[]) AS t(id, uid, rd)
             ON CONFLICT (id) DO NOTHING",
        )
        .bind(&n_ids)
        .bind(&n_uids)
        .bind(&n_read)
        .bind(SCALE_BATCH)
        .bind(&now_ts)
        .execute(&mut *tx)
        .await?;

        let rb_count = n.min(20_000) as usize;
        let mut rb_ids = Vec::with_capacity(rb_count);
        let mut rb_uids = Vec::with_capacity(rb_count);
        let mut rb_amts = Vec::with_capacity(rb_count);
        let mut rb_sts = Vec::with_capacity(rb_count);
        let mut rb_revs: Vec<Option<i64>> = Vec::with_capacity(rb_count);
        let mut rb_paid_by: Vec<Option<i64>> = Vec::with_capacity(rb_count);
        let mut rb_paid_at: Vec<Option<String>> = Vec::with_capacity(rb_count);
        let mut rb_refs = Vec::with_capacity(rb_count);
        let mut rb_kinds = Vec::with_capacity(rb_count);
        let mut rb_eids = Vec::with_capacity(rb_count);
        let mut rb_ts = Vec::with_capacity(rb_count);
        let mut al_ids = Vec::with_capacity(rb_count);
        let mut al_actors = Vec::with_capacity(rb_count);
        let mut al_eids = Vec::with_capacity(rb_count);
        let mut al_ts = Vec::with_capacity(rb_count);
        let m_len = active_members.len();
        for i in 0..rb_count {
            let sid = SCALE_ENTITY_ID_BASE + i as i64;
            let uid = active_members[i % m_len];
            let day_ts = format!(
                "{}T10:{:02}:00",
                today - Duration::days((i % 180) as i64),
                i % 60
            );
            let (st_val, rev_opt, pb_opt, pa_opt, pref) = if m_len >= 3 && i % 3 == 0 {
                (
                    "paid",
                    Some(active_members[(i + 1) % m_len]),
                    Some(active_members[(i + 2) % m_len]),
                    Some(day_ts.clone()),
                    format!("SCL-DNT-{sid}"),
                )
            } else if m_len >= 2 && i % 3 == 1 {
                (
                    "approved",
                    Some(active_members[(i + 1) % m_len]),
                    None,
                    None,
                    String::new(),
                )
            } else {
                ("pending", None, None, None, String::new())
            };
            rb_ids.push(sid);
            rb_uids.push(uid);
            rb_amts.push(1000 + ((i as i64 % 5) * 500));
            rb_sts.push(st_val.to_string());
            rb_revs.push(rev_opt);
            rb_paid_by.push(pb_opt);
            rb_paid_at.push(pa_opt);
            rb_refs.push(pref);
            rb_kinds.push(if i % 2 == 0 { "grab" } else { "mileage" }.to_string());
            rb_eids.push(Some(e_ids[i % e_ids.len()]));
            rb_ts.push(day_ts.clone());

            al_ids.push(sid);
            al_actors.push(Some(uid));
            al_eids.push(Some(e_ids[i % e_ids.len()]));
            al_ts.push(day_ts);
        }
        sqlx::query(
            "INSERT INTO reimbursements (id, user_id, amount_cents, description, payee_name, payee_phone, status, reviewed_by, paid_ref, paid_by, paid_at, kind, event_id, demo_batch, created_at, updated_at)
             SELECT id, uid, amt, 'Scale claim', 'Scale Payee', '012-300 0000', st, rev, pref, pb, pa, kind, eid, $12, ts, ts
             FROM UNNEST($1::BIGINT[], $2::BIGINT[], $3::BIGINT[], $4::TEXT[], $5::BIGINT[], $6::TEXT[], $7::BIGINT[], $8::TEXT[], $9::TEXT[], $10::BIGINT[], $11::TEXT[])
             AS t(id, uid, amt, st, rev, pref, pb, pa, kind, eid, ts)
             ON CONFLICT (id) DO NOTHING",
        )
        .bind(&rb_ids)
        .bind(&rb_uids)
        .bind(&rb_amts)
        .bind(&rb_sts)
        .bind(&rb_revs)
        .bind(&rb_refs)
        .bind(&rb_paid_by)
        .bind(&rb_paid_at)
        .bind(&rb_kinds)
        .bind(&rb_eids)
        .bind(&rb_ts)
        .bind(SCALE_BATCH)
        .execute(&mut *tx)
        .await?;
        sqlx::query(
            "INSERT INTO audit_logs (id, actor_id, action, entity, entity_id, entity_name, detail, demo_batch, created_at)
             SELECT id, actor, 'scale.event', 'event', eid, 'Scale Event', 'Scale synthetic audit detail', $5, ts
             FROM UNNEST($1::BIGINT[], $2::BIGINT[], $3::BIGINT[], $4::TEXT[]) AS t(id, actor, eid, ts)
             ON CONFLICT (id) DO NOTHING",
        )
        .bind(&al_ids)
        .bind(&al_actors)
        .bind(&al_eids)
        .bind(&al_ts)
        .bind(SCALE_BATCH)
        .execute(&mut *tx)
        .await?;
    }

    tx.commit().await?;
    sync_identity_sequences(db).await?;
    analyze_current_schema(db).await?;
    tracing::info!("Scale fixtures seeded (users={n}, batch={SCALE_BATCH})");
    Ok(())
}

/// Seed the full development dataset (`core` + `edge` + `scenarios` + optional `scale`)
/// idempotently, align sequences, and refresh planner statistics (`ANALYZE`).
pub async fn seed_full(
    db: &PgPool,
    uploads_dir: Option<&Path>,
    scale: i64,
) -> anyhow::Result<SeedVerificationReport> {
    insert_reference_data(db).await?;
    ensure_demo_batches(db).await?;
    crate::perms::sync(db).await?;
    seed_core(db).await?;
    seed_edge_with_uploads(db, uploads_dir).await?;
    seed_scenarios_with_uploads(db, uploads_dir).await?;
    if scale > 0 {
        seed_scale(db, scale).await?;
    } else {
        sync_identity_sequences(db).await?;
        analyze_current_schema(db).await?;
    }
    seed_verify(db).await
}

/// Remove seeded fixtures (preserving canonical areas/groups/settings/starter guides and
/// any real non-seed user rows) in FK-safe order, then realign identity sequences.
pub async fn seed_reset(db: &PgPool, include_core: bool) -> anyhow::Result<()> {
    let mut batches: Vec<&str> = vec![EDGE_BATCH, SCENARIO_BATCH, SCALE_BATCH];
    if include_core {
        batches.push(DEMO_BATCH);
    }
    let min_uid = if include_core { 1i64 } else { 10_001 };
    let mut tx = db.begin().await?;
    sqlx::query("SET LOCAL statement_timeout = 0")
        .execute(&mut *tx)
        .await?;
    let target_uids: Vec<i64> = sqlx::query_scalar(
        "SELECT id FROM users WHERE demo_batch = ANY($1) OR (id BETWEEN $2 AND 91999 AND demo_batch IS NOT NULL)",
    )
    .bind(&batches)
    .bind(min_uid)
    .fetch_all(&mut *tx)
    .await?;

    enum BindMode {
        Both,
        BatchesOnly,
        UidsOnly,
        None,
    }
    let stmts: &[(BindMode, &str)] = &[
        (BindMode::BatchesOnly, "DELETE FROM passenger_locations WHERE ride_id IN (SELECT id FROM rides WHERE demo_batch = ANY($1))"),
        (BindMode::BatchesOnly, "DELETE FROM ride_change_drafts WHERE ride_id IN (SELECT id FROM rides WHERE demo_batch = ANY($1))"),
        (BindMode::Both, "DELETE FROM caregiver_passes WHERE ride_id IN (SELECT id FROM rides WHERE demo_batch = ANY($1)) OR created_by = ANY($2)"),
        (BindMode::Both, "DELETE FROM visitor_sessions WHERE pass_id IN (SELECT id FROM visitor_passes WHERE host_id = ANY($2) OR event_id IN (SELECT id FROM events WHERE demo_batch = ANY($1)))"),
        (BindMode::Both, "DELETE FROM visitor_passes WHERE host_id = ANY($2) OR event_id IN (SELECT id FROM events WHERE demo_batch = ANY($1))"),
        (BindMode::Both, "DELETE FROM ride_chat_reads WHERE user_id = ANY($2) OR trip_id IN (SELECT DISTINCT trip_id FROM rides WHERE demo_batch = ANY($1) AND trip_id IS NOT NULL)"),
        (BindMode::Both, "DELETE FROM ride_message_reactions WHERE user_id = ANY($2) OR message_id IN (SELECT id FROM ride_messages WHERE demo_batch = ANY($1))"),
        (BindMode::BatchesOnly, "DELETE FROM ride_messages WHERE demo_batch = ANY($1)"),
        (BindMode::BatchesOnly, "DELETE FROM settlement_revisions WHERE demo_batch = ANY($1)"),
        (BindMode::BatchesOnly, "DELETE FROM settlement_shares WHERE demo_batch = ANY($1)"),
        (BindMode::BatchesOnly, "DELETE FROM settlement_items WHERE demo_batch = ANY($1)"),
        (BindMode::BatchesOnly, "DELETE FROM settlements WHERE demo_batch = ANY($1)"),
        (BindMode::Both, "DELETE FROM notification_deliveries WHERE user_id = ANY($2) OR notification_id IN (SELECT id FROM notifications WHERE demo_batch = ANY($1))"),
        (BindMode::UidsOnly, "DELETE FROM mobile_push_tokens WHERE user_id = ANY($1)"),
        (BindMode::UidsOnly, "DELETE FROM push_subscriptions WHERE user_id = ANY($1)"),
        (BindMode::UidsOnly, "DELETE FROM user_notification_prefs WHERE user_id = ANY($1)"),
        (BindMode::Both, "DELETE FROM notifications WHERE demo_batch = ANY($1) OR user_id = ANY($2)"),
        (BindMode::BatchesOnly, "DELETE FROM help_replies WHERE demo_batch = ANY($1)"),
        (BindMode::BatchesOnly, "DELETE FROM help_tickets WHERE demo_batch = ANY($1)"),
        (BindMode::UidsOnly, "DELETE FROM guide_feedback WHERE user_id = ANY($1) OR guide_id >= 90001"),
        (BindMode::None, "DELETE FROM guide_workflows WHERE id >= 90001"),
        (BindMode::Both, "DELETE FROM entity_status_history WHERE (entity_type = 'ride' AND entity_id IN (SELECT id FROM rides WHERE demo_batch = ANY($1))) OR (entity_type = 'event' AND entity_id IN (SELECT id FROM events WHERE demo_batch = ANY($1))) OR (entity_type = 'reimbursement' AND entity_id IN (SELECT id FROM reimbursements WHERE demo_batch = ANY($1))) OR (entity_type = 'settlement' AND entity_id IN (SELECT id FROM settlements WHERE demo_batch = ANY($1))) OR changed_by = ANY($2)"),
        (BindMode::Both, "DELETE FROM reimbursements WHERE demo_batch = ANY($1) OR user_id = ANY($2)"),
        (BindMode::UidsOnly, "DELETE FROM payout_batches WHERE created_by = ANY($1) OR id >= 91001"),
        (BindMode::BatchesOnly, "DELETE FROM plan_visitors WHERE demo_batch = ANY($1) OR event_id IN (SELECT id FROM events WHERE demo_batch = ANY($1))"),
        (BindMode::BatchesOnly, "DELETE FROM event_plan_drafts WHERE event_id IN (SELECT id FROM events WHERE demo_batch = ANY($1))"),
        (BindMode::BatchesOnly, "DELETE FROM event_attribution_groups WHERE event_id IN (SELECT id FROM events WHERE demo_batch = ANY($1))"),
        (BindMode::BatchesOnly, "DELETE FROM event_groups WHERE demo_batch = ANY($1) OR event_id IN (SELECT id FROM events WHERE demo_batch = ANY($1))"),
        (BindMode::Both, "DELETE FROM event_signups WHERE demo_batch = ANY($1) OR user_id = ANY($2)"),
        (BindMode::Both, "DELETE FROM rides WHERE demo_batch = ANY($1) OR passenger_id = ANY($2) OR driver_id = ANY($2)"),
        (BindMode::None, "DELETE FROM trips WHERE NOT EXISTS (SELECT 1 FROM rides r WHERE r.trip_id = trips.id)"),
        (BindMode::Both, "DELETE FROM events WHERE demo_batch = ANY($1) OR created_by = ANY($2)"),
        (BindMode::BatchesOnly, "DELETE FROM area_photos WHERE demo_batch = ANY($1)"),
        (BindMode::Both, "DELETE FROM driver_locations WHERE demo_batch = ANY($1) OR driver_id = ANY($2)"),
        (BindMode::Both, "DELETE FROM driver_areas WHERE demo_batch = ANY($1) OR user_id = ANY($2)"),
        (BindMode::Both, "DELETE FROM vehicles WHERE demo_batch = ANY($1) OR user_id = ANY($2)"),
        (BindMode::None, "DELETE FROM code_items ci WHERE (ci.group_key, ci.code) IN (('event_kind','fellowship'),('event_kind','legacy_retreat'),('vehicle_type','mpv'),('ride_assistance','walker')) AND NOT EXISTS (SELECT 1 FROM events e WHERE ci.group_key = 'event_kind' AND e.kind = ci.code) AND NOT EXISTS (SELECT 1 FROM vehicles v WHERE ci.group_key = 'vehicle_type' AND v.vehicle_type = ci.code) AND NOT EXISTS (SELECT 1 FROM rides r WHERE ci.group_key = 'ride_assistance' AND r.assistance = ci.code)"),
        (BindMode::UidsOnly, "DELETE FROM passkey_resets WHERE user_id = ANY($1) OR requested_by = ANY($1) OR approved_by = ANY($1)"),
        (BindMode::UidsOnly, "DELETE FROM telegram_link_tokens WHERE user_id = ANY($1)"),
        (BindMode::UidsOnly, "DELETE FROM password_reset_tokens WHERE user_id = ANY($1)"),
        (BindMode::UidsOnly, "DELETE FROM family_requests WHERE user_id = ANY($1) OR family_id >= 91001"),
        (BindMode::Both, "DELETE FROM invites WHERE demo_batch = ANY($1) OR created_by = ANY($2)"),
        (BindMode::UidsOnly, "DELETE FROM family_members WHERE user_id = ANY($1) OR family_id >= 91001"),
        (BindMode::UidsOnly, "DELETE FROM families WHERE owner_id = ANY($1) OR id >= 91001"),
        (BindMode::None, "DELETE FROM recovery_requests WHERE id >= 91001"),
        (BindMode::UidsOnly, "DELETE FROM saved_places WHERE user_id = ANY($1)"),
        (BindMode::UidsOnly, "DELETE FROM recurring_ride_schedules WHERE user_id = ANY($1)"),
        (BindMode::UidsOnly, "DELETE FROM proxy_riders WHERE user_id = ANY($1) OR id >= 11001"),
        (BindMode::UidsOnly, "DELETE FROM user_badge_icons WHERE user_id = ANY($1)"),
        (BindMode::UidsOnly, "DELETE FROM oauth_accounts WHERE user_id = ANY($1)"),
        (BindMode::UidsOnly, "DELETE FROM biometric_credentials WHERE user_id = ANY($1)"),
        (BindMode::Both, "DELETE FROM passkeys WHERE demo_batch = ANY($1) OR user_id = ANY($2)"),
        (BindMode::UidsOnly, "DELETE FROM sessions WHERE user_id = ANY($1)"),
        (BindMode::BatchesOnly, "DELETE FROM announcement_groups WHERE announcement_id IN (SELECT id FROM announcements WHERE demo_batch = ANY($1))"),
        (BindMode::BatchesOnly, "DELETE FROM announcements WHERE demo_batch = ANY($1)"),
        (BindMode::Both, "DELETE FROM audit_logs WHERE demo_batch = ANY($1) OR actor_id = ANY($2)"),
        (BindMode::Both, "DELETE FROM group_members WHERE demo_batch = ANY($1) OR user_id = ANY($2)"),
        (BindMode::BatchesOnly, "DELETE FROM groups WHERE demo_batch = ANY($1) AND parent_id IS NOT NULL AND id > 4"),
        (BindMode::Both, "DELETE FROM files WHERE demo_batch = ANY($1) OR owner_id = ANY($2)"),
        (BindMode::UidsOnly, "DELETE FROM users WHERE id = ANY($1)"),
        (BindMode::None, "DELETE FROM role_permissions WHERE role_key = 'c_scen_usher'"),
        (BindMode::None, "DELETE FROM roles WHERE key = 'c_scen_usher'"),
    ];
    for (mode, sql) in stmts {
        let q = sqlx::query(sqlx::AssertSqlSafe(*sql));
        let q = match mode {
            BindMode::Both => q.bind(&batches).bind(&target_uids),
            BindMode::BatchesOnly => q.bind(&batches),
            BindMode::UidsOnly => q.bind(&target_uids),
            BindMode::None => q,
        };
        q.execute(&mut *tx).await?;
    }
    tx.commit().await?;
    sync_identity_sequences(db).await?;
    Ok(())
}
