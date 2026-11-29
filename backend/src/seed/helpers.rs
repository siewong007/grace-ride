use chrono::{Datelike, Duration, NaiveDate, Weekday};
use rand::rngs::StdRng;
use rand::seq::{IndexedRandom, SliceRandom};
use rand::{RngExt as _, SeedableRng};
use serde_json::json;
use sqlx::PgPool;
use std::collections::HashSet;
use uuid::Uuid;

use super::{DEMO_BATCH, EDGE_BATCH, SCALE_BATCH, SCENARIO_BATCH, SIMULATED_TOTP_SECRET};
use crate::util::now;

const PRNG_SEED: u64 = 0x6772_6163_655f_7365;
pub(super) const GENERATED_MEMBER_ID_BASE: i64 = 10001;
pub(super) const GENERATED_EVENT_ID_BASE: i64 = 1001;
pub(super) const SCENARIO_ID_BASE: i64 = 91_001;
pub(super) const SCENARIO_EVENT_ID_BASE: i64 = 9101;
pub(super) const SCALE_ENTITY_ID_BASE: i64 = 200_001;

pub(super) const GIVEN_NAMES: &[&str] = &[
    "Ah Mei",
    "Demo",
    "Grace",
    "Kumar",
    "Rahman",
    "Siti",
    "Wei",
    "Ling",
    "Sample",
    "Fictional",
    "PJ",
    "Ride",
    "Member",
    "Volunteer",
    "Trial",
    "Demo Ana",
    "Grace Ridzuan",
    "Daniel Sample",
];

pub(super) const FAMILY_NAMES: &[&str] = &[
    "Tan",
    "Lim",
    "Member",
    "Rider",
    "Driver",
    "Kumar",
    "Rahman",
    "Ali",
    "Demo",
    "Sample",
    "Test",
    "Fictional",
    "Raja",
    "Nair",
];

pub(super) const ADDRESSES: &[&str] = &[
    "12 Jalan Demo, SS2/24, 47400 Petaling Jaya (SS2)",
    "No 45, Jalan PJ Selamat 1, 八打灵再也 PJ",
    "Lot 123, Jalan Kelana Jaya 1, Kelana Jaya",
    "No 88, Jalan SS2/72, SS2",
    "9 Jalan SS15/4, Subang Jaya (梳邦再也)",
    "Taman Demo, Jalan SS2/38, SS2",
    "No 201, Jalan SS2/102, SS2",
    "Pangsiran Demo, Kelana Jaya",
    "4 Jalan SS2/80, SS2",
    "No 15, Jalan PJ Selamat 3, 八打灵再也 PJ",
    "18 Jalan Demo Utara, Kelana Jaya",
    "No 77, Jalan SS2/55, SS2",
];

pub(super) const VEHICLE_MODELS: &[&str] = &[
    "Perodua Myvi",
    "Honda City",
    "Toyota Vios",
    "Mazda 3",
    "Proton X50",
    "Nissan Almera",
    "Perodua Axia",
    "Toyota Innova",
];

pub(super) const VEHICLE_COLORS: &[&str] = &["白色", "银色", "灰色", "蓝色", "红色", "黑色"];
const VEHICLE_PLATE_PREFIXES: &[&str] = &["W", "B", "V", "F", "S"];

pub(super) const DESTINATIONS: &[&str] = &[
    "PJ State CMC 教会",
    "社区中心礼堂",
    "诊所入口",
    "PJ 室内羽球馆",
    "图书馆入口",
    "宵夜团契",
    "Sunway Pyramid 保龄球馆",
    "Putrajaya 湖畔",
    "Taman Jaya 公园入口",
    "北门入口",
];

/// Minimal valid 1x1 transparent PNG so file download routes have real disk payloads.
pub(super) const MINIMAL_PNG: &[u8] = &[
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4,
    0x89, 0x00, 0x00, 0x00, 0x0A, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0x00, 0x01, 0x00, 0x00,
    0x05, 0x00, 0x01, 0x0D, 0x0A, 0x2D, 0xB4, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE,
    0x42, 0x60, 0x82,
];

pub(super) fn kl(dt: NaiveDate, h: i32, m: i32) -> String {
    format!("{}T{:02}:{:02}", dt, h, m)
}

pub(super) fn next_weekday(start: NaiveDate, wd: Weekday) -> NaiveDate {
    let mut d = start + Duration::days(1);
    while d.weekday() != wd {
        d += Duration::days(1);
    }
    d
}

pub(super) struct Rng {
    inner: StdRng,
}

impl Rng {
    pub(super) fn new() -> Self {
        Self {
            inner: StdRng::seed_from_u64(PRNG_SEED),
        }
    }
    pub(super) fn pick<T: Clone>(&mut self, vals: &[T]) -> T {
        vals.choose(&mut self.inner).unwrap().clone()
    }
    pub(super) fn bool(&mut self, p: f64) -> bool {
        self.inner.random_bool(p)
    }
    pub(super) fn range(&mut self, lo: i64, hi: i64) -> i64 {
        self.inner.random_range(lo..hi)
    }
    pub(super) fn shuffle<T>(&mut self, vals: &mut [T]) {
        vals.shuffle(&mut self.inner);
    }
    pub(super) fn unique_plate(&mut self, used: &mut HashSet<String>) -> String {
        loop {
            let letters: String = (&mut self.inner)
                .sample_iter(&rand::distr::Alphanumeric)
                .take(3)
                .map(char::from)
                .collect();
            let plate = format!(
                "{} {} {}",
                self.pick(VEHICLE_PLATE_PREFIXES),
                letters,
                self.range(1000, 9999)
            );
            if used.insert(plate.clone()) {
                return plate;
            }
        }
    }
}

pub(super) fn stable_uuid(id: i64) -> String {
    Uuid::from_u128(0x67_72_61_63_65_5f_64_65_6d_6f_00_00_00_00 + id as u128).to_string()
}

pub(super) async fn ensure_demo_batches(db: &PgPool) -> anyhow::Result<()> {
    for (batch, scale, note) in [
        (DEMO_BATCH, "core", "Core demo fixtures"),
        (EDGE_BATCH, "core", "Edge / scale fixtures"),
        (
            SCENARIO_BATCH,
            "full",
            "Comprehensive feature scenario fixtures",
        ),
        (SCALE_BATCH, "scale", "Synthetic scale fixtures"),
    ] {
        sqlx::query(
            "INSERT INTO demo_batches (batch, scale, note) VALUES ($1, $2, $3) ON CONFLICT (batch) DO NOTHING",
        )
        .bind(batch)
        .bind(scale)
        .bind(note)
        .execute(db)
        .await?;
    }
    Ok(())
}

/// Seed one `users` row and optional TOTP/passkey simulation; returns id.
#[allow(clippy::too_many_arguments)]
pub(super) async fn insert_member(
    db: &PgPool,
    _rng: &mut Rng,
    id: i64,
    name: &str,
    email: &str,
    phone: &str,
    roles: &str,
    status: &str,
    batch: &str,
    pw: &str,
    totp: bool,
    passkey: bool,
) -> i64 {
    let active = status == "active";
    let password_hash = if active { Some(pw.to_string()) } else { None };
    let terms_at = if active { Some(now()) } else { None };
    let terms_v = if active {
        crate::routes::auth::TERMS_VERSION
    } else {
        1
    };
    let (id,): (i64,) = sqlx::query_as::<_, (i64,)>(
        "INSERT INTO users (id, name, email, phone, roles, status, password_hash, webauthn_uuid, totp_secret, totp_enabled, demo_batch, created_at, terms_accepted_at, terms_version)
         VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14)
         ON CONFLICT (id) DO UPDATE SET
             name=EXCLUDED.name, email=EXCLUDED.email, phone=EXCLUDED.phone,
             roles=EXCLUDED.roles, status=EXCLUDED.status, demo_batch=EXCLUDED.demo_batch
         RETURNING id",
    )
    .bind(id)
    .bind(name)
    .bind(email)
    .bind(phone)
    .bind(roles)
    .bind(status)
    .bind(password_hash)
    .bind(stable_uuid(id))
    .bind(Option::<String>::None)
    .bind(0i64)
    .bind(batch)
    .bind(now())
    .bind(terms_at)
    .bind(terms_v)
    .fetch_one(db)
    .await
    .unwrap();
    if totp {
        sqlx::query("UPDATE users SET totp_secret=$1, totp_enabled=1 WHERE id=$2")
            .bind(SIMULATED_TOTP_SECRET)
            .bind(id)
            .execute(db)
            .await
            .unwrap();
    }
    if passkey {
        sqlx::query("INSERT INTO passkeys (id, user_id, cred_id, passkey, label, demo_batch, created_at) VALUES ($1,$2,$3,$4,$5,$6,$7) ON CONFLICT (id) DO NOTHING")
            .bind(id)
            .bind(id)
            .bind(format!("sim-cred-{id:05}"))
            .bind(json!({"demo": true, "note": "SIMULATED passkey record - not a real credential", "id": id}).to_string())
            .bind(format!("SIMULATED - device {id}"))
            .bind(batch)
            .bind(now())
            .execute(db)
            .await
            .unwrap();
    }
    id
}

/// Align every IDENTITY / serial sequence in the active schema with `MAX(col)` after
/// seed inserts with explicit IDs.
pub async fn sync_identity_sequences(db: &PgPool) -> anyhow::Result<()> {
    let seq_cols: Vec<(String, String, String)> = sqlx::query_as(
        "SELECT table_schema, table_name, column_name
         FROM information_schema.columns
         WHERE table_schema = current_schema()
           AND (is_identity = 'YES' OR column_default LIKE 'nextval%')
         ORDER BY table_name, ordinal_position",
    )
    .fetch_all(db)
    .await?;
    for (schema, table, col) in seq_cols {
        let fq_table = format!(
            "\"{}\".\"{}\"",
            schema.replace('"', "\"\""),
            table.replace('"', "\"\"")
        );
        let q_col = format!("\"{}\"", col.replace('"', "\"\""));
        let sql = format!(
            "SELECT setval(
                 pg_get_serial_sequence(format('%I.%I', $1, $2), $3),
                 COALESCE((SELECT MAX({q_col}) FROM {fq_table}), 1),
                 (SELECT MAX({q_col}) FROM {fq_table}) IS NOT NULL
             )"
        );
        sqlx::query(sqlx::AssertSqlSafe(&*sql))
            .bind(&schema)
            .bind(&table)
            .bind(&col)
            .execute(db)
            .await?;
    }
    Ok(())
}

/// Refresh PostgreSQL planner statistics for tables in `current_schema()` only.
/// Avoids bare `ANALYZE`, which scans every schema owned by the role across the
/// entire database and can time out or contend on sibling test schemas.
pub async fn analyze_current_schema(db: &PgPool) -> anyhow::Result<()> {
    let tables: Vec<(String, String)> = sqlx::query_as(
        "SELECT schemaname, tablename
         FROM pg_tables
         WHERE schemaname = current_schema()
         ORDER BY tablename",
    )
    .fetch_all(db)
    .await?;
    if tables.is_empty() {
        return Ok(());
    }
    let list = tables
        .iter()
        .map(|(s, t)| {
            format!(
                "\"{}\".\"{}\"",
                s.replace('"', "\"\""),
                t.replace('"', "\"\"")
            )
        })
        .collect::<Vec<_>>()
        .join(", ");
    let sql = format!("ANALYZE {list}");
    let mut tx = db.begin().await?;
    sqlx::query("SET LOCAL statement_timeout = 0")
        .execute(&mut *tx)
        .await?;
    sqlx::query(sqlx::AssertSqlSafe(&*sql))
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(())
}
