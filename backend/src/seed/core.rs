use chrono::{Duration, NaiveDate, Weekday};
use sqlx::PgPool;

use super::helpers::{insert_member, kl, next_weekday, sync_identity_sequences, Rng};
use super::{DEMO_BATCH, DEMO_PASSWORD};
use crate::routes::auth::hash_password;
use crate::util::{audit, now, today_local};

/// Original core demo fixtures (demo accounts 1..=20, events 1..=7, rides 20001..=20009).
/// Reproduces the pre-existing seed content so current integration tests keep
/// passing, now stamped with demo_batch and given stable ids.
pub(super) async fn seed_core(db: &PgPool) -> anyhow::Result<()> {
    let pw = hash_password(DEMO_PASSWORD).map_err(|e| anyhow::anyhow!("{e}"))?;
    let today = today_local();

    // --- core demo users (ids 1..=20) ---
    let core = [
        // Holds every permission. Kept apart from 管理员 Grace so the demo also shows
        // what a plain admin cannot do (finance stays separate).
        (
            14,
            "超级管理员",
            "superadmin@example.org",
            "012-300 0016",
            "superadmin",
            "active",
        ),
        (
            1,
            "管理员 Grace",
            "admin@example.org",
            "012-300 0001",
            "admin",
            "active",
        ),
        (
            2,
            "黄美仪",
            "transport@example.org",
            "012-300 0002",
            "transport,driver",
            "active",
        ),
        (
            3,
            "林慧君",
            "finance@example.org",
            "012-300 0003",
            "finance",
            "active",
        ),
        (
            4,
            "李德明",
            "driver@example.org",
            "012-300 0004",
            "driver,leader",
            "active",
        ),
        (
            5,
            "张家乐",
            "driver2@example.org",
            "012-300 0005",
            "driver",
            "active",
        ),
        (
            6,
            "陈法拉",
            "member@example.org",
            "012-300 0006",
            "",
            "active",
        ),
        (
            7,
            "阿米娜",
            "amina@example.org",
            "012-300 0007",
            "",
            "active",
        ),
        (
            8,
            "林苏菲",
            "sophie@example.org",
            "012-300 0008",
            "",
            "active",
        ),
        (
            9,
            "周雅文",
            "yawen@example.org",
            "012-300 0011",
            "",
            "active",
        ),
        (
            10,
            "吴志强",
            "zhiqiang@example.org",
            "012-300 0012",
            "driver",
            "active",
        ),
        (
            11,
            "郑美玲",
            "meiling@example.org",
            "012-300 0013",
            "",
            "active",
        ),
        (
            12,
            "许恩慈",
            "enci@example.org",
            "012-300 0014",
            "leader",
            "active",
        ),
        (
            13,
            "陈国荣",
            "guorong@example.org",
            "012-300 0015",
            "driver,transport",
            "active",
        ),
        // --- church leadership (ids 15..=20) ---
        // Admin tools without the system configuration page. The President and
        // Vice-President can appoint or demote administrators.
        (
            15,
            "会长 陈志远",
            "president@example.org",
            "012-300 0017",
            "president",
            "active",
        ),
        (
            16,
            "副会长 林美珍",
            "vicepresident@example.org",
            "012-300 0018",
            "vice_president",
            "active",
        ),
        (
            17,
            "秘书 黄晓婷",
            "secretary@example.org",
            "012-300 0019",
            "secretary",
            "active",
        ),
        (
            18,
            "交通组组长 张伟康",
            "traffichead@example.org",
            "012-300 0020",
            "traffic_head",
            "active",
        ),
        (
            19,
            "小组组长 李秀兰",
            "cellleader@example.org",
            "012-300 0021",
            "cell_leader",
            "active",
        ),
        // 查账: reads the finance records and member reports without paying or editing.
        (
            20,
            "查账 周文彬",
            "auditor@example.org",
            "012-300 0022",
            "auditor",
            "active",
        ),
    ];
    let mut id_of = std::collections::HashMap::<&str, i64>::new();
    for (id, name, email, phone, roles, status) in core {
        let uid = insert_member(
            db,
            &mut Rng::new(),
            id,
            name,
            email,
            phone,
            roles,
            status,
            DEMO_BATCH,
            &pw,
            false,
            false,
        )
        .await;
        id_of.insert(name, uid);
    }
    let get = |dbg: &str, map: &std::collections::HashMap<&str, i64>| {
        *map.get(dbg)
            .unwrap_or_else(|| panic!("unknown core member {dbg}"))
    };
    let admin = get("管理员 Grace", &id_of);
    let transport = get("黄美仪", &id_of);
    let _finance = get("林慧君", &id_of);
    let deming = get("李德明", &id_of);
    let jiale = get("张家乐", &id_of);
    let fala = get("陈法拉", &id_of);
    let amina = get("阿米娜", &id_of);
    let sophie = get("林苏菲", &id_of);
    let yawen = get("周雅文", &id_of);
    let zhiqiang = get("吴志强", &id_of);
    let meiling = get("郑美玲", &id_of);
    let enci = get("许恩慈", &id_of);
    let guorong = get("陈国荣", &id_of);
    let president = get("会长 陈志远", &id_of);
    let vice_president = get("副会长 林美珍", &id_of);
    let secretary = get("秘书 黄晓婷", &id_of);
    let traffic_head = get("交通组组长 张伟康", &id_of);
    let cell_leader = get("小组组长 李秀兰", &id_of);
    let auditor = get("查账 周文彬", &id_of);

    // --- group memberships ---
    for (uid, g) in [
        (deming, 2),
        (deming, 3),
        (fala, 2),
        (fala, 3),
        (amina, 3),
        (sophie, 2),
        (jiale, 3),
        (transport, 2),
        (yawen, 2),
        (meiling, 2),
        (meiling, 3),
        (enci, 2),
        (zhiqiang, 3),
        (guorong, 3),
        (president, 2),
        (vice_president, 2),
        (secretary, 2),
        (traffic_head, 3),
        (cell_leader, 2),
        (cell_leader, 3),
        (auditor, 2),
    ] {
        sqlx::query("INSERT INTO group_members (group_id, user_id, demo_batch) VALUES ($1,$2,$3) ON CONFLICT DO NOTHING")
            .bind(g as i64).bind(uid).bind(DEMO_BATCH).execute(db).await?;
    }

    // --- vehicles + driver preferences ---
    sqlx::query("INSERT INTO vehicles (user_id, model, color, plate, seats, demo_batch, is_active) VALUES ($1,'Perodua Myvi','白色','VXX 1234',5,$2,1) ON CONFLICT(user_id, plate) DO UPDATE SET model=excluded.model, color=excluded.color, seats=excluded.seats, is_active=excluded.is_active, demo_batch=excluded.demo_batch")
        .bind(deming).bind(DEMO_BATCH).execute(db).await?;
    sqlx::query("INSERT INTO vehicles (user_id, model, color, plate, seats, demo_batch, is_active) VALUES ($1,'Toyota Innova','银色','WCC 1118',7,$2,0) ON CONFLICT(user_id, plate) DO UPDATE SET model=excluded.model, color=excluded.color, seats=excluded.seats, is_active=excluded.is_active, demo_batch=excluded.demo_batch")
        .bind(deming).bind(DEMO_BATCH).execute(db).await?;
    sqlx::query("INSERT INTO vehicles (user_id, model, color, plate, seats, demo_batch, is_active) VALUES ($1,'Honda City','银色','WQA 8821',5,$2,1) ON CONFLICT(user_id, plate) DO UPDATE SET model=excluded.model, color=excluded.color, plate=excluded.plate, seats=excluded.seats, is_active=excluded.is_active, demo_batch=excluded.demo_batch")
        .bind(jiale).bind(DEMO_BATCH).execute(db).await?;
    sqlx::query("INSERT INTO vehicles (user_id, model, color, plate, seats, demo_batch, is_active) VALUES ($1,'Proton X50','灰色','BPM 3302',5,$2,1) ON CONFLICT(user_id, plate) DO UPDATE SET model=excluded.model, color=excluded.color, plate=excluded.plate, seats=excluded.seats, is_active=excluded.is_active, demo_batch=excluded.demo_batch")
        .bind(transport).bind(DEMO_BATCH).execute(db).await?;
    sqlx::query("INSERT INTO vehicles (user_id, model, color, plate, seats, demo_batch, is_active) VALUES ($1,'Toyota Vios','蓝色','BKS 4410',5,$2,1) ON CONFLICT(user_id, plate) DO UPDATE SET model=excluded.model, color=excluded.color, plate=excluded.plate, seats=excluded.seats, is_active=excluded.is_active, demo_batch=excluded.demo_batch")
        .bind(zhiqiang).bind(DEMO_BATCH).execute(db).await?;
    sqlx::query("INSERT INTO vehicles (user_id, model, color, plate, seats, demo_batch, is_active) VALUES ($1,'Mazda 3','红色','VBE 7788',5,$2,1) ON CONFLICT(user_id, plate) DO UPDATE SET model=excluded.model, color=excluded.color, plate=excluded.plate, seats=excluded.seats, is_active=excluded.is_active, demo_batch=excluded.demo_batch")
        .bind(guorong).bind(DEMO_BATCH).execute(db).await?;
    sqlx::query("UPDATE users SET carpool_enabled=1, spare_seats=2 WHERE id=$1")
        .bind(deming)
        .execute(db)
        .await?;
    sqlx::query("UPDATE users SET carpool_enabled=0, spare_seats=1 WHERE id=$1")
        .bind(jiale)
        .execute(db)
        .await?;
    sqlx::query("UPDATE users SET carpool_enabled=1, spare_seats=3 WHERE id=$1")
        .bind(zhiqiang)
        .execute(db)
        .await?;
    for (uid, area) in [
        (deming, 1),
        (deming, 2),
        (deming, 4),
        (jiale, 3),
        (jiale, 6),
        (transport, 1),
        (transport, 5),
        (zhiqiang, 1),
        (zhiqiang, 5),
        (guorong, 2),
        (guorong, 7),
    ] {
        sqlx::query("INSERT INTO driver_areas (user_id, area_id, demo_batch) VALUES ($1,$2,$3) ON CONFLICT DO NOTHING")
            .bind(uid).bind(area as i64).bind(DEMO_BATCH).execute(db).await?;
    }
    let tomorrow = today + Duration::days(1);
    let kl_hm = |d: NaiveDate, h: i32, m: i32| kl(d, h, m);

    // --- events (ids 1..=7) ---
    let events = [
        (
            1i64,
            "周四羽毛球局",
            "badminton",
            "轻松双打交流，欢迎初学者。",
            kl_hm(next_weekday(today, Weekday::Thu), 19, 30),
            "PJ 室内羽球馆",
            12,
            "场租及羽球活动后平均分摊",
            deming,
            vec![2i64, 3],
        ),
        (
            2,
            "周末保龄球",
            "bowling",
            "周末保龄球活动。",
            kl_hm(next_weekday(today, Weekday::Sat), 14, 0),
            "Sunway Pyramid 保龄球馆",
            8,
            "每局约 RM12，自付",
            deming,
            vec![3],
        ),
        (
            3,
            "皮划艇体验",
            "kayak",
            "户外划艇体验，请穿运动服。",
            kl_hm(next_weekday(today, Weekday::Sat), 8, 0),
            "Putrajaya 湖畔",
            10,
            "器材租借费活动后分摊",
            deming,
            vec![2],
        ),
        (
            4,
            "公园散步",
            "walk",
            "轻松结伴散步，一起享受早晨。",
            kl_hm(next_weekday(today, Weekday::Sun), 7, 0),
            "Taman Jaya 公园入口",
            0,
            "免费",
            deming,
            vec![1],
        ),
        (
            5,
            "上周羽毛球局",
            "badminton",
            "双打交流（已结束，用于费用分摊示例）",
            kl_hm(today - Duration::days(5), 19, 30),
            "PJ 室内羽球馆",
            12,
            "场租 RM120 + 羽球 RM48",
            deming,
            vec![3],
        ),
        (
            6,
            "主日崇拜接送",
            "other",
            "主日崇拜前后的接送安排。",
            kl_hm(next_weekday(today, Weekday::Sun), 9, 0),
            "PJ State CMC 教会",
            0,
            "免费",
            transport,
            vec![1],
        ),
        (
            7,
            "团契聚餐",
            "other",
            "每人带一道菜，交通组协助接送。",
            kl_hm(next_weekday(today, Weekday::Fri), 18, 30),
            "社区中心礼堂",
            20,
            "自备食物",
            enci,
            vec![2],
        ),
    ];
    for (eid, title, kind, desc, at, loc, cap, cost, by, groups) in events {
        let deadline = format!("{}T12:00", &at[..10]);
        let status = if eid == 5 { "finished" } else { "published" };
        sqlx::query_as::<_, (i64,)>("INSERT INTO events (id, title, kind, description, starts_at, location, capacity, cost_note, created_by, signup_deadline, status, demo_batch) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12) ON CONFLICT (id) DO UPDATE SET title=EXCLUDED.title, starts_at=EXCLUDED.starts_at, status=EXCLUDED.status, demo_batch=EXCLUDED.demo_batch RETURNING id")
            .bind(eid).bind(title).bind(kind).bind(desc).bind(&at).bind(loc).bind(cap as i64).bind(cost).bind(by).bind(&deadline).bind(status).bind(DEMO_BATCH).fetch_one(db).await?;
        for g in groups {
            sqlx::query("INSERT INTO event_groups (event_id, group_id, demo_batch) VALUES ($1,$2,$3) ON CONFLICT DO NOTHING")
                .bind(eid).bind(g).bind(DEMO_BATCH).execute(db).await?;
        }
    }
    // --- event signups ---
    sqlx::query("INSERT INTO event_signups (event_id, user_id, status, need_ride, offer_drive, offer_seats, demo_batch) VALUES (1,$1,'going',1,0,0,$2) ON CONFLICT(event_id,user_id) DO UPDATE SET status='going', need_ride=1, offer_drive=0, offer_seats=0, demo_batch=excluded.demo_batch")
        .bind(fala).bind(DEMO_BATCH).execute(db).await?;
    sqlx::query("INSERT INTO event_signups (event_id, user_id, status, need_ride, offer_drive, offer_seats, demo_batch) VALUES (1,$1,'going',0,1,2,$2) ON CONFLICT(event_id,user_id) DO UPDATE SET status='going', need_ride=0, offer_drive=1, offer_seats=2, demo_batch=excluded.demo_batch")
        .bind(deming).bind(DEMO_BATCH).execute(db).await?;
    for uid in [deming, fala, amina, jiale, transport, sophie] {
        sqlx::query("INSERT INTO event_signups (event_id, user_id, status, need_ride, offer_drive, offer_seats, attended, demo_batch) VALUES (5,$1,'going',0,0,0,1,$2) ON CONFLICT(event_id,user_id) DO UPDATE SET status='going', attended=1, demo_batch=excluded.demo_batch")
            .bind(uid).bind(DEMO_BATCH).execute(db).await?;
    }
    sqlx::query("INSERT INTO event_signups (event_id, user_id, status, need_ride, offer_drive, offer_seats, demo_batch) VALUES (6,$1,'going',1,0,0,$2) ON CONFLICT(event_id,user_id) DO NOTHING")
        .bind(yawen).bind(DEMO_BATCH).execute(db).await?;
    sqlx::query("INSERT INTO event_signups (event_id, user_id, status, need_ride, offer_drive, offer_seats, demo_batch) VALUES (6,$1,'going',0,1,3,$2) ON CONFLICT(event_id,user_id) DO NOTHING")
        .bind(zhiqiang).bind(DEMO_BATCH).execute(db).await?;
    for uid in [fala, yawen, meiling, enci] {
        sqlx::query("INSERT INTO event_signups (event_id, user_id, status, need_ride, offer_drive, offer_seats, demo_batch) VALUES (7,$1,'going',1,0,0,$2) ON CONFLICT(event_id,user_id) DO NOTHING")
            .bind(uid).bind(DEMO_BATCH).execute(db).await?;
    }
    // --- rides (ids 20001..=20009) ---
    let rides = [
        (
            20001i64,
            fala,
            None::<i64>,
            kl_hm(tomorrow, 8, 30),
            2,
            "SS2, Jalan 21/1 门牌 12",
            "社区中心 · 北门入口",
            1,
            "",
            "pending_driver",
        ),
        (
            20002,
            sophie,
            None,
            kl_hm(tomorrow, 9, 15),
            1,
            "PJ Section 14 公寓 B 座",
            "PJ State CMC 教会",
            2,
            "",
            "pending_driver",
        ),
        (
            20003,
            amina,
            Some(deming),
            kl_hm(tomorrow, 10, 10),
            4,
            "梳邦再也 SS15 门牌 8",
            "诊所入口",
            1,
            "",
            "pending_approval",
        ),
        (
            20004,
            fala,
            Some(deming),
            kl_hm(today, 20, 0),
            2,
            "SS2, Jalan 21/1 门牌 12",
            "PJ State CMC 教会",
            1,
            "",
            "confirmed",
        ),
        (
            20005,
            sophie,
            Some(jiale),
            kl_hm(today - Duration::days(3), 9, 5),
            1,
            "PJ Section 14 公寓 B 座",
            "图书馆入口",
            1,
            "",
            "completed",
        ),
        (
            20006,
            amina,
            Some(deming),
            kl_hm(today - Duration::days(10), 22, 0),
            4,
            "梳邦再也 SS15 门牌 8",
            "宵夜团契",
            1,
            "",
            "completed",
        ),
        (
            20007,
            yawen,
            Some(zhiqiang),
            kl_hm(tomorrow, 18, 40),
            6,
            "白沙罗 SS2 附近",
            "社区中心礼堂",
            2,
            "",
            "pending_passenger",
        ),
        (
            20008,
            enci,
            Some(guorong),
            kl_hm(today - Duration::days(1), 9, 0),
            7,
            "吉隆坡市中心公寓",
            "PJ State CMC 教会",
            1,
            "",
            "cancelled",
        ),
        (
            20009,
            yawen,
            Some(deming),
            kl_hm(today - Duration::days(8), 19, 20),
            2,
            "SS2, Jalan 21/1 门牌 12",
            "PJ 室内羽球馆",
            1,
            "",
            "no_show",
        ),
        (
            20010i64,
            yawen,
            Some(zhiqiang),
            kl_hm(tomorrow, 14, 0),
            2,
            "SS2, Jalan 21/1 门牌 12",
            "社区中心礼堂",
            2,
            "",
            "pending_driver_confirm",
        ),
    ];
    for (id, p, d, at, area, addr, dest, seats, assistance, status) in rides {
        let completed = if status == "completed" {
            Some(at.clone())
        } else {
            None
        };
        sqlx::query_as::<_, (i64,)>("INSERT INTO rides (id, passenger_id, driver_id, pickup_at, pickup_area_id, pickup_address, destination, seats, assistance, status, created_at, updated_at, completed_at, demo_batch) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14) ON CONFLICT (id) DO UPDATE SET status=EXCLUDED.status, demo_batch=EXCLUDED.demo_batch RETURNING id")
            .bind(id).bind(p).bind(d).bind(&at).bind(area as i64).bind(addr).bind(dest).bind(seats as i64).bind(assistance).bind(status).bind(now()).bind(now()).bind(completed).bind(DEMO_BATCH).fetch_one(db).await?;
        if matches!(status, "confirmed" | "completed") {
            sqlx::query("UPDATE rides SET trip_id=id, approved_by=$1 WHERE id=$2")
                .bind(transport)
                .bind(id)
                .execute(db)
                .await?;
            sqlx::query("INSERT INTO ride_messages (id, trip_id, user_id, body, demo_batch, created_at) VALUES ($1,$2,NULL,'行程已获批准，群聊已开启。',$3,$4) ON CONFLICT DO NOTHING")
                .bind(id).bind(id).bind(DEMO_BATCH).bind(now()).execute(db).await?;
        }
        if status == "confirmed" {
            sqlx::query("INSERT INTO ride_messages (id, trip_id, user_id, body, demo_batch, created_at) VALUES ($1,$2,$3,'是在北门入口集合吗？',$4,$5) ON CONFLICT DO NOTHING")
                .bind(id + 80000).bind(id).bind(p).bind(DEMO_BATCH).bind(now()).execute(db).await?;
            sqlx::query("INSERT INTO ride_messages (id, trip_id, user_id, body, demo_batch, created_at) VALUES ($1,$2,$3,'对，8 点见！',$4,$5) ON CONFLICT DO NOTHING")
                .bind(id + 80001).bind(id).bind(d).bind(DEMO_BATCH).bind(now()).execute(db).await?;
        }
    }
    // Staff assigned zhiqiang to ride 20010; he must confirm the assignment.
    // The ride needs transport-staff attention until the driver confirms.
    sqlx::query(
        "UPDATE rides SET needs_attention=1, attention_reason='等待新司机确认 / awaiting new driver confirmation' WHERE id=20010",
    )
    .execute(db)
    .await?;

    // --- announcements ---
    sqlx::query("INSERT INTO announcements (id, title, body, pinned, created_by, demo_batch, created_at) VALUES ($1,'欢迎使用恩典同行','接送、活动与重要消息，集中在同一个平台。如有问题，请到帮助中心提问。',1,$2,$3,$4) ON CONFLICT DO NOTHING")
        .bind(101i64).bind(admin).bind(DEMO_BATCH).bind(now()).execute(db).await?;
    sqlx::query("INSERT INTO announcements (id, title, body, pinned, created_by, demo_batch, created_at) VALUES ($1,'本周日接送安排','请于周五前提交周日崇拜的接送报名，交通组会在周六确认。',0,$2,$3,$4) ON CONFLICT DO NOTHING")
        .bind(102i64).bind(transport).bind(DEMO_BATCH).bind(now()).execute(db).await?;

    // --- notifications ---
    sqlx::query("INSERT INTO notifications (id, user_id, title, body, link, demo_batch, created_at) VALUES ($1,$2,'本周有新的接送报名','蒲种有一位会员等待司机。','/admin/rides',$3,$4) ON CONFLICT DO NOTHING")
        .bind(7001i64).bind(transport).bind(DEMO_BATCH).bind(now()).execute(db).await?;
    sqlx::query("INSERT INTO notifications (id, user_id, title, body, link, demo_batch, created_at) VALUES ($1,$2,'费用分摊已发布','上周羽毛球费用，每人 RM28.00。','/settlements',$3,$4) ON CONFLICT DO NOTHING")
        .bind(7002i64).bind(fala).bind(DEMO_BATCH).bind(now()).execute(db).await?;
    sqlx::query("INSERT INTO notifications (id, user_id, title, body, link, demo_batch, created_at) VALUES ($1,$2,'委任管理员需会长确认','把普通会员升为管理员前，请先取得会长同意，并在确认提示中勾选确认。','/admin/members',$3,$4) ON CONFLICT DO NOTHING")
        .bind(7003i64).bind(vice_president).bind(DEMO_BATCH).bind(now()).execute(db).await?;

    // --- help ticket + reply ---
    sqlx::query("INSERT INTO help_tickets (id, user_id, subject, status, demo_batch, created_at, updated_at) VALUES ($1,$2,'周日接送可以改到北门吗？','answered',$3,$4,$4) ON CONFLICT DO NOTHING")
        .bind(501i64).bind(yawen).bind(DEMO_BATCH).bind(now()).execute(db).await?;
    sqlx::query("INSERT INTO help_replies (id, ticket_id, user_id, body, demo_batch, created_at) VALUES ($1,$2,$3,'可以，请在报名里把上车点改成北门入口。',$4,$5) ON CONFLICT DO NOTHING")
        .bind(901i64).bind(501i64).bind(transport).bind(DEMO_BATCH).bind(now()).execute(db).await?;

    // --- settlement: 上周羽毛球费用 (event 5, equal split RM28 each, reconciles to RM168.00) ---
    let due = kl(today + Duration::days(7), 23, 59);
    let settle = sqlx::query_as::<_, (i64,)>("INSERT INTO settlements (id, event_id, created_by, title, split_mode, subsidy_cents, payee_name, payee_account, due_date, status, version, demo_batch, created_at, updated_at) VALUES ($1,$2,$3,'上周羽毛球费用','equal',0,'李德明','012-300 0004',$4,'published',1,$5,$6,$6) ON CONFLICT (id) DO UPDATE SET title=EXCLUDED.title, demo_batch=EXCLUDED.demo_batch RETURNING id")
        .bind(40001i64).bind(5i64).bind(deming).bind(&due).bind(DEMO_BATCH).bind(now()).fetch_one(db).await?.0;
    sqlx::query("INSERT INTO settlement_items (id, settlement_id, label, amount_cents, receipt_file_id, demo_batch) VALUES ($1,$2,'场租',12000,NULL,$3) ON CONFLICT DO NOTHING").bind(41001i64).bind(settle).bind(DEMO_BATCH).execute(db).await?;
    sqlx::query("INSERT INTO settlement_items (id, settlement_id, label, amount_cents, receipt_file_id, demo_batch) VALUES ($1,$2,'羽球',4800,NULL,$3) ON CONFLICT DO NOTHING").bind(41002i64).bind(settle).bind(DEMO_BATCH).execute(db).await?;
    for (uid, status) in [
        (deming, "confirmed"),
        (fala, "unpaid"),
        (amina, "pending"),
        (jiale, "unpaid"),
        (transport, "confirmed"),
        (sophie, "unpaid"),
    ] {
        sqlx::query("INSERT INTO settlement_shares (id, settlement_id, user_id, amount_cents, status, proof_file_id, txn_ref, paid_date, note, updated_at, demo_batch) VALUES ($1,$2,$3,2800,$4,NULL,'',NULL,'',$5,$6) ON CONFLICT DO NOTHING")
            .bind(42000i64 + uid).bind(settle).bind(uid).bind(status).bind(now()).bind(DEMO_BATCH).execute(db).await?;
    }
    sqlx::query("INSERT INTO settlement_revisions (id, settlement_id, version, snapshot, reason, created_by, demo_batch, created_at) VALUES ($1,$2,1,$3::jsonb,'首次发布',$4,$5,$6) ON CONFLICT DO NOTHING")
        .bind(43001i64).bind(settle).bind(r#"{"title":"上周羽毛球费用","total_cents":16800}"#).bind(deming).bind(DEMO_BATCH).bind(now()).execute(db).await?;

    audit(
        db,
        Some(admin),
        "seed.core",
        "users",
        Some(20),
        &format!(
            "core demo users {}-{}",
            core.first().unwrap().0,
            core.last().unwrap().0
        ),
    )
    .await;
    // Explicit ids above do not advance IDENTITY sequences; bump them so later
    // inserts (tests, capacity seed, invites) do not collide on primary keys.
    sync_identity_sequences(db).await?;
    tracing::info!("Core demo fixtures seeded ({} users)", id_of.len());
    Ok(())
}
