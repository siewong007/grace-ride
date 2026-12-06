//! Migrations: one squashed `0001_init.sql`, re-frozen 2026-12-05 when it absorbed
//! the numbered files 0002–0007. Reference rows are `backend/seed.sql`.
//! Later changes are new numbered files again.
//! - A history whose version 1 is this file is kept; later files run once.
//! - A history from an older schema (its version 1 differs: the pre-November numbered
//!   files, the first frozen 0001, 0001–0005, or the 0001–0025 chain — including
//!   databases numbered by a sibling branch) is cleared and 0001 runs again over
//!   the existing tables, keeping every row.
//! - A later file edited after it ran, or one this build doesn't ship, stops start-up.
//!
//! Each upgrade test below undoes part of the schema on a seeded database, marks the
//! history as one of the older schemas, and connects again.

mod common;

use grace_ride::{connect_db, connect_db_with, state::DbConfig};
use sqlx::PgPool;

/// Make the history look like the five files from before the squash.
async fn mark_history_as_pre_squash(db: &PgPool) {
    sqlx::query("DELETE FROM _sqlx_migrations")
        .execute(db)
        .await
        .unwrap();
    for (version, description) in [
        (1, "init"),
        (2, "constraints_indexes"),
        (3, "trips"),
        (4, "member_roles"),
        (5, "json_columns"),
    ] {
        sqlx::query(
            "INSERT INTO _sqlx_migrations (version, description, success, checksum, execution_time)
             VALUES ($1, $2, true, $3, 0)",
        )
        .bind(version as i64)
        .bind(description)
        .bind(vec![version as u8; 48])
        .execute(db)
        .await
        .unwrap();
    }
}

/// Every migration this build ships, by version: a full replay must end with exactly these.
fn shipped_versions() -> Vec<i64> {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/migrations");
    let mut v: Vec<i64> = std::fs::read_dir(dir)
        .unwrap()
        .filter_map(|e| {
            let name = e.ok()?.file_name().into_string().ok()?;
            name.strip_suffix(".sql")?.split('_').next()?.parse().ok()
        })
        .collect();
    v.sort_unstable();
    v
}

async fn versions(db: &PgPool) -> Vec<i64> {
    sqlx::query_scalar("SELECT version FROM _sqlx_migrations ORDER BY version")
        .fetch_all(db)
        .await
        .unwrap()
}

#[tokio::test]
async fn an_older_history_replays_the_schema_without_losing_rows() {
    let url = common::fresh_db().await;
    let db = connect_db(&url).await.expect("schema");
    sqlx::query("INSERT INTO areas (name) VALUES ('历史区')")
        .execute(&db)
        .await
        .unwrap();
    mark_history_as_pre_squash(&db).await;
    // The pre-November numbered files went up to 0016.
    sqlx::query(
        "INSERT INTO _sqlx_migrations (version, description, success, checksum, execution_time)
         VALUES (16, 'help_claim_attach', true, $1, 0)",
    )
    .bind(vec![9u8; 8])
    .execute(&db)
    .await
    .unwrap();
    db.close().await;

    let db = connect_db(&url).await.expect("replay");
    assert_eq!(versions(&db).await, shipped_versions());
    let kept: Option<(String,)> = sqlx::query_as("SELECT name FROM areas WHERE name = '历史区'")
        .fetch_optional(&db)
        .await
        .unwrap();
    assert!(kept.is_some());
    let fares: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM area_fares")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(fares, 0);
    let settings: Vec<String> = sqlx::query_scalar("SELECT key FROM system_settings ORDER BY key")
        .fetch_all(&db)
        .await
        .unwrap();
    assert_eq!(
        settings,
        [
            "audit_retention_days",
            "chat_retention_days",
            "max_live_drivers",
            "seasonal_theme",
            "session_timeout_mins",
            "timezone"
        ]
    );
    let retired: Option<String> =
        sqlx::query_scalar("SELECT to_regclass(current_schema() || '.user_roles')::text")
            .fetch_one(&db)
            .await
            .unwrap();
    assert!(retired.is_none());
    db.close().await;

    // The next start keeps the new history as it is.
    let db = connect_db(&url).await.expect("second start");
    assert_eq!(versions(&db).await, shipped_versions());
}

/// A later file that was edited after it ran (or that this build doesn't ship) must
/// stop start-up rather than silently replay anything.
#[tokio::test]
async fn an_unknown_later_migration_stops_start_up() {
    let url = common::fresh_db().await;
    let db = connect_db(&url).await.expect("schema");
    sqlx::query(
        "INSERT INTO _sqlx_migrations (version, description, success, checksum, execution_time)
         VALUES (99, 'from a newer build', true, $1, 0)",
    )
    .bind(vec![99u8; 48])
    .execute(&db)
    .await
    .unwrap();
    db.close().await;

    let err = connect_db(&url).await.expect_err("diverged history");
    assert!(err.to_string().contains("0099"), "{err}");
}

/// An existing row that breaks a rule must not stop a deploy: the rule still guards
/// new rows, and is left unvalidated for someone to review.
#[tokio::test]
async fn an_old_bad_row_leaves_the_rule_unvalidated_instead_of_failing() {
    let url = common::fresh_db().await;
    let db = connect_db(&url).await.expect("schema");
    sqlx::query("ALTER TABLE groups DROP CONSTRAINT chk_groups_is_all")
        .execute(&db)
        .await
        .unwrap();
    sqlx::query("INSERT INTO groups (name, is_all) VALUES ('旧数据', 2)")
        .execute(&db)
        .await
        .unwrap();
    mark_history_as_pre_squash(&db).await;
    db.close().await;

    let db = connect_db(&url)
        .await
        .expect("a bad old row must not fail the migration");
    let validated: bool = sqlx::query_scalar(
        "SELECT convalidated FROM pg_constraint WHERE conname = 'chk_groups_is_all' AND conrelid = 'groups'::regclass",
    )
    .fetch_one(&db)
    .await
    .unwrap();
    assert!(!validated, "left for review");
    let bad = sqlx::query("INSERT INTO groups (name, is_all) VALUES ('新数据', 3)")
        .execute(&db)
        .await;
    assert!(bad.is_err(), "new rows are still checked");
}

/// `0001_init.sql` must not change: an edited file no longer matches the history on
/// existing databases. Put schema changes in a new numbered file.
#[test]
fn the_initial_schema_is_frozen() {
    use sha2::{Digest, Sha256};
    let sql = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/migrations/0001_init.sql"
    ))
    .unwrap();
    assert_eq!(
        hex::encode(Sha256::digest(&sql)),
        "9a082ec2d8dd9073133dc1bc90c2008ba9e84bef83e6cf7e913c0bf062bbafb7",
        "0001_init.sql changed; add a new migration file instead"
    );
}

/// `backend/seed.sql` seeds settings, Code Setup groups/items, typed setting
/// definitions, feature flags, workflow transitions, all 13 canonical areas
/// (only when empty), built-in groups, and starter guides idempotently without
/// recreating deleted areas.
#[tokio::test]
async fn reference_seed_is_idempotent_and_respects_deleted_areas() {
    let url = common::fresh_db().await;
    let db = connect_db(&url).await.expect("initial connect");

    let (
        areas,
        groups,
        guides,
        settings,
        code_groups,
        code_items,
        setting_defs,
        flags,
        transitions,
    ): (i64, i64, i64, i64, i64, i64, i64, i64, i64) = sqlx::query_as(
        "SELECT (SELECT COUNT(*) FROM areas),
                (SELECT COUNT(*) FROM groups),
                (SELECT COUNT(*) FROM guide_workflows),
                (SELECT COUNT(*) FROM system_settings),
                (SELECT COUNT(*) FROM code_groups),
                (SELECT COUNT(*) FROM code_items),
                (SELECT COUNT(*) FROM setting_definitions),
                (SELECT COUNT(*) FROM feature_flags),
                (SELECT COUNT(*) FROM workflow_transitions)",
    )
    .fetch_one(&db)
    .await
    .unwrap();
    assert_eq!(areas, 13);
    assert_eq!(groups, 4);
    assert_eq!(guides, 32);
    assert_eq!(settings, 6);
    assert_eq!(code_groups, 19);
    assert!(
        code_items >= 70,
        "expected >= 70 code_items, got {code_items}"
    );
    assert_eq!(setting_defs, 9);
    assert_eq!(flags, 6);
    assert!(transitions > 0, "expected seeded workflow_transitions");

    sqlx::query("DELETE FROM areas WHERE name = 'UT'")
        .execute(&db)
        .await
        .unwrap();
    db.close().await;

    let db = connect_db(&url).await.expect("reconnect");
    let ut_exists: bool =
        sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM areas WHERE name = 'UT')")
            .fetch_one(&db)
            .await
            .unwrap();
    assert!(
        !ut_exists,
        "deleted default area must not be recreated when areas is non-empty"
    );
}

/// Replaying 0001 over a database full of demo and edge-case rows validates every
/// rule against that data: none of them is left unvalidated.
#[tokio::test]
async fn every_rule_holds_for_existing_seeded_data() {
    let (_app, st) = common::setup().await;
    common::seed_edge(&st).await;
    // Undo every rule added after a table was created, as an older database lacks them.
    let added: Vec<(String, String)> = sqlx::query_as(
        "SELECT conrelid::regclass::text, conname FROM pg_constraint
         WHERE connamespace = current_schema()::regnamespace AND conname = ANY($1)",
    )
    .bind(LATER_RULES)
    .fetch_all(&st.db)
    .await
    .unwrap();
    assert_eq!(added.len(), LATER_RULES.len(), "0001 added every rule");
    for (table, name) in &added {
        sqlx::query(grace_ride::dyn_sql!(
            "ALTER TABLE {table} DROP CONSTRAINT {name}"
        ))
        .execute(&st.db)
        .await
        .unwrap();
    }
    mark_history_as_pre_squash(&st.db).await;
    let db = connect_db(&st.cfg.database_url).await.expect("upgrade");
    let unvalidated: Vec<String> = sqlx::query_scalar(
        "SELECT conname::text FROM pg_constraint
         WHERE connamespace = current_schema()::regnamespace AND NOT convalidated",
    )
    .fetch_all(&db)
    .await
    .unwrap();
    assert!(unvalidated.is_empty(), "seeded rows break {unvalidated:?}");
}

const LATER_RULES: &[&str] = &[
    "chk_users_status",
    "chk_users_email_lower",
    "chk_recovery_requests_status",
    "chk_invites_kind",
    "chk_invites_family",
    "chk_invites_group_ids",
    "chk_auth_challenges_kind",
    "chk_events_status",
    "chk_event_signups_status",
    "chk_event_signups_attended",
    "chk_event_signups_offer_seats",
    "chk_settlements_status",
    "chk_settlements_split_mode",
    "chk_settlement_items_amount",
    "chk_settlement_shares_status",
    "chk_visitor_passes_window",
    "chk_sessions_mfa_ok",
    "chk_areas_active",
    "chk_groups_is_all",
    "chk_groups_is_visitor",
    "chk_groups_not_own_parent",
    "chk_events_reminder_sent",
    "chk_event_signups_need_ride",
    "chk_event_signups_offer_drive",
    "chk_rides_needs_attention",
    "chk_rides_reminder_sent",
    "chk_rides_is_proxy",
    "chk_rides_delay_minutes",
    "chk_announcements_pinned",
    "chk_reimbursements_payee_verified",
    "chk_rides_pickup_at_format",
    "chk_events_starts_at_format",
    "chk_sessions_expires_at_format",
];

/// Trips on a database full of demo and edge-case chats: every trip in use gets a row,
/// both foreign keys hold, and rides given a trip later still work without app changes.
#[tokio::test]
async fn trips_link_rides_and_chats() {
    let (_app, st) = common::setup().await;
    common::seed_edge(&st).await;
    // Undo trips as if this database came from before they existed.
    for sql in [
        // Chat read receipts (0013) came after trips and hang off them.
        "DROP TABLE ride_chat_reads",
        "ALTER TABLE ride_messages DROP CONSTRAINT fk_ride_messages_trip",
        "ALTER TABLE rides DROP CONSTRAINT fk_rides_trip",
        "DROP TRIGGER trg_rides_ensure_trip ON rides",
        "DROP TABLE trips",
    ] {
        sqlx::query(sql).execute(&st.db).await.unwrap();
    }
    mark_history_as_pre_squash(&st.db).await;
    let chats: i64 = sqlx::query_scalar("SELECT COUNT(DISTINCT trip_id) FROM ride_messages")
        .fetch_one(&st.db)
        .await
        .unwrap();
    assert!(chats > 0, "the seed has chats to carry over");

    let db = connect_db(&st.cfg.database_url).await.expect("upgrade");
    let missing: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM (SELECT trip_id FROM rides WHERE trip_id IS NOT NULL
                               UNION SELECT trip_id FROM ride_messages) used
         WHERE NOT EXISTS (SELECT 1 FROM trips t WHERE t.id = used.trip_id)",
    )
    .fetch_one(&db)
    .await
    .unwrap();
    assert_eq!(missing, 0);

    // Setting a trip on a ride adds the trip; a message for an unknown trip is refused.
    let ride: i64 =
        sqlx::query_scalar("SELECT id FROM rides WHERE trip_id IS NULL ORDER BY id LIMIT 1")
            .fetch_one(&db)
            .await
            .unwrap();
    sqlx::query("UPDATE rides SET trip_id = 987654 WHERE id = $1")
        .bind(ride)
        .execute(&db)
        .await
        .unwrap();
    sqlx::query("INSERT INTO ride_messages (trip_id, body) VALUES (987654, 'hi')")
        .execute(&db)
        .await
        .expect("message on the new trip");
    let stray = sqlx::query("INSERT INTO ride_messages (trip_id, body) VALUES (987655, 'hi')")
        .execute(&db)
        .await;
    assert!(stray.is_err(), "no such trip");

    // Removing a trip takes its chat and unlinks its rides.
    sqlx::query("DELETE FROM trips WHERE id = 987654")
        .execute(&db)
        .await
        .unwrap();
    let (left, linked): (i64, Option<i64>) = sqlx::query_as(
        "SELECT (SELECT COUNT(*) FROM ride_messages WHERE trip_id = 987654),
                (SELECT trip_id FROM rides WHERE id = $1)",
    )
    .bind(ride)
    .fetch_one(&db)
    .await
    .unwrap();
    assert_eq!((left, linked), (0, None));
}

/// member_roles on a database full of demo and edge-case members: it matches each
/// member's listed roles, a name that is not a role grants nothing until the role is
/// created, and writes to users.roles (the seed, tests, start-up) keep it in step.
#[tokio::test]
async fn member_roles_follow_users_roles() {
    let (_app, st) = common::setup().await;
    common::seed_edge(&st).await;
    // Undo member_roles as if this database came from before it existed.
    for sql in [
        "DROP TRIGGER trg_roles_attach_members ON roles",
        "DROP TRIGGER trg_users_sync_member_roles ON users",
        "DROP TABLE member_roles",
    ] {
        sqlx::query(sql).execute(&st.db).await.unwrap();
    }
    mark_history_as_pre_squash(&st.db).await;
    sqlx::query("UPDATE users SET roles = 'driver, ghost_team' WHERE email = 'member@example.org'")
        .execute(&st.db)
        .await
        .unwrap();

    let db = connect_db(&st.cfg.database_url).await.expect("upgrade");
    common::assert_member_roles_in_step(&db).await;
    let held = |email: &'static str| {
        let db = db.clone();
        async move {
            sqlx::query_scalar::<_, String>(
                "SELECT mr.role_key FROM member_roles mr JOIN users u ON u.id = mr.user_id
                 WHERE u.email = $1 ORDER BY 1",
            )
            .bind(email)
            .fetch_all(&db)
            .await
            .unwrap()
        }
    };
    assert_eq!(held("member@example.org").await, ["driver"]);
    let admins: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM member_roles WHERE role_key = 'admin'")
            .fetch_one(&db)
            .await
            .unwrap();
    assert!(admins > 0, "seeded admins carried over");

    // The role is created later: the member who already listed it now holds it.
    sqlx::query("INSERT INTO roles (key, name) VALUES ('ghost_team', 'Ghost team')")
        .execute(&db)
        .await
        .unwrap();
    assert_eq!(held("member@example.org").await, ["driver", "ghost_team"]);

    // Taking a role off in users.roles takes it out of member_roles.
    sqlx::query("UPDATE users SET roles = 'ghost_team' WHERE email = 'member@example.org'")
        .execute(&db)
        .await
        .unwrap();
    assert_eq!(held("member@example.org").await, ["ghost_team"]);
    common::assert_member_roles_in_step(&db).await;
}

/// A seeded database whose JSON columns are still text: they become JSONB, valid JSON
/// keeps its shape, text that isn't JSON is kept as a JSON string, and the database
/// then refuses anything that isn't JSON.
#[tokio::test]
async fn json_columns_become_jsonb() {
    let (_app, st) = common::setup().await;
    common::seed_edge(&st).await;
    // Undo JSONB as if this database came from before it.
    for sql in [
        "ALTER TABLE invites DROP CONSTRAINT chk_invites_group_ids",
        "ALTER TABLE invites ALTER COLUMN group_ids DROP DEFAULT",
        "ALTER TABLE invites ALTER COLUMN group_ids TYPE text USING group_ids::text",
        "ALTER TABLE invites ALTER COLUMN group_ids SET DEFAULT '[]'",
        "DROP INDEX IF EXISTS idx_settlement_revisions_snapshot",
        "ALTER TABLE settlement_revisions ALTER COLUMN snapshot TYPE text USING snapshot::text",
        "UPDATE settlement_revisions SET snapshot = 'initial draft' WHERE id = 63001",
    ] {
        sqlx::query(sql).execute(&st.db).await.unwrap();
    }
    mark_history_as_pre_squash(&st.db).await;

    let db = connect_db(&st.cfg.database_url).await.expect("upgrade");
    let types: Vec<String> = sqlx::query_scalar(
        "SELECT data_type::text FROM information_schema.columns WHERE table_schema = current_schema()
         AND (table_name, column_name) IN (('settlement_revisions', 'snapshot'), ('invites', 'group_ids'))",
    )
    .fetch_all(&db)
    .await
    .unwrap();
    assert_eq!(types, ["jsonb", "jsonb"]);
    let (kept, parsed): (String, String) = sqlx::query_as(
        "SELECT (SELECT jsonb_typeof(snapshot) FROM settlement_revisions WHERE id = 63001),
                (SELECT snapshot->>'title' FROM settlement_revisions WHERE id = 43001)",
    )
    .fetch_one(&db)
    .await
    .unwrap();
    assert_eq!(
        (kept.as_str(), parsed.as_str()),
        ("string", "上周羽毛球费用")
    );
    let validated: bool = sqlx::query_scalar(
        "SELECT convalidated FROM pg_constraint WHERE conname = 'chk_invites_group_ids' AND conrelid = 'invites'::regclass",
    )
    .fetch_one(&db)
    .await
    .unwrap();
    assert!(validated);

    let bad = sqlx::query(
        "UPDATE settlement_revisions SET snapshot = 'not json'::text::jsonb WHERE id = 43001",
    )
    .execute(&db)
    .await;
    assert!(bad.is_err(), "not JSON");
    let bad = sqlx::query(
        "INSERT INTO invites (token, email, group_ids, created_by, expires_at)
         VALUES ('t-json', '', '{}', (SELECT MIN(id) FROM users), '2099-01-01T00:00:00')",
    )
    .execute(&db)
    .await;
    assert!(bad.is_err(), "groups are a list");
    sqlx::query(
        "INSERT INTO invites (token, email, created_by, expires_at)
         VALUES ('t-json', '', (SELECT MIN(id) FROM users), '2099-01-01T00:00:00')",
    )
    .execute(&db)
    .await
    .expect("the default is an empty list");
}

/// An older database whose time defaults named Asia/Kuala_Lumpur outright, and whose
/// emails were not all lowercase: replaying 0001 points the defaults at app_now() and
/// lowercases the emails (unless that would collide with another account).
#[tokio::test]
async fn older_defaults_and_mixed_case_emails_are_brought_in_line() {
    let url = common::fresh_db().await;
    let db = connect_db(&url).await.expect("schema");
    for sql in [
        "ALTER TABLE users DROP CONSTRAINT chk_users_email_lower",
        "ALTER TABLE areas ADD COLUMN created_at TEXT NOT NULL DEFAULT (to_char(NOW() AT TIME ZONE 'Asia/Kuala_Lumpur', 'YYYY-MM-DD\"T\"HH24:MI:SS'))",
        "INSERT INTO users (name, email, webauthn_uuid) VALUES ('甲', 'Alice@Example.org', 'u1'), ('乙', 'BOB@example.org', 'u2'), ('丙', 'bob@example.org', 'u3')",
    ] {
        sqlx::query(sql).execute(&db).await.unwrap();
    }
    mark_history_as_pre_squash(&db).await;
    db.close().await;

    let db = connect_db(&url).await.expect("upgrade");
    let default: String = sqlx::query_scalar(
        "SELECT column_default FROM information_schema.columns
         WHERE table_schema = current_schema() AND table_name = 'areas' AND column_name = 'created_at'",
    )
    .fetch_one(&db)
    .await
    .unwrap();
    assert_eq!(default, "app_now()");
    let emails: Vec<String> = sqlx::query_scalar("SELECT email FROM users ORDER BY webauthn_uuid")
        .fetch_all(&db)
        .await
        .unwrap();
    // BOB@ would collide with bob@, so it is left for someone to merge by hand.
    assert_eq!(
        emails,
        ["alice@example.org", "BOB@example.org", "bob@example.org"]
    );
    let validated: bool = sqlx::query_scalar(
        "SELECT convalidated FROM pg_constraint WHERE conname = 'chk_users_email_lower' AND conrelid = 'users'::regclass",
    )
    .fetch_one(&db)
    .await
    .unwrap();
    assert!(!validated, "the collision is left for review");
    let bad = sqlx::query(
        "INSERT INTO users (name, email, webauthn_uuid) VALUES ('丁', 'Dan@example.org', 'u4')",
    )
    .execute(&db)
    .await;
    assert!(bad.is_err(), "new emails must be lowercase");
}

/// APP_TIMEZONE decides the zone of every time the database writes by itself
/// (app_now() defaults) and the session zone the app's queries run in.
#[tokio::test]
async fn the_time_zone_follows_the_configuration() {
    let url = common::fresh_db().await;
    let cfg = DbConfig {
        timezone: chrono_tz::Pacific::Auckland,
        ..DbConfig::default()
    };
    let db = connect_db_with(&url, &cfg).await.expect("schema");
    let (stored, session, written): (String, String, String) = sqlx::query_as(
        "SELECT (SELECT value FROM system_settings WHERE key = 'timezone'),
                current_setting('TimeZone'),
                app_now()",
    )
    .fetch_one(&db)
    .await
    .unwrap();
    assert_eq!(stored, "Pacific/Auckland");
    assert_eq!(session, "Pacific/Auckland");
    let expected = chrono::Utc::now().with_timezone(&chrono_tz::Pacific::Auckland);
    let written = chrono::NaiveDateTime::parse_from_str(&written, "%Y-%m-%dT%H:%M:%S").unwrap();
    let drift = (expected.naive_local() - written).num_seconds().abs();
    assert!(drift < 60, "app_now() is Auckland time (off by {drift}s)");
    // LOCALTIMESTAMP agrees with app_now() in the app's sessions.
    let agree: bool = sqlx::query_scalar(
        "SELECT abs(extract(epoch FROM LOCALTIMESTAMP - app_now()::timestamp)) < 60",
    )
    .fetch_one(&db)
    .await
    .unwrap();
    assert!(agree);
    db.close().await;

    // Back to the default zone: the setting follows.
    let db = connect_db(&url).await.expect("restart");
    let stored: String =
        sqlx::query_scalar("SELECT value FROM system_settings WHERE key = 'timezone'")
            .fetch_one(&db)
            .await
            .unwrap();
    assert_eq!(stored, "Asia/Kuala_Lumpur");
}

/// Trigger functions carry their own search_path, so a data-only restore (which runs
/// with an empty search_path) still finds member_roles and trips.
#[tokio::test]
async fn trigger_functions_pin_their_search_path() {
    let url = common::fresh_db().await;
    let db = connect_db(&url).await.expect("schema");
    let unpinned: Vec<String> = sqlx::query_scalar(
        "SELECT proname::text FROM pg_proc
         WHERE pronamespace = current_schema()::regnamespace
           AND proname = ANY($1)
           AND NOT EXISTS (SELECT 1 FROM unnest(proconfig) c WHERE c LIKE 'search_path=%')",
    )
    .bind([
        "app_now",
        "listed_role_keys",
        "sync_member_roles",
        "users_sync_member_roles",
        "roles_attach_members",
        "rides_ensure_trip",
        "rides_rearm_reminder",
        "wf_guard_transition",
        "wf_record_status_history",
        "area_fares_sync_history",
        "refresh_trip_summary",
        "rides_sync_trip_summary",
        "notify_config_changed",
    ])
    .fetch_all(&db)
    .await
    .unwrap();
    assert!(unpinned.is_empty(), "{unpinned:?}");
    let schema: String = sqlx::query_scalar("SELECT current_schema()::text")
        .fetch_one(&db)
        .await
        .unwrap();
    let mut tx = db.begin().await.unwrap();
    sqlx::query("SET LOCAL search_path = ''")
        .execute(&mut *tx)
        .await
        .unwrap();
    // The insert fires roles_attach_members (member_roles, users) and app_now()
    // (system_settings), all named without a schema.
    sqlx::query(grace_ride::dyn_sql!(
        "INSERT INTO \"{schema}\".roles (key, name) VALUES ('restore_check', 'Restore check')"
    ))
    .execute(&mut *tx)
    .await
    .expect("trigger and default resolve their tables with an empty search_path");
    tx.rollback().await.unwrap();
}

/// Upgrading from an older pre-Code-Setup database (before `code_groups`, `code_items`,
/// `workflow_transitions`, `area_fare_history`, and `passkey_resets` existed) replays
/// `0001_init.sql`, populates reference rows via `backend/seed.sql`, and leaves zero
/// unvalidated composite foreign keys while preserving all existing rows.
#[tokio::test]
async fn upgrading_from_pre_code_setup_validates_composite_fks_via_seed_sql() {
    let (_app, st) = common::setup().await;
    common::seed_edge(&st).await;

    let expected_events: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM events")
        .fetch_one(&st.db)
        .await
        .unwrap();
    let expected_rides: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM rides")
        .fetch_one(&st.db)
        .await
        .unwrap();
    let expected_vehicles: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM vehicles")
        .fetch_one(&st.db)
        .await
        .unwrap();

    for sql in [
        "ALTER TABLE events DROP CONSTRAINT fk_events_kind_code",
        "ALTER TABLE rides DROP CONSTRAINT fk_rides_assistance_code",
        "ALTER TABLE vehicles DROP CONSTRAINT fk_vehicles_type_code",
        "ALTER TABLE reimbursements DROP CONSTRAINT fk_reimbursements_trip_type_code",
        "DROP TABLE setting_definitions",
        "DROP TABLE feature_flags",
        "DROP TABLE code_items",
        "DROP TABLE code_groups",
        "DROP TABLE workflow_transitions",
        "DROP TABLE entity_status_history",
        "DROP TABLE area_fare_history",
        "DROP TABLE passkey_resets",
    ] {
        sqlx::query(sql).execute(&st.db).await.unwrap();
    }
    mark_history_as_pre_squash(&st.db).await;

    let db = connect_db(&st.cfg.database_url).await.expect("upgrade");
    assert_eq!(versions(&db).await, shipped_versions());

    let unvalidated: Vec<String> = sqlx::query_scalar(
        "SELECT conname::text FROM pg_constraint
         WHERE connamespace = current_schema()::regnamespace AND NOT convalidated",
    )
    .fetch_all(&db)
    .await
    .unwrap();
    assert!(
        unvalidated.is_empty(),
        "unvalidated constraints: {unvalidated:?}"
    );

    let (code_groups, transitions, events_after, rides_after, vehicles_after): (
        i64,
        i64,
        i64,
        i64,
        i64,
    ) = sqlx::query_as(
        "SELECT (SELECT COUNT(*) FROM code_groups),
                (SELECT COUNT(*) FROM workflow_transitions),
                (SELECT COUNT(*) FROM events),
                (SELECT COUNT(*) FROM rides),
                (SELECT COUNT(*) FROM vehicles)",
    )
    .fetch_one(&db)
    .await
    .unwrap();
    assert_eq!(code_groups, 19);
    assert!(transitions > 0);
    assert_eq!(events_after, expected_events);
    assert_eq!(rides_after, expected_rides);
    assert_eq!(vehicles_after, expected_vehicles);
}
