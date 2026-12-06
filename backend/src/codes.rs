//! Cached master Code Setup registry, typed setting definitions, and feature flags.
//!
//! Backed by `code_groups`, `code_items`, `setting_definitions`, and `feature_flags`.
//! Invalidated immediately on admin mutations and asynchronously via PostgreSQL
//! `LISTEN gr_config_changed` (`pg_listener.rs`).

use std::{
    collections::{BTreeMap, HashMap, HashSet},
    sync::atomic::{AtomicU64, Ordering},
    sync::Arc,
};

use serde::Serialize;
use serde_json::Value;
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use tokio::sync::RwLock;

#[derive(Clone, Debug, Serialize)]
pub struct CodeGroupDto {
    pub group_key: String,
    pub name_en: String,
    pub name_zh: String,
    pub name_ms: String,
    pub description_en: String,
    pub description_zh: String,
    pub is_system: bool,
    pub allow_custom: bool,
    pub allow_deactivate: bool,
    pub meta_schema: Value,
    pub updated_at: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct CodeItemDto {
    pub group_key: String,
    pub code: String,
    pub label_en: String,
    pub label_zh: String,
    pub label_ms: String,
    pub description_en: String,
    pub description_zh: String,
    pub icon: String,
    pub color_token: String,
    pub sort_order: i32,
    pub is_default: bool,
    pub is_active: bool,
    pub is_system: bool,
    pub parent_code: Option<String>,
    pub metadata: Value,
    pub effective_from: Option<String>,
    pub effective_to: Option<String>,
    pub updated_at: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct SettingDefinitionDto {
    pub key: String,
    pub category: String,
    pub value_type: String,
    pub code_group: Option<String>,
    pub default_value: String,
    pub min_val: Option<i64>,
    pub max_val: Option<i64>,
    pub is_public: bool,
    pub label_en: String,
    pub label_zh: String,
    pub description_en: String,
    pub description_zh: String,
    pub sort_order: i32,
}

#[derive(Clone, Debug, Serialize)]
pub struct FeatureFlagDto {
    pub flag_key: String,
    pub enabled: bool,
    pub label_en: String,
    pub label_zh: String,
    pub description_en: String,
    pub description_zh: String,
    pub rollout_group_ids: Vec<i64>,
    pub updated_at: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct CodesSnapshot {
    pub version: u64,
    pub etag: String,
    pub groups: Vec<CodeGroupDto>,
    pub items: BTreeMap<String, Vec<CodeItemDto>>,
}

#[derive(Clone, Debug)]
struct CodesCache {
    snapshot: Arc<CodesSnapshot>,
    active_set: HashSet<(String, String)>,
    active_by_group: HashMap<String, Vec<String>>,
    setting_defs: Vec<SettingDefinitionDto>,
    flags: Vec<FeatureFlagDto>,
    flag_map: HashMap<String, FeatureFlagDto>,
    seasonal_theme: String,
}

pub struct CodeRegistry {
    version: AtomicU64,
    inner: RwLock<CodesCache>,
}

impl CodeRegistry {
    pub async fn load(db: &PgPool) -> anyhow::Result<Self> {
        let cache = fetch_cache(db, 1).await?;
        Ok(Self {
            version: AtomicU64::new(1),
            inner: RwLock::new(cache),
        })
    }

    pub async fn reload(&self, db: &PgPool) -> anyhow::Result<(u64, String)> {
        let next_ver = self.version.fetch_add(1, Ordering::Relaxed) + 1;
        let cache = fetch_cache(db, next_ver).await?;
        let etag = cache.snapshot.etag.clone();
        let mut guard = self.inner.write().await;
        *guard = cache;
        Ok((next_ver, etag))
    }

    pub async fn snapshot(&self) -> Arc<CodesSnapshot> {
        self.inner.read().await.snapshot.clone()
    }

    pub async fn etag(&self) -> String {
        self.inner.read().await.snapshot.etag.clone()
    }

    pub async fn is_active_code(&self, group: &str, code: &str) -> bool {
        let guard = self.inner.read().await;
        guard
            .active_set
            .contains(&(group.to_string(), code.to_string()))
    }

    pub async fn active_codes(&self, group: &str) -> Vec<String> {
        let guard = self.inner.read().await;
        guard
            .active_by_group
            .get(group)
            .cloned()
            .unwrap_or_default()
    }

    pub async fn setting_definitions(&self) -> Vec<SettingDefinitionDto> {
        self.inner.read().await.setting_defs.clone()
    }

    pub async fn feature_flags(&self) -> Vec<FeatureFlagDto> {
        self.inner.read().await.flags.clone()
    }

    pub async fn is_feature_enabled(&self, flag_key: &str, user_group_ids: &[i64]) -> bool {
        let guard = self.inner.read().await;
        match guard.flag_map.get(flag_key) {
            Some(f) => flag_matches(f, user_group_ids),
            None => true,
        }
    }

    pub async fn resolved_features(&self, user_group_ids: &[i64]) -> BTreeMap<String, bool> {
        let guard = self.inner.read().await;
        guard
            .flags
            .iter()
            .map(|f| (f.flag_key.clone(), flag_matches(f, user_group_ids)))
            .collect()
    }

    pub async fn seasonal_theme(&self) -> String {
        self.inner.read().await.seasonal_theme.clone()
    }

    pub async fn set_seasonal_theme(&self, theme: String) {
        let mut guard = self.inner.write().await;
        guard.seasonal_theme = theme;
    }
}

fn flag_matches(flag: &FeatureFlagDto, user_group_ids: &[i64]) -> bool {
    if !flag.enabled {
        return false;
    }
    if flag.rollout_group_ids.is_empty() {
        return true;
    }
    user_group_ids
        .iter()
        .any(|gid| flag.rollout_group_ids.contains(gid))
}

async fn fetch_cache(db: &PgPool, version: u64) -> anyhow::Result<CodesCache> {
    let groups_fut = sqlx::query!(
        r#"SELECT group_key, name_en, name_zh, name_ms, description_en, description_zh,
                  is_system, allow_custom, allow_deactivate,
                  meta_schema::text AS "meta_schema!", updated_at
           FROM code_groups
           ORDER BY is_system ASC, group_key ASC"#
    )
    .fetch_all(db);

    let items_fut = sqlx::query!(
        r#"SELECT group_key, code, label_en, label_zh, label_ms,
                  description_en, description_zh, icon, color_token,
                  sort_order, is_default, is_active, is_system,
                  parent_code, metadata::text AS "metadata!",
                  effective_from, effective_to, updated_at
           FROM code_items
           WHERE is_active = TRUE
           ORDER BY group_key ASC, sort_order ASC, code ASC"#
    )
    .fetch_all(db);

    let defs_fut = sqlx::query!(
        r#"SELECT key, category, value_type, code_group, default_value,
                  min_val, max_val, is_public, label_en, label_zh,
                  description_en, description_zh, sort_order
           FROM setting_definitions
           ORDER BY sort_order ASC, key ASC"#
    )
    .fetch_all(db);

    let flags_fut = sqlx::query!(
        r#"SELECT flag_key, enabled, label_en, label_zh, description_en, description_zh,
                  rollout_group_ids::text AS "rollout_group_ids!", updated_at
           FROM feature_flags
           ORDER BY flag_key ASC"#
    )
    .fetch_all(db);

    let theme_fut = sqlx::query_scalar::<_, String>(
        "SELECT value FROM system_settings WHERE key = 'seasonal_theme'",
    )
    .fetch_optional(db);

    let (group_rows, item_rows, def_rows, flag_rows, stored_theme) =
        tokio::try_join!(groups_fut, items_fut, defs_fut, flags_fut, theme_fut)?;

    let groups: Vec<CodeGroupDto> = group_rows
        .into_iter()
        .map(|r| CodeGroupDto {
            group_key: r.group_key,
            name_en: r.name_en,
            name_zh: r.name_zh,
            name_ms: r.name_ms,
            description_en: r.description_en,
            description_zh: r.description_zh,
            is_system: r.is_system,
            allow_custom: r.allow_custom,
            allow_deactivate: r.allow_deactivate,
            meta_schema: serde_json::from_str(&r.meta_schema)
                .unwrap_or_else(|_| Value::Object(Default::default())),
            updated_at: r.updated_at,
        })
        .collect();

    let mut items: BTreeMap<String, Vec<CodeItemDto>> = BTreeMap::new();
    let mut active_set: HashSet<(String, String)> = HashSet::new();
    let mut active_by_group: HashMap<String, Vec<String>> = HashMap::new();

    for r in item_rows {
        active_set.insert((r.group_key.clone(), r.code.clone()));
        active_by_group
            .entry(r.group_key.clone())
            .or_default()
            .push(r.code.clone());
        let dto = CodeItemDto {
            group_key: r.group_key.clone(),
            code: r.code,
            label_en: r.label_en,
            label_zh: r.label_zh,
            label_ms: r.label_ms,
            description_en: r.description_en,
            description_zh: r.description_zh,
            icon: r.icon,
            color_token: r.color_token,
            sort_order: r.sort_order,
            is_default: r.is_default,
            is_active: r.is_active,
            is_system: r.is_system,
            parent_code: r.parent_code,
            metadata: serde_json::from_str(&r.metadata)
                .unwrap_or_else(|_| Value::Object(Default::default())),
            effective_from: r.effective_from,
            effective_to: r.effective_to,
            updated_at: r.updated_at,
        };
        items.entry(r.group_key).or_default().push(dto);
    }

    let setting_defs: Vec<SettingDefinitionDto> = def_rows
        .into_iter()
        .map(|r| SettingDefinitionDto {
            key: r.key,
            category: r.category,
            value_type: r.value_type,
            code_group: r.code_group,
            default_value: r.default_value,
            min_val: r.min_val,
            max_val: r.max_val,
            is_public: r.is_public,
            label_en: r.label_en,
            label_zh: r.label_zh,
            description_en: r.description_en,
            description_zh: r.description_zh,
            sort_order: r.sort_order,
        })
        .collect();

    let mut flags = Vec::with_capacity(flag_rows.len());
    let mut flag_map = HashMap::with_capacity(flag_rows.len());
    for r in flag_rows {
        let rollout_group_ids: Vec<i64> =
            serde_json::from_str(&r.rollout_group_ids).unwrap_or_default();
        let dto = FeatureFlagDto {
            flag_key: r.flag_key.clone(),
            enabled: r.enabled,
            label_en: r.label_en,
            label_zh: r.label_zh,
            description_en: r.description_en,
            description_zh: r.description_zh,
            rollout_group_ids,
            updated_at: r.updated_at,
        };
        flag_map.insert(r.flag_key, dto.clone());
        flags.push(dto);
    }

    let raw_theme = stored_theme
        .as_deref()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    let seasonal_theme = if raw_theme.is_empty() {
        "normal".to_string()
    } else if matches!(
        raw_theme.as_str(),
        "normal" | "christmas" | "hari_raya" | "chinese_new_year" | "deepavali"
    ) || active_set.contains(&("seasonal_theme".to_string(), raw_theme.clone()))
    {
        raw_theme
    } else {
        "normal".to_string()
    };

    let payload = serde_json::to_vec(&(&groups, &items, &setting_defs, &flags)).unwrap_or_default();
    let etag = format!("\"{}\"", &hex::encode(Sha256::digest(&payload))[..16]);

    let snapshot = Arc::new(CodesSnapshot {
        version,
        etag,
        groups,
        items,
    });

    Ok(CodesCache {
        snapshot,
        active_set,
        active_by_group,
        setting_defs,
        flags,
        flag_map,
        seasonal_theme,
    })
}
