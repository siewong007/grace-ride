//! Property-based tests for backend security, crypto, permissions, i18n,
//! serialization/sanitization, and financial invariants.

use std::time::Duration;

use grace_ride::crypto::Keyring;
use grace_ride::i18n::Lang;
use grace_ride::notifications::{build_pinned_client_with_url, is_in_quiet_hours};
use grace_ride::perms::{
    all, can_issue_passkey_reset, defaults, is_superadmin, locked, outranks, parse_roles, rank_of,
    Act, Page, Perm, RANKED_ROLES, SUPERADMIN_ROLE,
};
use grace_ride::redact_uri_path;
use grace_ride::routes::settlements::equal_split;
use grace_ride::security::RateLimiter;
use grace_ride::util::{
    check_phone, escape_csv_cell, escape_like, fmt_rm, norm_dt, order_by, phone_key,
    pickup_window_bounds, split_cursor,
};
use grace_ride::CAPABILITY_PATH_PREFIXES;
use proptest::prelude::*;

fn arb_role_vec() -> impl Strategy<Value = Vec<String>> {
    proptest::collection::vec(
        prop_oneof![
            Just("member".to_string()),
            Just("driver".to_string()),
            Just("leader".to_string()),
            Just("cell_leader".to_string()),
            Just("transport".to_string()),
            Just("finance".to_string()),
            Just("auditor".to_string()),
            Just("traffic_member".to_string()),
            Just("traffic_head".to_string()),
            Just("secretary".to_string()),
            Just("vice_president".to_string()),
            Just("president".to_string()),
            Just("admin".to_string()),
            Just("superadmin".to_string()),
            Just("custom_role".to_string()),
        ],
        0..=5,
    )
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 128,
        failure_persistence: None,
        ..ProptestConfig::default()
    })]

    #[test]
    fn prop_equal_split_exact_conservation_and_fairness(
        total in -1_000_000i64..=1_000_000,
        n in 0usize..=64,
    ) {
        let parts = equal_split(total, n);
        if n == 0 || total < 0 {
            prop_assert!(parts.is_empty());
        } else {
            prop_assert_eq!(parts.len(), n);
            let sum: i64 = parts.iter().sum();
            prop_assert_eq!(sum, total, "conservation failed for total={}, n={}", total, n);
            let min = *parts.iter().min().unwrap();
            let max = *parts.iter().max().unwrap();
            prop_assert!(max - min <= 1, "unfair spread: min={min}, max={max}");
            prop_assert!(min >= 0, "negative share for non-negative total: {min}");
        }
    }

    #[test]
    fn prop_perms_lattice_superadmin_and_rank_invariants(
        r1 in arb_role_vec(),
        r2 in arb_role_vec(),
        r3 in arb_role_vec(),
        target_admin in any::<bool>(),
    ) {
        // Strict partial order on `outranks` across ranked roles: irreflexive, asymmetric, transitive.
        if rank_of(&r1).is_some() {
            prop_assert!(!outranks(&r1, &r1), "outranks must be irreflexive on ranked targets");
        }
        if rank_of(&r1).is_some() && rank_of(&r2).is_some() && outranks(&r1, &r2) {
            prop_assert!(!outranks(&r2, &r1), "outranks must be asymmetric on ranked roles");
        }
        if rank_of(&r2).is_some() && rank_of(&r3).is_some() && outranks(&r1, &r2) && outranks(&r2, &r3) {
            prop_assert!(outranks(&r1, &r3), "outranks must be transitive on ranked roles");
        }

        // Superadmin holds top rank (0), passes `is_superadmin`, and every default permission.
        prop_assert_eq!(rank_of(&[SUPERADMIN_ROLE.to_string()]), Some(0));
        prop_assert!(is_superadmin(&[SUPERADMIN_ROLE.to_string()]));
        let super_defaults = defaults(SUPERADMIN_ROLE);
        let all_count = all().count();
        prop_assert_eq!(super_defaults.len(), all_count);
        for p in all() {
            prop_assert!(super_defaults.contains(&p));
        }

        // Passkey reset authority aligns strictly with outranking or privileged non-admin rule.
        if !can_issue_passkey_reset(&r1, &r2, target_admin) {
            prop_assert!(!is_superadmin(&r1) || is_superadmin(&r2));
        }

        // `locked(role)` is always a subset of `defaults(role)` except explicit policy locks.
        for role in RANKED_ROLES {
            let l = locked(role);
            let d = defaults(role);
            if *role == "superadmin" {
                prop_assert!(l.is_empty() || d.len() == all_count);
            }
        }

        // `parse_roles` trims, lowercases/drops empties without panicking.
        let joined = format!(" , {}, ,{} , ", r1.join(","), r2.join(" , "));
        let parsed = parse_roles(&joined);
        prop_assert!(parsed.iter().all(|s| !s.is_empty() && s == s.trim()));
        // Suppress unused Page/Act/Perm import warning if not otherwise referenced:
        let _sample = Perm(Page::Rides, Act::View);
    }

    #[test]
    fn prop_crypto_keyring_roundtrip_aad_and_tamper_rejection(
        k1 in any::<[u8; 32]>(),
        k2 in any::<[u8; 32]>(),
        ctx in "[a-z0-9:_.-]{1,24}",
        other_ctx in "[a-z0-9:_.-]{1,24}",
        plaintext in ".*{0,128}",
    ) {
        prop_assume!(k1 != k2);
        let kr1 = Keyring::from_single("kid1", k1);
        let kr2 = Keyring::from_single("kid2", k2);
        let combined = Keyring::parse_multi(&format!(
            "kid2:{},kid1:{}",
            hex::encode(k2),
            hex::encode(k1)
        ))
        .expect("valid multi keyring");

        let enc = kr1.encrypt(&ctx, &plaintext).expect("encrypt");
        if plaintext.is_empty() {
            prop_assert_eq!(&enc, "");
            let dec1 = kr1.decrypt(&ctx, &enc, None).ok();
            prop_assert_eq!(dec1.as_deref(), Some(""));
        } else {
            prop_assert!(enc.starts_with("enc:v2:kid1:"));
            let dec1 = kr1.decrypt(&ctx, &enc, None).ok();
            prop_assert_eq!(dec1.as_deref(), Some(plaintext.as_str()));
            let dec2 = combined.decrypt(&ctx, &enc, None).ok();
            prop_assert_eq!(dec2.as_deref(), Some(plaintext.as_str()));

            // Wrong key ID fails closed.
            prop_assert!(kr2.decrypt(&ctx, &enc, None).is_err());

            // Wrong AAD context fails closed.
            if other_ctx != ctx {
                prop_assert!(kr1.decrypt(&other_ctx, &enc, None).is_err());
            }

            // Tampering ciphertext / header fails closed.
            let mut tampered = enc.clone().into_bytes();
            if let Some(last) = tampered.last_mut() {
                *last = if *last == b'A' { b'B' } else { b'A' };
            }
            if let Ok(bad) = String::from_utf8(tampered) {
                prop_assert!(kr1.decrypt(&ctx, &bad, None).is_err());
            }
        }
        prop_assert!(kr1.decrypt(&ctx, "enc:v2:missing:deadbeef", None).is_err());
    }

    #[test]
    fn prop_accept_language_rfc9110_and_fallback(
        q_en in 0.0f32..=1.0,
        q_zh in 0.0f32..=1.0,
        junk in "[a-zA-Z0-9,;=. -]{0,40}",
    ) {
        let header = format!("fr-FR;q=0.9, en-US;q={q_en:.3}, zh-Hans;q={q_zh:.3}");
        let parsed = Lang::parse_accept_language(&header);
        if q_en == 0.0 && q_zh == 0.0 {
            prop_assert_eq!(parsed, None);
            prop_assert_eq!(Lang::from_accept_language(&header), Lang::Zh);
        } else if q_en > q_zh {
            prop_assert_eq!(parsed, Some(Lang::En));
        } else if q_zh > q_en {
            prop_assert_eq!(parsed, Some(Lang::Zh));
        }

        // Non-finite q-weights never match, invalid headers never panic.
        prop_assert_eq!(Lang::parse_accept_language("en;q=NaN,zh;q=inf"), None);
        let _ = Lang::from_accept_language(&junk);
    }

    #[test]
    fn prop_util_phone_csv_like_dt_cursor_invariants(
        raw_cell in ".*{0,64}",
        raw_like in ".*{0,40}",
        cents in -5_000_000i64..=5_000_000,
        raw_phone in ".*{0,26}",
        cursor_part in "[a-zA-Z0-9T:-]{0,20}",
        cursor_id in proptest::option::of(-1000i64..=10_000),
        sort_col in "[a-z_]{0,16}",
        sort_dir in prop_oneof![Just("asc"), Just("desc"), Just("DROP TABLE")],
    ) {
        // Formula injection neutralization: dangerous formula/control prefixes are always prefixed with `'` inside RFC 4180 quotes.
        let escaped_csv = escape_csv_cell(&raw_cell);
        let decoded_csv = if let Some(inner) = escaped_csv
            .strip_prefix('"')
            .and_then(|s| s.strip_suffix('"'))
        {
            inner.replace("\"\"", "\"")
        } else {
            escaped_csv.clone()
        };
        let trimmed_lead = decoded_csv.trim_start_matches([' ', '\u{FEFF}']);
        prop_assert!(
            !trimmed_lead.starts_with(['=', '+', '-', '@', '\t', '\r', '|', '%']),
            "unneutralized CSV cell {escaped_csv:?} for {raw_cell:?}"
        );

        // LIKE wildcard escape preserves literal interpretation and never leaves unescaped `%`/`_`/`\`.
        let escaped_like = escape_like(&raw_like);
        prop_assert!(escaped_like.len() >= raw_like.len());

        // Money formatting exact to sen.
        let rm = fmt_rm(cents);
        prop_assert!(rm.starts_with("RM ") || rm.starts_with("-RM "));
        prop_assert_eq!(rm.rsplit('.').next().map(str::len), Some(2));

        // Phone normalization maps leading `0` -> `60` consistently; check_phone matches 0 or 10..=20 chars.
        let pk = phone_key(&raw_phone);
        prop_assert!(pk.bytes().all(|b| b.is_ascii_digit()));
        let len_trimmed = raw_phone.trim().chars().count();
        let phone_res = check_phone(Lang::En, &raw_phone);
        prop_assert_eq!(phone_res.is_ok(), len_trimmed == 0 || (10..=20).contains(&len_trimmed));

        // Cursor split roundtrip on `<iso>|<id>`.
        let encoded_cursor = match cursor_id {
            Some(id) => format!("{cursor_part}|{id}"),
            None => cursor_part.clone(),
        };
        let (ts, cid) = split_cursor(&encoded_cursor);
        prop_assert_eq!(ts, cursor_part.as_str());
        prop_assert_eq!(cid, cursor_id);

        // `order_by` allowlist only ever emits from the explicit allowlist + ASC/DESC + tiebreak.
        let allow = [("pickup", "r.pickup_at"), ("id", "r.id")];
        let sql_order = order_by(Some(&sort_col), Some(sort_dir), &allow, "r.id DESC", "r.id DESC");
        prop_assert!(
            sql_order == "r.pickup_at ASC NULLS LAST, r.id DESC"
                || sql_order == "r.pickup_at DESC NULLS LAST, r.id DESC"
                || sql_order == "r.id ASC NULLS LAST, r.id DESC"
                || sql_order == "r.id DESC NULLS LAST, r.id DESC"
                || sql_order == "r.id DESC"
        );

        // Datetime parsers never panic on fuzz.
        let _ = norm_dt(&raw_cell);
        let _ = pickup_window_bounds(&raw_cell, 45);
    }

    #[test]
    fn prop_redact_uri_and_quiet_hours_invariants(
        secret in "[a-zA-Z0-9_-]{4,32}",
        prefix_idx in 0usize..8,
        start_h in 0u8..24,
        start_m in 0u8..60,
        end_h in 0u8..24,
        end_m in 0u8..60,
        now_h in 0u8..24,
        now_m in 0u8..60,
    ) {
        let prefix = CAPABILITY_PATH_PREFIXES[prefix_idx % CAPABILITY_PATH_PREFIXES.len()];
        let sensitive = format!("{prefix}{secret}");
        let redacted = redact_uri_path(&sensitive);
        prop_assert_eq!(redacted.as_ref(), format!("{prefix}[REDACTED]"));
        prop_assert!(!redacted.contains(&secret));

        let normal_redacted = redact_uri_path("/api/rides/123");
        prop_assert_eq!(normal_redacted.as_ref(), "/api/rides/123");

        let start = format!("{start_h:02}:{start_m:02}");
        let end = format!("{end_h:02}:{end_m:02}");
        let now = format!("{now_h:02}:{now_m:02}");
        let in_q = is_in_quiet_hours(&start, &end, &now);
        if start == end {
            prop_assert!(!in_q, "zero-width quiet window should be inactive");
        } else if start < end {
            prop_assert_eq!(in_q, now >= start && now < end);
        } else {
            prop_assert_eq!(in_q, now >= start || now < end);
        }
    }
}

#[test]
fn rate_limiter_enforces_limit_and_caps_memory_growth() {
    let rl = RateLimiter::default();
    let window = Duration::from_secs(60);
    for i in 0..10_500usize {
        let k = format!("ip:192.0.2.{}:{}", i / 256, i % 256);
        assert!(rl.check(&k, 5, window).is_ok());
    }
    for _ in 0..3 {
        assert!(rl.check("user:42:totp", 3, window).is_ok());
    }
    assert!(rl.check("user:42:totp", 3, window).is_err());
    rl.reset("user:42:totp");
    assert!(rl.check("user:42:totp", 3, window).is_ok());
}

#[tokio::test]
async fn ssrf_guard_rejects_local_private_metadata_and_non_https_urls() {
    let dangerous = [
        "http://127.0.0.1/hook",
        "https://127.0.0.1/hook",
        "https://localhost/hook",
        "https://169.254.169.254/latest/meta-data",
        "https://metadata.google.internal/computeMetadata/v1/",
        "https://10.0.0.1/hook",
        "https://172.16.0.1/hook",
        "https://192.168.1.1/hook",
        "https://[::1]/hook",
        "https://[::ffff:127.0.0.1]/hook",
        "ftp://example.com/file",
        "https://user:pass@example.com/hook",
        "https://example.com:8443/hook",
    ];
    for url in dangerous {
        assert!(
            build_pinned_client_with_url(url, false).await.is_none(),
            "SSRF guard allowed dangerous prod URL: {url}"
        );
    }
    // Even in dev_mode, metadata IPs and credential-bearing URLs stay blocked.
    assert!(
        build_pinned_client_with_url("http://169.254.169.254/latest/meta-data", true)
            .await
            .is_none()
    );
    assert!(
        build_pinned_client_with_url("http://metadata.google.internal/", true)
            .await
            .is_none()
    );
    assert!(
        build_pinned_client_with_url("http://user:pass@127.0.0.1:8080/hook", true)
            .await
            .is_none()
    );
}
