#![cfg(all(
    feature = "plan",
    feature = "password-policy",
    feature = "unicode-nfc",
    feature = "media",
    feature = "xlsx",
    feature = "fare-sheet",
    feature = "pdf",
    feature = "plan-diagram",
    feature = "receipt"
))]

use std::collections::{BTreeMap, HashMap, HashSet};

use graceride_core::{
    arrange::{arrange, Car, Rider},
    fare_sheet::{parse_csv, parse_fare_amount_rm, ParsedFareAmount},
    media::{
        sniff_media_mime, strip_image_metadata, strip_jpeg_metadata_strict,
        strip_png_metadata_strict, strip_webp_metadata_strict,
    },
    order::{best_order, choose_order, path_cost},
    password_policy::{normalize_nfc, validate_new_password, PasswordContext},
    pdf::measure_wrap,
    plan_diagram::{route_er_connectors, ErAreaInput, ErBox, ErCardInput, ErLayoutGeometry},
    receipt::extract_receipt_ref,
    xlsx::{
        assert_safe_xlsx_xml, build_xlsx_workbook, col_index_to_letters, letters_to_col_index,
        read_xlsx_workbook, XlsxCellInputValue, XlsxWriteCell,
    },
};
use proptest::prelude::*;

fn assistance_ok(assist: &str, wheelchair_ok: bool, child_seat: bool) -> bool {
    let lower = assist.trim().to_ascii_lowercase();
    let needs_wc = lower.contains("wheelchair")
        || lower.contains("kerusi roda")
        || lower.contains("轮椅")
        || lower.contains("輪椅");
    let needs_stroller = lower.contains("stroller")
        || lower.contains("child")
        || lower.contains("kereta sorong")
        || lower.contains("婴儿车")
        || lower.contains("嬰兒車")
        || lower.contains("儿童座椅")
        || lower.contains("兒童座椅")
        || lower.contains("安全座椅");
    (!needs_wc || wheelchair_ok) && (!needs_stroller || child_seat)
}

fn synthetic_jpeg_with_metadata(payload: &[u8]) -> Vec<u8> {
    let seg_len = (payload.len().min(60) + 2) as u16;
    let body = &payload[..payload.len().min(60)];
    let mut out = vec![0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x04, 0x4A, 0x46];
    // APP1 EXIF/canary segment
    out.extend_from_slice(&[0xFF, 0xE1]);
    out.extend_from_slice(&seg_len.to_be_bytes());
    out.extend_from_slice(body);
    // COM segment
    out.extend_from_slice(&[0xFF, 0xFE, 0x00, 0x06, b'C', b'O', b'M', b'!']);
    // SOS + minimal scan + EOI + trailing bytes
    out.extend_from_slice(&[0xFF, 0xDA, 0x00, 0x02, 0x12, 0x34, 0xFF, 0xD9, b'T', b'R']);
    out
}

fn synthetic_png_with_metadata(payload: &[u8]) -> Vec<u8> {
    let body = &payload[..payload.len().min(64)];
    let mut out = Vec::from(b"\x89PNG\r\n\x1a\n".as_slice());
    out.extend_from_slice(&13u32.to_be_bytes());
    out.extend_from_slice(b"IHDR");
    out.extend_from_slice(&[0u8; 13 + 4]);
    out.extend_from_slice(&(body.len() as u32).to_be_bytes());
    out.extend_from_slice(b"iTXt");
    out.extend_from_slice(body);
    out.extend_from_slice(&[0u8; 4]);
    out.extend_from_slice(&0u32.to_be_bytes());
    out.extend_from_slice(b"IEND");
    out.extend_from_slice(&[0u8; 4]);
    out
}

fn synthetic_webp_with_metadata(payload: &[u8]) -> Vec<u8> {
    let mut chunk_body = payload[..payload.len().min(64)].to_vec();
    if chunk_body.is_empty() {
        chunk_body.extend_from_slice(b"META");
    }
    let pad = chunk_body.len() % 2;
    let mut riff_body = Vec::new();
    riff_body.extend_from_slice(b"VP8X");
    riff_body.extend_from_slice(&10u32.to_le_bytes());
    riff_body.extend_from_slice(&[0x0C, 0, 0, 0, 1, 0, 0, 1, 0, 0]);
    riff_body.extend_from_slice(b"VP8 ");
    riff_body.extend_from_slice(&4u32.to_le_bytes());
    riff_body.extend_from_slice(&[1, 2, 3, 4]);
    riff_body.extend_from_slice(b"EXIF");
    riff_body.extend_from_slice(&(chunk_body.len() as u32).to_le_bytes());
    riff_body.extend_from_slice(&chunk_body);
    if pad == 1 {
        riff_body.push(0);
    }
    let riff_size = (4 + riff_body.len()) as u32;
    let mut out = Vec::with_capacity(12 + riff_body.len());
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&riff_size.to_le_bytes());
    out.extend_from_slice(b"WEBP");
    out.extend_from_slice(&riff_body);
    out
}

fn eval_2opt_minimal_perm(
    m: &[Vec<f64>],
    start: Option<usize>,
    seq: &[usize],
    end: Option<usize>,
) -> bool {
    let cur = path_cost(m, start, seq, end);
    let mut cand = seq.to_vec();
    for i in 0..cand.len() {
        for j in (i + 1)..cand.len() {
            cand[i..=j].reverse();
            let c = path_cost(m, start, &cand, end);
            if c + 1e-6 < cur {
                return false;
            }
            cand[i..=j].reverse();
        }
    }
    true
}

fn brute_best_cost(
    m: &[Vec<f64>],
    start: Option<usize>,
    stops: &[usize],
    end: Option<usize>,
) -> f64 {
    fn permute(
        m: &[Vec<f64>],
        start: Option<usize>,
        end: Option<usize>,
        buf: &mut [usize],
        k: usize,
        best: &mut f64,
    ) {
        if k == 1 {
            let c = path_cost(m, start, buf, end);
            if c < *best {
                *best = c;
            }
            return;
        }
        permute(m, start, end, buf, k - 1, best);
        for i in 0..(k - 1) {
            if k.is_multiple_of(2) {
                buf.swap(i, k - 1);
            } else {
                buf.swap(0, k - 1);
            }
            permute(m, start, end, buf, k - 1, best);
        }
    }
    let mut buf = stops.to_vec();
    let mut best = path_cost(m, start, &buf, end);
    if buf.len() > 1 {
        let len = buf.len();
        permute(m, start, end, &mut buf, len, &mut best);
    }
    best
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 128,
        failure_persistence: None,
        ..ProptestConfig::default()
    })]

    #[test]
    fn prop_arrange_hard_invariants(
        rider_specs in proptest::collection::vec(
            (1i64..=4, 1i64..=4, 0usize..=7, proptest::option::of(1i64..=3), any::<bool>()),
            0..=18,
        ),
        car_specs in proptest::collection::vec(
            (1i64..=7, any::<bool>(), any::<bool>(), any::<bool>(), 0usize..=3),
            0..=7,
        ),
        fixed_seed in proptest::collection::vec((0usize..18, 0usize..8), 0..=5),
        include_missing_fixed_driver in any::<bool>(),
    ) {
        let assists = ["", "wheelchair", "kerusi roda", "轮椅", "stroller", "婴儿车", "儿童座椅", "low step"];
        let riders: Vec<Rider> = rider_specs
            .iter()
            .enumerate()
            .map(|(idx, (seats, area, a_idx, grp, need))| Rider {
                ride_id: 100 + idx as i64,
                passenger_id: 10 + (idx as i64 % 9),
                seats: *seats,
                area_id: *area,
                point: None,
                needs_assistance: *need || *a_idx > 0,
                assistance: assists[*a_idx].to_string(),
                last: None,
                group: *grp,
                paired_driver_id: None,
                supper_choice: "unspecified".to_string(),
                pickup_at: "2026-12-06T09:00".to_string(),
            })
            .collect();

        let group_sets: [&[i64]; 4] = [&[], &[1], &[1, 2], &[1, 2, 3]];
        let mut cars: Vec<Car> = car_specs
            .iter()
            .enumerate()
            .map(|(idx, (cap, carpool, wc, cs, g_idx))| Car {
                driver_id: 10 + idx as i64, // deliberately overlaps passenger_id range 10..=18!
                seats_left: *cap,
                carpool: *carpool,
                other_rides: 0,
                area_ids: vec![1, 2],
                drive_groups: group_sets[*g_idx].to_vec(),
                wheelchair_ok: *wc,
                low_step: true,
                child_seat: *cs,
                recurring_areas: vec![],
            })
            .collect();
        if include_missing_fixed_driver && cars.len() > 1 {
            cars.pop();
        }

        let mut fixed: HashMap<i64, i64> = HashMap::new();
        for (ri, ci) in fixed_seed {
            if let Some(r) = riders.get(ri % riders.len().max(1)) {
                let d_id = if include_missing_fixed_driver && ri % 2 == 0 {
                    9999i64
                } else {
                    10 + (ci as i64 % 8)
                };
                fixed.entry(r.ride_id).or_insert(d_id);
            }
        }

        let out_a = arrange(&riders, &cars, &fixed);
        let out_b = arrange(&riders, &cars, &fixed);
        prop_assert_eq!(&out_a, &out_b, "arrange must be deterministic");

        let car_by_id: HashMap<i64, &Car> = cars.iter().map(|c| (c.driver_id, c)).collect();
        let rider_by_id: HashMap<i64, &Rider> = riders.iter().map(|r| (r.ride_id, r)).collect();

        // Partition completeness: open riders are partitioned across placed and unplaced.
        let mut seen = HashSet::new();
        let mut used_seats: HashMap<i64, i64> = HashMap::new();
        let mut ride_count: HashMap<i64, i64> = HashMap::new();

        for p in &out_a.placed {
            prop_assert!(seen.insert(p.ride_id), "duplicate placement for {}", p.ride_id);
            prop_assert!(!fixed.contains_key(&p.ride_id), "fixed ride {} should stay out of placed", p.ride_id);
            let r = rider_by_id[&p.ride_id];
            let c = car_by_id[&p.driver_id];
            prop_assert_ne!(r.passenger_id, c.driver_id, "self-driving placed");
            prop_assert!(assistance_ok(&r.assistance, c.wheelchair_ok, c.child_seat));
            prop_assert!(r.group.is_none_or(|g| c.drive_groups.contains(&g)));
            *used_seats.entry(p.driver_id).or_default() += r.seats;
            *ride_count.entry(p.driver_id).or_default() += 1;
        }
        for &u in &out_a.unplaced {
            prop_assert!(seen.insert(u), "ride in both placed and unplaced: {u}");
            prop_assert!(!fixed.contains_key(&u), "fixed ride {u} should not be unplaced");
        }
        prop_assert_eq!(
            out_a.diagnoses.len(),
            out_a.unplaced.len(),
            "every unplaced ride must have a diagnosis"
        );
        for r in &riders {
            if fixed.contains_key(&r.ride_id) {
                prop_assert!(!seen.contains(&r.ride_id), "fixed ride {} leaked into open partition", r.ride_id);
            } else {
                prop_assert!(seen.contains(&r.ride_id), "missing open ride {}", r.ride_id);
            }
        }

        // Fixed rides bound to valid cars count against seats_left for non-fixed additions.
        for c in &cars {
            let fixed_for_c: i64 = fixed
                .iter()
                .filter(|(_, &d)| d == c.driver_id)
                .map(|(rid, _)| rider_by_id.get(rid).map_or(0, |r| r.seats))
                .sum();
            let fixed_count = fixed.values().filter(|&&d| d == c.driver_id).count();
            let added_s = used_seats.get(&c.driver_id).copied().unwrap_or(0);
            let added_n = ride_count.get(&c.driver_id).copied().unwrap_or(0);
            if added_n > 0 {
                prop_assert!(
                    fixed_for_c + added_s <= c.seats_left,
                    "car {} overbooked: {} + {} > {}",
                    c.driver_id,
                    fixed_for_c,
                    added_s,
                    c.seats_left
                );
                if !c.carpool {
                    prop_assert_eq!(fixed_count, 0, "non-carpool car with fixed ride received open ride");
                    prop_assert!(added_n <= 1, "non-carpool car received {} open rides", added_n);
                }
            }
        }
    }

    #[test]
    fn prop_order_exact_and_multiset_preservation(
        n in 2usize..=12,
        weights in proptest::collection::vec(1u16..=500, 144..=144),
        with_duplicates in any::<bool>(),
    ) {
        let mut m = vec![vec![0.0_f64; n]; n];
        for (i, row) in m.iter_mut().enumerate().take(n) {
            for (j, slot) in row.iter_mut().enumerate().take(n) {
                if i != j {
                    *slot = f64::from(weights[(i * n + j) % weights.len()]);
                }
            }
        }
        let mut stops: Vec<usize> = (1..n).collect();
        if with_duplicates && stops.len() >= 2 {
            stops[0] = stops[1];
        }

        let chosen = choose_order(&m, Some(0), &stops, None, Some(&[stops[0]]));
        let mut sorted_chosen = chosen.clone();
        let mut sorted_stops = stops.clone();
        sorted_chosen.sort_unstable();
        sorted_stops.sort_unstable();
        prop_assert_eq!(&sorted_chosen, &sorted_stops, "choose_order must preserve multiset");

        let ordered = best_order(&m, Some(0), &stops, None);
        let mut sorted_ord = ordered.clone();
        sorted_ord.sort_unstable();
        prop_assert_eq!(&sorted_ord, &sorted_stops);

        if stops.len() <= 6 {
            let best_ref = brute_best_cost(&m, Some(0), &stops, None);
            let got = path_cost(&m, Some(0), &ordered, None);
            prop_assert!((got - best_ref).abs() <= 1e-6, "exact order suboptimal: {got} vs {best_ref}");
        } else {
            prop_assert!(eval_2opt_minimal_perm(&m, Some(0), &ordered, None), "2-opt failed local minimality");
        }
    }

    #[test]
    fn prop_password_policy_nfc_equivalence_and_bounds(
        parts in proptest::collection::vec(prop_oneof![Just("e\u{0301}"), Just("\u{00e9}"), Just("k"), Just("p"), Just(" "), Just("7"), Just("字")], 0..=30),
    ) {
        let raw: String = parts.concat();
        let nfc1 = normalize_nfc(&raw);
        let nfc2 = normalize_nfc(&nfc1);
        prop_assert_eq!(&nfc1, &nfc2, "NFC normalization must be idempotent");

        let ctx = PasswordContext {
            email: "alice@example.org",
            name: "Alice Tan",
            phone: "0123456789",
        };
        let r1 = validate_new_password(&raw, &ctx);
        let r2 = validate_new_password(&nfc1, &ctx);
        prop_assert_eq!(r1.is_ok(), r2.is_ok(), "NFD and NFC equivalent passwords must agree");
        if let Ok(accepted) = r1 {
            prop_assert!(accepted.chars().count() >= 15);
            prop_assert!(accepted.len() <= 1024);
        }
    }

    #[test]
    fn prop_media_stripper_fail_closed_and_clean(
        fuzz in proptest::collection::vec(any::<u8>(), 0..=1024),
        canary in proptest::collection::vec(32u8..=122u8, 8..=24),
        cut_offset in 1usize..=40,
    ) {
        let _ = sniff_media_mime(&fuzz);
        let _ = strip_image_metadata(&fuzz);
        let _ = strip_jpeg_metadata_strict(&fuzz);
        let _ = strip_png_metadata_strict(&fuzz);
        let _ = strip_webp_metadata_strict(&fuzz);

        let mut tagged_canary = b"CANARY_".to_vec();
        tagged_canary.extend_from_slice(&canary);

        // Synthetic JPEG + strip + idempotency + truncated fail-closed check.
        let jpg = synthetic_jpeg_with_metadata(&tagged_canary);
        let clean_jpg = strip_jpeg_metadata_strict(&jpg)
            .expect("valid jpg")
            .expect("must strip jpg");
        prop_assert!(!clean_jpg.windows(tagged_canary.len()).any(|w| w == tagged_canary.as_slice()));
        prop_assert_eq!(strip_jpeg_metadata_strict(&clean_jpg), Ok(None));
        let jpg_cut = cut_offset.min(jpg.len() - 3).max(2);
        prop_assert!(strip_jpeg_metadata_strict(&jpg[..jpg_cut]).is_err());

        // Synthetic PNG + strip + idempotency + truncated fail-closed check.
        let png = synthetic_png_with_metadata(&tagged_canary);
        let clean_png = strip_png_metadata_strict(&png)
            .expect("valid png")
            .expect("must strip png");
        prop_assert!(!clean_png.windows(tagged_canary.len()).any(|w| w == tagged_canary.as_slice()));
        prop_assert_eq!(strip_png_metadata_strict(&clean_png), Ok(None));
        let png_cut = cut_offset.min(png.len() - 1).max(8);
        prop_assert!(strip_png_metadata_strict(&png[..png_cut]).is_err());

        // Synthetic WebP + strip + idempotency + truncated fail-closed check.
        let webp = synthetic_webp_with_metadata(&tagged_canary);
        let clean_webp = strip_webp_metadata_strict(&webp)
            .expect("valid webp")
            .expect("must strip webp");
        prop_assert!(!clean_webp.windows(tagged_canary.len()).any(|w| w == tagged_canary.as_slice()));
        prop_assert_eq!(strip_webp_metadata_strict(&clean_webp), Ok(None));
        let webp_tail_cut = webp.len() - 2;
        prop_assert!(strip_webp_metadata_strict(&webp[..webp_tail_cut]).is_err());
    }

    #[test]
    fn prop_xlsx_round_trip_and_fuzz_safety(
        col in 0usize..16_384,
        cells in proptest::collection::vec(proptest::collection::vec(".{0,24}", 1..=4), 1..=5),
        fuzz in proptest::collection::vec(any::<u8>(), 0..=512),
    ) {
        let letters = col_index_to_letters(col);
        prop_assert_eq!(letters_to_col_index(&letters), Some(col));

        let rows: Vec<Vec<XlsxWriteCell>> = cells
            .iter()
            .map(|r| {
                r.iter()
                    .map(|val| XlsxWriteCell {
                        value: Some(XlsxCellInputValue::Text(val.clone())),
                        formula: None,
                        style: None,
                    })
                    .collect()
            })
            .collect();
        let bytes = build_xlsx_workbook("Test & <Sheet>", &rows, None);
        let wb = read_xlsx_workbook(&bytes).expect("built xlsx must parse cleanly");
        prop_assert_eq!(wb.sheets.len(), 1);
        for row in &wb.sheets[0].rows {
            for cell in row {
                prop_assert!(
                    cell.value
                        .chars()
                        .all(|c| !matches!(c as u32, 0..=8 | 11..=12 | 14..=31)),
                    "illegal XML 1.0 control char leaked: {:?}",
                    cell.value
                );
            }
        }

        let _ = read_xlsx_workbook(&fuzz);
        prop_assert!(assert_safe_xlsx_xml("<?xml version=\"1.0\"?><!DOCTYPE foo><root/>").is_err());
        prop_assert!(assert_safe_xlsx_xml("<!ENTITY xxe SYSTEM \"file:///etc/passwd\">").is_err());
    }

    #[test]
    fn prop_fare_sheet_amount_and_csv_invariants(
        cents in 0i64..=50_000,
        prefix in prop_oneof![Just(""), Just("RM "), Just("MYR "), Just("rm"), Just("myr")],
        bad in prop_oneof![Just("1e2"), Just("12.345"), Just("-5.00"), Just("500.01"), Just("abc")],
        csv_row in proptest::collection::vec("[a-zA-Z0-9, \"\\n]{0,12}", 1..=6),
    ) {
        let formatted = format!("{prefix}{}.{:02}", cents / 100, cents % 100);
        prop_assert_eq!(parse_fare_amount_rm(&formatted), ParsedFareAmount::Ok { cents });
        prop_assert_eq!(parse_fare_amount_rm(bad), ParsedFareAmount::Invalid);
        for blank in ["", "-", "n/a", "none", "未设定", "未设置", "无", "RM -"] {
            prop_assert_eq!(parse_fare_amount_rm(blank), ParsedFareAmount::Blank);
        }

        let escaped: Vec<String> = csv_row
            .iter()
            .map(|c| format!("\"{}\"", c.replace('"', "\"\"")))
            .collect();
        let csv_line = escaped.join(",");
        let parsed = parse_csv(&csv_line);
        if csv_row.iter().all(|c| c.is_empty()) {
            prop_assert!(parsed.is_empty());
        } else {
            prop_assert_eq!(parsed.len(), 1);
            prop_assert_eq!(&parsed[0], &csv_row);
        }
    }

    #[test]
    fn prop_pdf_diagram_receipt_totality(
        text in ".*{0,120}",
        width in prop_oneof![Just(None), Just(Some(25.0f32)), Just(Some(80.0f32))],
        max_lines in prop_oneof![Just(None), Just(Some(1usize)), Just(Some(3usize))],
        n_cards in 0usize..=4,
        fuzz in proptest::collection::vec(any::<u8>(), 0..=512),
    ) {
        let wrapped = measure_wrap(&text, 10.0, false, width, max_lines);
        if let Some(lim) = max_lines {
            prop_assert!(wrapped.lines.len() <= lim.max(1));
        }

        let driver_cards: Vec<ErCardInput> = (0..n_cards)
            .map(|i| ErCardInput {
                x: 20.0 + (i as f64) * 200.0,
                y: 120.0,
                width: 180.0,
                height: 110.0,
                area_keys: vec!["a1".into()],
                is_unassigned: false,
            })
            .collect();
        let geom = ErLayoutGeometry {
            canvas_width: 900.0,
            grid_x: 20.0,
            grid_width: 860.0,
            grid_bottom: 300.0,
            col_count: n_cards.clamp(1, 3),
            col_xs: (0..n_cards.clamp(1, 3)).map(|i| 110.0 + (i as f64) * 200.0).collect(),
            table_header_h: 24.0,
            event_entity: ErBox { x: 350.0, y: 20.0, width: 200.0, height: 60.0 },
            drives_label: "drives".into(),
            picks_label: "picksUpIn".into(),
            driver_cards,
            area_sources: vec![],
            area_entities: vec![ErAreaInput {
                key: "a1".into(),
                x: 350.0,
                y: 340.0,
                width: 160.0,
                height: 50.0,
            }],
        };
        let connectors = route_er_connectors(&geom);
        prop_assert!(connectors.iter().all(|c| !c.points.is_empty()));

        let refs = extract_receipt_ref(&fuzz, "receipt.jpg", Some(&text));
        prop_assert!(refs.len() <= 5);
        let uniq: BTreeMap<_, _> = refs.iter().enumerate().map(|(i, r)| (r.clone(), i)).collect();
        prop_assert_eq!(uniq.len(), refs.len(), "receipt refs must be deduplicated");
    }
}

#[test]
fn golden_fare_amount_vectors() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|p| p.parent())
        .expect("workspace root")
        .join("contracts")
        .join("golden")
        .join("fare_sheet_vectors.json");
    let raw = std::fs::read_to_string(&path).expect("fare_sheet_vectors.json");
    let parsed: serde_json::Value = serde_json::from_str(&raw).expect("valid json");
    for c in parsed["amount_cases"].as_array().expect("amount_cases") {
        let input = c["raw"].as_str().unwrap();
        let kind = c["kind"].as_str().unwrap();
        let got = parse_fare_amount_rm(input);
        match kind {
            "ok" => assert_eq!(
                got,
                ParsedFareAmount::Ok {
                    cents: c["cents"].as_i64().unwrap()
                }
            ),
            "blank" => assert_eq!(got, ParsedFareAmount::Blank),
            "invalid" => assert_eq!(got, ParsedFareAmount::Invalid),
            other => panic!("unknown kind {other}"),
        }
    }
}
