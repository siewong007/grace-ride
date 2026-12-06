//! Deterministic release microbenchmarks for `graceride-core` hot paths.
//! Run manually with:
//! `cargo test -p graceride-core --all-features --release --test perf_bench -- --ignored --nocapture`

use std::{collections::HashMap, hint::black_box, time::Instant};

use graceride_core::{
    arrange::{arrange, Car, Rider},
    geo::{straight_matrix, LatLng},
    media::strip_jpeg_metadata_strict,
    order::best_order,
    password_policy::{validate_new_password, PasswordContext},
    receipt::extract_receipt_ref,
};

struct Lcg(u64);
impl Lcg {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1);
        self.0
    }
    fn f64(&mut self) -> f64 {
        ((self.next() >> 11) as f64) / ((1u64 << 53) as f64)
    }
}

fn gen_arrange_fixture(n_riders: usize, n_cars: usize) -> (Vec<Rider>, Vec<Car>) {
    let mut rng = Lcg(0x5EED_2026_1206);
    let mut riders = Vec::with_capacity(n_riders);
    for idx in 0..n_riders {
        let lat = 3.05 + rng.f64() * 0.18;
        let lng = 101.55 + rng.f64() * 0.18;
        let area = ((idx % 8) + 1) as i64;
        let assistance = match idx % 20 {
            0 => "wheelchair",
            1 => "stroller",
            _ => "",
        };
        let supper = match idx % 3 {
            0 => "supper",
            1 => "direct_home",
            _ => "unspecified",
        };
        let hh = 8 + (idx % 2);
        let mm = (idx * 7) % 60;
        riders.push(Rider {
            ride_id: (idx + 1) as i64,
            passenger_id: 1000 + idx as i64,
            seats: if idx % 7 == 0 { 2 } else { 1 },
            area_id: area,
            point: Some(LatLng { lat, lng }),
            needs_assistance: !assistance.is_empty(),
            assistance: assistance.into(),
            last: if idx % 4 == 0 {
                Some(((idx % n_cars + 1) as i64, 3))
            } else {
                None
            },
            group: None,
            paired_driver_id: if idx % 5 == 0 {
                Some(((idx % n_cars) + 1) as i64)
            } else {
                None
            },
            supper_choice: supper.into(),
            pickup_at: format!("2026-12-06T{hh:02}:{mm:02}"),
        });
    }
    let mut cars = Vec::with_capacity(n_cars);
    for c in 0..n_cars {
        cars.push(Car {
            driver_id: (c + 1) as i64,
            seats_left: if c % 3 == 0 { 5 } else { 4 },
            carpool: true,
            other_rides: 0,
            area_ids: vec![((c % 8) + 1) as i64, (((c + 1) % 8) + 1) as i64],
            drive_groups: vec![],
            wheelchair_ok: c % 5 == 0,
            low_step: c % 2 == 0,
            child_seat: c % 4 == 0,
            recurring_areas: vec![((c % 8) + 1) as i64],
        });
    }
    (riders, cars)
}

#[test]
#[ignore]
fn bench_arrange_120_riders_30_cars() {
    let (riders, cars) = gen_arrange_fixture(120, 30);
    let fixed = HashMap::new();
    let t0 = Instant::now();
    let out = arrange(black_box(&riders), black_box(&cars), black_box(&fixed));
    let ms = t0.elapsed().as_secs_f64() * 1000.0;
    println!(
        "BENCH arrange_120_30: {ms:.2} ms (placed={}, unplaced={})",
        out.placed.len(),
        out.unplaced.len()
    );
}

#[test]
#[ignore]
fn bench_arrange_300_riders_75_cars() {
    if std::env::var("BENCH_LARGE").ok().as_deref() != Some("1") {
        println!("BENCH arrange_300_75: skipped (set BENCH_LARGE=1 to run)");
        return;
    }
    let (riders, cars) = gen_arrange_fixture(300, 75);
    let fixed = HashMap::new();
    let t0 = Instant::now();
    let out = arrange(black_box(&riders), black_box(&cars), black_box(&fixed));
    let ms = t0.elapsed().as_secs_f64() * 1000.0;
    println!(
        "BENCH arrange_300_75: {ms:.2} ms (placed={}, unplaced={})",
        out.placed.len(),
        out.unplaced.len()
    );
}

#[test]
#[ignore]
fn bench_order_exact8_and_heuristic40() {
    let mut rng = Lcg(0x0D3E_2026);
    let pts8: Vec<LatLng> = (0..10)
        .map(|_| LatLng {
            lat: 3.05 + rng.f64() * 0.15,
            lng: 101.55 + rng.f64() * 0.15,
        })
        .collect();
    let m8 = straight_matrix(&pts8);
    let stops8: Vec<usize> = (1..9).collect();

    let t0 = Instant::now();
    for _ in 0..100 {
        black_box(best_order(
            black_box(&m8),
            Some(0),
            black_box(&stops8),
            Some(9),
        ));
    }
    let ms8 = t0.elapsed().as_secs_f64() * 1000.0;

    let pts40: Vec<LatLng> = (0..42)
        .map(|_| LatLng {
            lat: 3.05 + rng.f64() * 0.15,
            lng: 101.55 + rng.f64() * 0.15,
        })
        .collect();
    let stops40: Vec<usize> = (1..41).collect();
    let t1 = Instant::now();
    for _ in 0..20 {
        let m40 = straight_matrix(black_box(&pts40));
        black_box(best_order(
            black_box(&m40),
            Some(0),
            black_box(&stops40),
            Some(41),
        ));
    }
    let ms40 = t1.elapsed().as_secs_f64() * 1000.0;
    println!("BENCH order: exact8_100x={ms8:.2} ms, matrix_and_heur40_20x={ms40:.2} ms");
}

#[test]
#[ignore]
fn bench_media_clean_4mb_jpeg() {
    let payload_len = 4 * 1024 * 1024;
    let mut jpeg = Vec::with_capacity(payload_len + 16);
    jpeg.extend_from_slice(&[0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10]);
    jpeg.extend_from_slice(&[b'J', b'F', b'I', b'F', 0, 1, 1, 0, 0, 1, 0, 1, 0, 0]);
    jpeg.extend_from_slice(&[0xFF, 0xDA, 0x00, 0x08, 1, 1, 0, 0, 63, 0]);
    jpeg.resize(payload_len, 0x42);
    jpeg.extend_from_slice(&[0xFF, 0xD9]);

    let t0 = Instant::now();
    for _ in 0..20 {
        let res = strip_jpeg_metadata_strict(black_box(&jpeg)).unwrap();
        assert!(res.is_none());
    }
    let ms = t0.elapsed().as_secs_f64() * 1000.0;
    println!("BENCH media_clean_4mb_20x: {ms:.2} ms");
}

#[test]
#[ignore]
fn bench_password_policy_10k() {
    let ctx = PasswordContext {
        email: "alice@example.org",
        name: "Alice Tan",
        phone: "0123456789",
    };
    let t0 = Instant::now();
    for _ in 0..10_000 {
        let ok = validate_new_password(black_box("sunrise-breeze-mango-river-42"), black_box(&ctx));
        assert!(ok.is_ok());
    }
    let ms = t0.elapsed().as_secs_f64() * 1000.0;
    println!("BENCH password_policy_10k: {ms:.2} ms");
}

#[test]
#[ignore]
fn bench_receipt_512kb() {
    let mut buf = vec![0x80u8; 512 * 1024];
    let msg = b"Reference No: DN20261206998811\nTotal: RM 15.00\n";
    buf[128..128 + msg.len()].copy_from_slice(msg);
    let t0 = Instant::now();
    for _ in 0..50 {
        let refs = extract_receipt_ref(black_box(&buf), "receipt.bin", None);
        assert!(!refs.is_empty());
    }
    let ms = t0.elapsed().as_secs_f64() * 1000.0;
    println!("BENCH receipt_512kb_50x: {ms:.2} ms");
}
