-- Grace Ride — unified SQL seed script (canonical reference data).
--
-- Single source of truth for SQL reference rows, applied idempotently on
-- every database open (`lib.rs::apply_reference_seed`) and runnable directly via
-- `psql -f backend/seed.sql`:
--   • `system_settings`: inserts missing keys without overwriting admin values.
--   • `code_groups` & `code_items`: seeds all 19 Code Setup groups and baseline
--     Tier-1/Tier-2 items (`ON CONFLICT DO NOTHING` preserves admin edits), then
--     validates any unvalidated composite FKs on `events`, `rides`, `vehicles`,
--     and `reimbursements`.
--   • `setting_definitions` & `feature_flags`: seeds 9 typed settings and 6 flags.
--   • `workflow_transitions`: seeds all 9 declarative state transition matrices.
--   • `areas`: inserts all 13 canonical pickup/service areas (IDs 1..=13) only
--     while `areas` is empty, so an area deleted by an admin never returns.
--   • `groups`: inserts the 4 canonical church/visitor groups (IDs 1..=4).
--   • `guide_workflows`: inserts the 32 starter guides (`ON CONFLICT DO NOTHING`
--     preserves operator edits made in the guide editor).
--
-- Synthetic dev/test fixtures (`seed core`, `edge`, `scenarios`, `scale`)
-- remain in `backend/src/seed/` and run only when `DEV_MODE=true`.

-- 1. System settings defaults
INSERT INTO system_settings (key, value)
VALUES
    ('audit_retention_days', '730'),
    ('chat_retention_days', '180'),
    ('max_live_drivers', '10'),
    ('session_timeout_mins', '15'),
    ('seasonal_theme', 'normal')
ON CONFLICT (key) DO NOTHING;

-- 2. Code Setup master registry (Tier-1 admin-extensible & Tier-2 system-locked)
INSERT INTO code_groups (group_key, name_en, name_zh, name_ms, description_en, description_zh, is_system, allow_custom, allow_deactivate)
VALUES
    ('event_kind', 'Event Categories', '活动类型', 'Kategori Acara', 'Activity types for church and fellowship events.', '教会与团契活动分类。', FALSE, TRUE, TRUE),
    ('ride_assistance', 'Ride Assistance Needs', '乘车协助需求', 'Keperluan Bantuan', 'Accessibility or special care needs for riders.', '乘客的轮椅、婴儿车或特别协助选项。', FALSE, TRUE, TRUE),
    ('vehicle_type', 'Vehicle Types', '车辆类型', 'Jenis Kenderaan', 'Volunteer driver vehicle classifications.', '义工司机登记的车辆类型。', FALSE, TRUE, TRUE),
    ('rider_relationship', 'Proxy Rider Relationships', '代订乘客关系', 'Hubungan Penumpang', 'Standard relationships for proxy bookings.', '代他人预约接送时的常见关系分类。', FALSE, TRUE, TRUE),
    ('reimb_trip_type', 'Reimbursement Trip Types', '报销行程类型', 'Jenis Perjalanan Tuntutan', 'Post-event return trip types for driver mileage claims.', '活动后司机送回程或宵夜行程分类。', FALSE, TRUE, TRUE),
    ('reimb_special_reason', 'Special Reimbursement Reasons', '特别报销原因', 'Sebab Tuntutan Khas', 'Standard reasons for visitor or special transport claims.', '访客或特殊接送报销的常见原因。', FALSE, TRUE, TRUE),
    ('seasonal_theme', 'Seasonal Themes', '节日主题', 'Tema Bermusim', 'Church-wide seasonal UI themes.', '全站节日外观主题选项。', FALSE, TRUE, TRUE),
    ('supported_lang', 'Supported Languages', '系统语言', 'Bahasa Disokong', 'User-selectable interface languages.', '用户可选的界面语言。', FALSE, TRUE, TRUE),
    ('ride_status', 'Ride Lifecycle Statuses', '接送状态', 'Status Perjalanan', 'System-enforced ride workflow states.', '接送行程状态（系统流程锁定）。', TRUE, FALSE, FALSE),
    ('reimb_status', 'Reimbursement Statuses', '报销状态', 'Status Tuntutan', 'System-enforced reimbursement workflow states.', '报销审批与付款状态（系统锁定）。', TRUE, FALSE, FALSE),
    ('reimb_kind', 'Reimbursement Kinds', '报销类别', 'Kategori Tuntutan', 'Claim categories (Grab, mileage, visitor special).', '报销单类别（系统锁定）。', TRUE, FALSE, FALSE),
    ('event_status', 'Event Statuses', '活动状态', 'Status Acara', 'Event publication lifecycle states.', '活动发布与结束状态（系统锁定）。', TRUE, FALSE, FALSE),
    ('settlement_status', 'Settlement Statuses', '费用分摊状态', 'Status Penyelesaian', 'Activity cost-split bill states.', '活动费用分摊账单状态（系统锁定）。', TRUE, FALSE, FALSE),
    ('settlement_share_status', 'Settlement Share Statuses', '分摊缴付状态', 'Status Bahagian Bayaran', 'Individual share payment verification states.', '个人分摊付款核对状态（系统锁定）。', TRUE, FALSE, FALSE),
    ('readiness_status', 'Passenger Readiness', '乘客出发准备状态', 'Kesediaan Penumpang', 'Day-of-ride readiness chips.', '接送当天乘客准备就绪状态（系统锁定）。', TRUE, FALSE, FALSE),
    ('supper_choice', 'Post-Event Supper Choice', '活动后宵夜选择', 'Pilihan Makan Malam', 'Return-trip supper vs direct home options.', '活动结束后是否留步宵夜（系统锁定）。', TRUE, FALSE, FALSE),
    ('notif_category', 'Notification Categories', '通知分类', 'Kategori Notifikasi', 'In-app and push notification categories.', '站内及推送通知分类（系统锁定）。', TRUE, FALSE, FALSE),
    ('notif_priority', 'Notification Priorities', '通知优先级', 'Keutamaan Notifikasi', 'Delivery urgency levels.', '通知送达紧急程度（系统锁定）。', TRUE, FALSE, FALSE),
    ('auth_challenge_kind', 'Auth Challenge Kinds', '认证挑战类型', 'Jenis Cabaran Pengesahan', 'Ephemeral WebAuthn/OAuth/biometric challenge types.', '认证流程挑战类型（系统锁定）。', TRUE, FALSE, FALSE)
ON CONFLICT (group_key) DO NOTHING;

INSERT INTO code_items (group_key, code, label_en, label_zh, label_ms, icon, color_token, sort_order, is_default, is_system, metadata)
VALUES
    -- Tier 1: event_kind
    ('event_kind', 'badminton', 'Badminton', '羽毛球', 'Badminton', 'badminton', 'primary', 10, FALSE, FALSE, '{}'::jsonb),
    ('event_kind', 'bowling', 'Bowling', '保龄球', 'Boling', 'bowling', 'info', 20, FALSE, FALSE, '{}'::jsonb),
    ('event_kind', 'kayak', 'Kayaking', '皮划艇', 'Berkayak', 'kayak', 'success', 30, FALSE, FALSE, '{}'::jsonb),
    ('event_kind', 'walk', 'Walk & Fellowship', '散步', 'Berjalan', 'walk', 'warning', 40, FALSE, FALSE, '{}'::jsonb),
    ('event_kind', 'other', 'Other / Fellowship', '其他', 'Lain-lain', 'other', 'neutral', 99, TRUE, FALSE, '{}'::jsonb),

    -- Tier 1: ride_assistance
    ('ride_assistance', 'wheelchair', 'Wheelchair', '需要轮椅空间', 'Kerusi Roda', 'wheelchair', 'warning', 10, FALSE, FALSE, '{}'::jsonb),
    ('ride_assistance', 'stroller', 'Stroller / Child Seat', '婴儿车 / 儿童座椅', 'Kereta Sorong', 'stroller', 'info', 20, FALSE, FALSE, '{}'::jsonb),
    ('ride_assistance', 'oxygen', 'Portable Oxygen', '便携氧气设备', 'Oksigen Mudah Alih', 'oxygen', 'danger', 30, FALSE, FALSE, '{}'::jsonb),
    ('ride_assistance', 'other', 'Other Assistance', '其他协助', 'Bantuan Lain', 'other', 'neutral', 99, FALSE, FALSE, '{}'::jsonb),

    -- Tier 1: vehicle_type
    ('vehicle_type', 'standard', 'Standard Car', '普通轿车', 'Kereta Biasa', 'car', 'primary', 10, TRUE, FALSE, '{}'::jsonb),
    ('vehicle_type', 'other', 'MPV / Van / Other', '休旅车 / 其他车型', 'MPV / Van / Lain', 'van', 'neutral', 20, FALSE, FALSE, '{}'::jsonb),

    -- Tier 1: rider_relationship
    ('rider_relationship', 'parent', 'Parent', '父母', 'Ibu Bapa', '', 'primary', 10, FALSE, FALSE, '{}'::jsonb),
    ('rider_relationship', 'grandparent', 'Grandparent', '祖父母 / 长辈', 'Datuk / Nenek', '', 'primary', 20, FALSE, FALSE, '{}'::jsonb),
    ('rider_relationship', 'spouse', 'Spouse', '配偶', 'Pasangan', '', 'info', 30, FALSE, FALSE, '{}'::jsonb),
    ('rider_relationship', 'child', 'Child', '子女', 'Anak', '', 'info', 40, FALSE, FALSE, '{}'::jsonb),
    ('rider_relationship', 'relative', 'Relative', '亲属', 'Saudara', '', 'neutral', 50, FALSE, FALSE, '{}'::jsonb),
    ('rider_relationship', 'friend', 'Friend / Visitor', '朋友 / 访客', 'Rakan / Pelawat', '', 'success', 60, FALSE, FALSE, '{}'::jsonb),
    ('rider_relationship', 'church_member', 'Church Member', '教会弟兄姐妹', 'Ahli Gereja', '', 'success', 70, FALSE, FALSE, '{}'::jsonb),
    ('rider_relationship', 'other', 'Other', '其他', 'Lain-lain', '', 'neutral', 99, TRUE, FALSE, '{}'::jsonb),

    -- Tier 1: reimb_trip_type
    ('reimb_trip_type', 'standard', 'Standard Trip', '常规行程', 'Perjalanan Biasa', '', 'neutral', 10, TRUE, FALSE, '{}'::jsonb),
    ('reimb_trip_type', 'supper', 'Post-Event Supper', '活动后宵夜', 'Makan Malam Selepas Acara', '', 'info', 20, FALSE, FALSE, '{}'::jsonb),
    ('reimb_trip_type', 'direct_return', 'Direct Return Home', '直接送回', 'Pulang Terus', '', 'primary', 30, FALSE, FALSE, '{}'::jsonb),

    -- Tier 1: reimb_special_reason
    ('reimb_special_reason', 'visitor_pickup', 'Visitor Pickup', '接送新访客', 'Jemput Pelawat', '', 'info', 10, FALSE, FALSE, '{}'::jsonb),
    ('reimb_special_reason', 'emergency_grab', 'Last-Minute Grab', '临时替代 Grab', 'Grab Kecemasan', '', 'warning', 20, FALSE, FALSE, '{}'::jsonb),
    ('reimb_special_reason', 'extra_detour', 'Extra Area Detour', '跨区绕道接送', 'Lencongan Kawasan', '', 'primary', 30, FALSE, FALSE, '{}'::jsonb),
    ('reimb_special_reason', 'other', 'Other Reason', '其他原因', 'Sebab Lain', '', 'neutral', 99, TRUE, FALSE, '{}'::jsonb),

    -- Tier 1: seasonal_theme
    ('seasonal_theme', 'normal', 'Default Theme', '日常主题', 'Tema Biasa', 'sparkles', 'neutral', 10, TRUE, FALSE, '{}'::jsonb),
    ('seasonal_theme', 'christmas', 'Christmas', '圣诞节', 'Krismas', 'snowflake', 'danger', 20, FALSE, FALSE, '{}'::jsonb),
    ('seasonal_theme', 'hari_raya', 'Hari Raya', '开斋节', 'Hari Raya', 'moon-star', 'success', 30, FALSE, FALSE, '{}'::jsonb),
    ('seasonal_theme', 'chinese_new_year', 'Chinese New Year', '农历新年', 'Tahun Baru Cina', 'flame', 'danger', 40, FALSE, FALSE, '{}'::jsonb),
    ('seasonal_theme', 'deepavali', 'Deepavali', '屠妖节', 'Deepavali', 'flower-2', 'warning', 50, FALSE, FALSE, '{}'::jsonb),

    -- Tier 1: supported_lang
    ('supported_lang', 'zh', '中文', '中文', 'Bahasa Cina', '', 'primary', 10, TRUE, FALSE, '{}'::jsonb),
    ('supported_lang', 'en', 'English', 'English', 'Bahasa Inggeris', '', 'neutral', 20, FALSE, FALSE, '{}'::jsonb),
    ('supported_lang', 'ms', 'Bahasa Melayu', '马来文', 'Bahasa Melayu', '', 'neutral', 30, FALSE, FALSE, '{}'::jsonb),

    -- Tier 2: ride_status
    ('ride_status', 'pending_driver', 'Awaiting Driver', '等待司机接单', 'Menunggu Pemandu', '', 'warning', 10, TRUE, TRUE, '{"terminal":false}'::jsonb),
    ('ride_status', 'pending_passenger', 'Awaiting Passenger Reply', '待乘客回复', 'Menunggu Penumpang', '', 'warning', 20, FALSE, TRUE, '{"terminal":false}'::jsonb),
    ('ride_status', 'pending_approval', 'Pending Staff Approval', '待交通组审批', 'Menunggu Kelulusan', '', 'info', 30, FALSE, TRUE, '{"terminal":false}'::jsonb),
    ('ride_status', 'pending_driver_confirm', 'Pending Driver Confirm', '待司机确认改派', 'Menunggu Pengesahan Pemandu', '', 'warning', 40, FALSE, TRUE, '{"terminal":false}'::jsonb),
    ('ride_status', 'confirmed', 'Confirmed', '已确认', 'Disahkan', '', 'success', 50, FALSE, TRUE, '{"terminal":false}'::jsonb),
    ('ride_status', 'in_progress', 'In Progress', '行程中', 'Dalam Perjalanan', '', 'primary', 60, FALSE, TRUE, '{"terminal":false}'::jsonb),
    ('ride_status', 'completed', 'Completed', '已完成', 'Selesai', '', 'success', 70, FALSE, TRUE, '{"terminal":true}'::jsonb),
    ('ride_status', 'cancelled', 'Cancelled', '已取消', 'Dibatalkan', '', 'neutral', 80, FALSE, TRUE, '{"terminal":true}'::jsonb),
    ('ride_status', 'no_show', 'No Show', '乘客未到', 'Tidak Hadir', '', 'danger', 90, FALSE, TRUE, '{"terminal":true}'::jsonb),
    ('ride_status', 'alt_transport', 'Alternative Transport', '已改乘替代交通', 'Pengangkutan Alternatif', '', 'info', 100, FALSE, TRUE, '{"terminal":true}'::jsonb),

    -- Tier 2: reimb_status
    ('reimb_status', 'pending', 'Pending Review', '待审核', 'Menunggu Semakan', '', 'warning', 10, TRUE, TRUE, '{"terminal":false}'::jsonb),
    ('reimb_status', 'returned', 'Returned for Info', '退回补资料', 'Dipulangkan', '', 'warning', 20, FALSE, TRUE, '{"terminal":false}'::jsonb),
    ('reimb_status', 'approved', 'Approved (Unpaid)', '已批准待付款', 'Diluluskan', '', 'info', 30, FALSE, TRUE, '{"terminal":false}'::jsonb),
    ('reimb_status', 'paid', 'Paid', '已付款', 'Dibayar', '', 'success', 40, FALSE, TRUE, '{"terminal":true}'::jsonb),
    ('reimb_status', 'rejected', 'Rejected', '已拒绝', 'Ditolak', '', 'danger', 50, FALSE, TRUE, '{"terminal":true}'::jsonb),

    -- Tier 2: reimb_kind
    ('reimb_kind', 'grab', 'Grab / E-Hailing', 'Grab 车费', 'Grab / E-Hailing', '', 'primary', 10, TRUE, TRUE, '{}'::jsonb),
    ('reimb_kind', 'mileage', 'Driver Mileage', '司机津贴', 'Perbatuan Pemandu', '', 'info', 20, FALSE, TRUE, '{}'::jsonb),
    ('reimb_kind', 'visitor_special', 'Visitor Special', '访客特别接送', 'Khas Pelawat', '', 'warning', 30, FALSE, TRUE, '{}'::jsonb),

    -- Tier 2: event_status
    ('event_status', 'draft', 'Draft', '草稿', 'Draf', '', 'neutral', 10, FALSE, TRUE, '{"terminal":false}'::jsonb),
    ('event_status', 'published', 'Published', '已发布', 'Diterbitkan', '', 'success', 20, TRUE, TRUE, '{"terminal":false}'::jsonb),
    ('event_status', 'finished', 'Finished', '已结束', 'Tamat', '', 'info', 30, FALSE, TRUE, '{"terminal":true}'::jsonb),
    ('event_status', 'cancelled', 'Cancelled', '已取消', 'Dibatalkan', '', 'danger', 40, FALSE, TRUE, '{"terminal":true}'::jsonb),

    -- Tier 2: settlement_status
    ('settlement_status', 'draft', 'Draft', '草稿', 'Draf', '', 'neutral', 10, TRUE, TRUE, '{"terminal":false}'::jsonb),
    ('settlement_status', 'published', 'Published', '已发布', 'Diterbitkan', '', 'info', 20, FALSE, TRUE, '{"terminal":false}'::jsonb),
    ('settlement_status', 'closed', 'Closed', '已结账', 'Ditutup', '', 'success', 30, FALSE, TRUE, '{"terminal":true}'::jsonb),

    -- Tier 2: settlement_share_status
    ('settlement_share_status', 'unpaid', 'Unpaid', '未付款', 'Belum Dibayar', '', 'warning', 10, TRUE, TRUE, '{}'::jsonb),
    ('settlement_share_status', 'pending', 'Pending Verification', '待核实', 'Menunggu Pengesahan', '', 'info', 20, FALSE, TRUE, '{}'::jsonb),
    ('settlement_share_status', 'confirmed', 'Confirmed', '已确认', 'Disahkan', '', 'success', 30, FALSE, TRUE, '{}'::jsonb),
    ('settlement_share_status', 'needs_info', 'Needs Info', '需补充资料', 'Perlu Maklumat', '', 'danger', 40, FALSE, TRUE, '{}'::jsonb),

    -- Tier 2: readiness_status
    ('readiness_status', 'unconfirmed', 'Unconfirmed', '未确认', 'Belum Disahkan', '', 'neutral', 10, TRUE, TRUE, '{"delay_mins":0}'::jsonb),
    ('readiness_status', 'ready', 'Ready on Time', '已准备好', 'Sedia Tepat Masa', '', 'success', 20, FALSE, TRUE, '{"delay_mins":0}'::jsonb),
    ('readiness_status', 'delayed_5m', 'Need 5 Mins', '需稍等 5 分钟', 'Lewat 5 Minit', '', 'warning', 30, FALSE, TRUE, '{"delay_mins":5}'::jsonb),
    ('readiness_status', 'delayed_10m', 'Need 10 Mins', '需稍等 10 分钟', 'Lewat 10 Minit', '', 'warning', 40, FALSE, TRUE, '{"delay_mins":10}'::jsonb),
    ('readiness_status', 'unable_to_join', 'Unable to Join', '今天无法出行', 'Tidak Dapat Hadir', '', 'danger', 50, FALSE, TRUE, '{"delay_mins":0}'::jsonb),

    -- Tier 2: supper_choice
    ('supper_choice', 'unspecified', 'Undecided', '尚未决定', 'Belum Dipilih', '', 'neutral', 10, TRUE, TRUE, '{}'::jsonb),
    ('supper_choice', 'supper', 'Joining Supper', '参加宵夜', 'Sertai Makan Malam', '', 'info', 20, FALSE, TRUE, '{}'::jsonb),
    ('supper_choice', 'direct_home', 'Direct Home', '直接回家', 'Pulang Terus', '', 'primary', 30, FALSE, TRUE, '{}'::jsonb),

    -- Tier 2: notif_category
    ('notif_category', 'ride', 'Rides', '接送通知', 'Perjalanan', '', 'primary', 10, FALSE, TRUE, '{}'::jsonb),
    ('notif_category', 'event', 'Events', '活动通知', 'Acara', '', 'info', 20, FALSE, TRUE, '{}'::jsonb),
    ('notif_category', 'cost', 'Costs & Bills', '费用分摊', 'Kos & Bil', '', 'warning', 30, FALSE, TRUE, '{}'::jsonb),
    ('notif_category', 'help', 'Help Desk', '帮助中心', 'Bantuan', '', 'info', 40, FALSE, TRUE, '{}'::jsonb),
    ('notif_category', 'announcement', 'Announcements', '公告', 'Pengumuman', '', 'primary', 50, FALSE, TRUE, '{}'::jsonb),
    ('notif_category', 'family', 'Family', '家庭成员', 'Keluarga', '', 'success', 60, FALSE, TRUE, '{}'::jsonb),
    ('notif_category', 'admin', 'Administration', '管理提醒', 'Pentadbiran', '', 'danger', 70, FALSE, TRUE, '{}'::jsonb),
    ('notif_category', 'chat', 'Trip Chat', '行程聊天', 'Sembang Perjalanan', '', 'info', 80, FALSE, TRUE, '{}'::jsonb),
    ('notif_category', 'general', 'General', '一般通知', 'Umum', '', 'neutral', 99, TRUE, TRUE, '{}'::jsonb),

    -- Tier 2: notif_priority
    ('notif_priority', 'urgent', 'Urgent', '紧急', 'Segera', '', 'danger', 10, FALSE, TRUE, '{}'::jsonb),
    ('notif_priority', 'normal', 'Normal', '普通', 'Biasa', '', 'primary', 20, TRUE, TRUE, '{}'::jsonb),
    ('notif_priority', 'low', 'Low', '低', 'Rendah', '', 'neutral', 30, FALSE, TRUE, '{}'::jsonb),

    -- Tier 2: auth_challenge_kind
    ('auth_challenge_kind', 'reg', 'Passkey Registration', '通行密钥注册', 'Daftar Passkey', '', 'primary', 10, FALSE, TRUE, '{}'::jsonb),
    ('auth_challenge_kind', 'auth', 'Passkey Sign-In', '通行密钥登录', 'Log Masuk Passkey', '', 'primary', 20, FALSE, TRUE, '{}'::jsonb),
    ('auth_challenge_kind', 'reauth', 'Passkey Re-auth', '通行密钥二次验证', 'Pengesahan Semula', '', 'info', 30, FALSE, TRUE, '{}'::jsonb),
    ('auth_challenge_kind', 'bio_reg', 'Biometric Enrollment', '生物识别绑定', 'Daftar Biometrik', '', 'primary', 40, FALSE, TRUE, '{}'::jsonb),
    ('auth_challenge_kind', 'bio_login', 'Biometric Sign-In', '生物识别登录', 'Log Masuk Biometrik', '', 'primary', 50, FALSE, TRUE, '{}'::jsonb),
    ('auth_challenge_kind', 'bio_reauth', 'Biometric Re-auth', '生物识别二次验证', 'Semak Biometrik', '', 'info', 60, FALSE, TRUE, '{}'::jsonb),
    ('auth_challenge_kind', 'google_totp', 'Google + TOTP Challenge', 'Google + 双重验证', 'Google + TOTP', '', 'info', 70, FALSE, TRUE, '{}'::jsonb),
    ('auth_challenge_kind', 'passkey_reset', 'Passkey Reset', '重置通行密钥', 'Tetap Semula Passkey', '', 'warning', 80, FALSE, TRUE, '{}'::jsonb),
    ('auth_challenge_kind', 'google_native', 'Native Google Sign-In', '原生 Google 登录', 'Google Natif', '', 'primary', 90, FALSE, TRUE, '{}'::jsonb)
ON CONFLICT (group_key, code) DO NOTHING;

-- Validate any composite Code Setup FKs left NOT VALID during schema replay before code_items existed.
DO $$
DECLARE
    pair record;
BEGIN
    FOR pair IN
        SELECT * FROM (
            VALUES
                ('events', 'fk_events_kind_code'),
                ('rides', 'fk_rides_assistance_code'),
                ('vehicles', 'fk_vehicles_type_code'),
                ('reimbursements', 'fk_reimbursements_trip_type_code')
        ) AS t(tbl, cname)
    LOOP
        IF EXISTS (
            SELECT 1 FROM pg_constraint
            WHERE conrelid = pair.tbl::regclass AND conname = pair.cname AND NOT convalidated
        ) THEN
            BEGIN
                EXECUTE format('ALTER TABLE %I VALIDATE CONSTRAINT %I', pair.tbl, pair.cname);
            EXCEPTION WHEN foreign_key_violation THEN
                RAISE WARNING 'rows in % break %: new rows checked, existing ones need review', pair.tbl, pair.cname;
            END;
        END IF;
    END LOOP;
END $$;

-- 3. Typed setting definitions & feature flags
INSERT INTO setting_definitions (key, category, value_type, code_group, default_value, min_val, max_val, is_public, label_en, label_zh, description_en, description_zh, sort_order)
VALUES
    ('audit_retention_days', 'retention', 'int', NULL, '730', 30, 3650, FALSE, 'Audit Log Retention (Days)', '审计日志保留天数', 'Days to keep staff and security audit trail entries.', '保留操作审计日志的天数（30–3650）。', 10),
    ('chat_retention_days', 'retention', 'int', NULL, '180', 7, 3650, FALSE, 'Trip Chat Retention (Days)', '行程聊天保留天数', 'Days after trip completion before trip chat messages are purged.', '行程结束后保留聊天记录的天数（7–3650）。', 20),
    ('inactive_account_retention_days', 'retention', 'int', NULL, '0', 0, 3650, FALSE, 'Inactive Account Retention (Days)', '长期未用账号保留天数', '0 disables auto-scrubbing; otherwise 90–3650 days.', '设为 0 表示不自动清理；否则为 90–3650 天。', 30),
    ('ride_history_retention_days', 'retention', 'int', NULL, '0', 0, 3650, FALSE, 'Ride History Retention (Days)', '历史接送记录保留天数', '0 keeps all completed history; otherwise 90–3650 days.', '设为 0 表示永久保留；否则为 90–3650 天。', 40),
    ('max_live_drivers', 'operations', 'int', NULL, '10', 1, 100, FALSE, 'Max Concurrent Live Drivers', '同时实时定位司机上限', 'Maximum number of drivers actively sharing live GPS simultaneously.', '同一时间允许开启实时位置共享的司机上限。', 50),
    ('session_timeout_mins', 'security', 'int', NULL, '15', 0, 1440, FALSE, 'Default Session Auto-Lock (Mins)', '默认空闲锁定时间（分钟）', 'Inactivity minutes before auto-lock (0 disables).', '无操作自动锁定屏幕的分钟数（0 为关闭）。', 60),
    ('seasonal_theme', 'appearance', 'code', 'seasonal_theme', 'normal', NULL, NULL, TRUE, 'Seasonal UI Theme', '全站节日主题', 'Active church-wide visual theme.', '当前启用的全站节日视觉主题。', 70),
    ('timezone', 'system', 'text', NULL, 'Asia/Kuala_Lumpur', NULL, NULL, FALSE, 'Application Timezone', '系统时区', 'IANA timezone matching APP_TIMEZONE.', '与服务器 APP_TIMEZONE 一致的 IANA 时区。', 80),
    ('max_reimbursement_cents', 'operations', 'int', NULL, '50000', 1000, 500000, FALSE, 'Max Single Reimbursement (Cents)', '单笔报销金额上限（分）', 'Maximum allowed amount in cents for a single member reimbursement claim.', '会员单笔报销申请的最高金额（单位：分，50000 = RM 500）。', 90)
ON CONFLICT (key) DO NOTHING;

INSERT INTO feature_flags (flag_key, enabled, label_en, label_zh, description_en, description_zh)
VALUES
    ('feature.post_event_reimb', TRUE, 'Post-Event Driver Dispersal Claims', '活动后司机送回批量报销', 'Allow event leads to submit post-event driver dispersal mileage/supper claims.', '允许活动负责人提交活动后司机送回津贴报销。'),
    ('feature.visitor_passes', TRUE, 'One-Time Visitor Ride Passes', '一次性访客乘车链接', 'Allow members to generate capability links for non-member visitors.', '允许会员为非会员访客生成一次性接送链接。'),
    ('feature.auto_arrange', TRUE, 'Auto-Arrange Event Transport', '活动交通自动编排', 'Enable accessibility-aware automatic driver-to-rider pairing on the planning board.', '在交通规划板启用自动编排匹配。'),
    ('feature.live_gps', TRUE, 'Live Trip GPS Sharing', '实时行程位置共享', 'Allow drivers and riders to share live GPS coordinates during active trips.', '允许司机与乘客在行程进行中共享实时定位。'),
    ('feature.recurring_schedules', TRUE, 'Recurring Driver Schedules', '周期性司机排班', 'Allow drivers to configure weekly recurring availability schedules.', '允许义工司机设置每周固定出车时段。'),
    ('feature.proxy_riders', TRUE, 'Proxy Rider Bookings', '代他人预约接送', 'Allow members to book rides on behalf of elderly or family proxy riders.', '允许会员为长辈或亲友代订接送。')
ON CONFLICT (flag_key) DO NOTHING;

-- 4. Declarative workflow transition matrix
INSERT INTO workflow_transitions
    (workflow_key, from_status, to_status, required_perm, requires_reason, auto_notify, description_en, description_zh)
VALUES
    -- Ride lifecycle
    ('ride', 'pending_driver', 'pending_passenger', 'drive.create', FALSE, TRUE, 'Driver offers to drive passenger', '司机发出接送邀请'),
    ('ride', 'pending_driver', 'pending_driver_confirm', 'admin_plan.update', FALSE, TRUE, 'Staff assigns driver on planning board', '交通组指派司机等待确认'),
    ('ride', 'pending_driver', 'confirmed', 'admin_rides.update', FALSE, TRUE, 'Staff confirms ride directly', '交通组直接确认接送'),
    ('ride', 'pending_driver', 'alt_transport', 'admin_rides.update', TRUE, TRUE, 'Staff arranges alternative transport (Grab)', '交通组改派替代交通'),
    ('ride', 'pending_driver', 'cancelled', 'rides.delete', FALSE, TRUE, 'Passenger, staff, or expiry cancels request', '乘客、职员或系统超时取消'),

    ('ride', 'pending_passenger', 'pending_approval', 'rides.update', FALSE, TRUE, 'Passenger accepts driver offer', '乘客接受司机邀请'),
    ('ride', 'pending_passenger', 'pending_driver', 'rides.update', FALSE, TRUE, 'Passenger declines or driver withdraws', '乘客婉拒或司机撤回'),
    ('ride', 'pending_passenger', 'pending_driver_confirm', 'admin_plan.update', FALSE, TRUE, 'Staff reassigns driver', '交通组改派司机'),
    ('ride', 'pending_passenger', 'confirmed', 'admin_rides.update', FALSE, TRUE, 'Staff confirms ride', '交通组确认接送'),
    ('ride', 'pending_passenger', 'alt_transport', 'admin_rides.update', TRUE, TRUE, 'Staff switches to alternative transport', '交通组改派替代交通'),
    ('ride', 'pending_passenger', 'cancelled', 'rides.delete', FALSE, TRUE, 'Ride cancelled before confirmation', '确认前取消接送'),

    ('ride', 'pending_approval', 'confirmed', 'admin_rides.update', FALSE, TRUE, 'Transport staff approves matched ride', '交通组批准接送配对'),
    ('ride', 'pending_approval', 'pending_driver', 'admin_rides.update', TRUE, TRUE, 'Staff returns ride or driver withdraws', '退回重派或司机退出'),
    ('ride', 'pending_approval', 'pending_driver_confirm', 'admin_rides.update', FALSE, TRUE, 'Staff reassigns to another driver', '交通组改派其他司机'),
    ('ride', 'pending_approval', 'alt_transport', 'admin_rides.update', TRUE, TRUE, 'Staff switches to alternative transport', '交通组改派替代交通'),
    ('ride', 'pending_approval', 'cancelled', 'rides.delete', FALSE, TRUE, 'Ride cancelled during approval', '审批期间取消'),

    ('ride', 'pending_driver_confirm', 'confirmed', 'drive.update', FALSE, TRUE, 'Assigned driver confirms assignment', '司机确认接单'),
    ('ride', 'pending_driver_confirm', 'pending_driver', 'drive.update', FALSE, TRUE, 'Driver declines or staff unassigns', '司机退出或取消指派'),
    ('ride', 'pending_driver_confirm', 'alt_transport', 'admin_rides.update', TRUE, TRUE, 'Staff switches to alternative transport', '交通组改派替代交通'),
    ('ride', 'pending_driver_confirm', 'cancelled', 'rides.delete', FALSE, TRUE, 'Ride cancelled while awaiting driver confirm', '待司机确认期间取消'),

    ('ride', 'confirmed', 'in_progress', 'drive.update', FALSE, TRUE, 'Driver departs for trip', '司机出发开始行程'),
    ('ride', 'confirmed', 'pending_driver', 'drive.update', TRUE, TRUE, 'Driver withdraws or staff unassigns confirmed ride', '司机退出或交通组退回'),
    ('ride', 'confirmed', 'pending_driver_confirm', 'admin_rides.update', FALSE, TRUE, 'Staff reassigns confirmed ride', '交通组重新指派司机'),
    ('ride', 'confirmed', 'alt_transport', 'admin_rides.update', TRUE, TRUE, 'Staff switches confirmed ride to alternative transport', '改派替代交通'),
    ('ride', 'confirmed', 'no_show', 'drive.update', FALSE, TRUE, 'Passenger marked no-show', '标记乘客未到'),
    ('ride', 'confirmed', 'cancelled', 'rides.delete', FALSE, TRUE, 'Confirmed ride cancelled', '已确认行程取消'),

    ('ride', 'in_progress', 'completed', 'drive.update', FALSE, TRUE, 'Driver completes trip', '司机完成行程'),
    ('ride', 'in_progress', 'no_show', 'drive.update', FALSE, TRUE, 'Passenger no-show at pickup', '上车点未见乘客'),
    ('ride', 'in_progress', 'cancelled', 'rides.update', FALSE, TRUE, 'Passenger unable to join before pickup', '接载前乘客取消'),
    ('ride', 'in_progress', 'pending_driver', 'admin_rides.update', TRUE, TRUE, 'Staff unassigns in-progress ride', '职员退回进行中行程'),
    ('ride', 'in_progress', 'pending_driver_confirm', 'admin_rides.update', FALSE, TRUE, 'Staff reassigns in-progress ride', '职员改派进行中行程'),
    ('ride', 'in_progress', 'confirmed', 'admin_rides.update', FALSE, TRUE, 'Staff reverts in-progress ride to confirmed', '职员恢复为已确认'),
    ('ride', 'in_progress', 'alt_transport', 'admin_rides.update', TRUE, TRUE, 'Staff switches to alternative transport', '改派替代交通'),

    ('ride', 'alt_transport', 'pending_driver', 'admin_rides.update', FALSE, TRUE, 'Reopen ride for volunteer driver', '重新开放给义工司机'),
    ('ride', 'alt_transport', 'pending_driver_confirm', 'admin_rides.update', FALSE, TRUE, 'Reassign to volunteer driver', '重新指派给义工司机'),
    ('ride', 'alt_transport', 'cancelled', 'admin_rides.delete', FALSE, TRUE, 'Cancel alternative transport ride', '取消替代交通行程'),

    -- Reimbursement lifecycle
    ('reimbursement', 'pending', 'approved', 'admin_reimb_review.update', FALSE, TRUE, 'Transport approves reimbursement claim', '交通组批准报销申请'),
    ('reimbursement', 'pending', 'returned', 'admin_reimb_review.update', TRUE, TRUE, 'Transport returns claim for correction', '退回补交资料'),
    ('reimbursement', 'pending', 'rejected', 'admin_reimb_review.update', TRUE, TRUE, 'Transport rejects claim or event cancelled', '拒绝报销申请'),
    ('reimbursement', 'returned', 'pending', 'reimbursements.update', FALSE, TRUE, 'Member resubmits returned claim', '会员修正后重新提交'),
    ('reimbursement', 'returned', 'rejected', 'admin_reimb_review.update', TRUE, TRUE, 'Staff rejects returned claim', '职员拒绝退回中的申请'),
    ('reimbursement', 'approved', 'paid', 'admin_reimb_pay.update', FALSE, TRUE, 'Finance records payout', '财务完成付款登记'),
    ('reimbursement', 'approved', 'rejected', 'admin_events.update', TRUE, TRUE, 'Claim rejected on event cancellation', '因活动取消而作废'),

    -- Event lifecycle
    ('event', 'draft', 'published', 'events.update', FALSE, TRUE, 'Organiser publishes event', '负责人发布活动'),
    ('event', 'draft', 'cancelled', 'events.delete', FALSE, FALSE, 'Organiser cancels draft event', '取消草稿活动'),
    ('event', 'published', 'draft', 'events.update', FALSE, FALSE, 'Organiser unpublishes event without signups', '撤回为草稿'),
    ('event', 'published', 'finished', 'events.update', FALSE, TRUE, 'Organiser marks event finished', '标记活动已结束'),
    ('event', 'published', 'cancelled', 'events.delete', FALSE, TRUE, 'Organiser cancels published event', '取消已发布活动'),

    -- Settlement lifecycle
    ('settlement', 'draft', 'published', 'settlements.update', FALSE, TRUE, 'Organiser publishes cost split bill', '发布活动费用分摊'),
    ('settlement', 'published', 'closed', 'settlements.update', FALSE, TRUE, 'Organiser closes settled bill', '全部核实后结账关闭'),

    -- Settlement share lifecycle
    ('settlement_share', 'unpaid', 'pending', 'costs.update', FALSE, TRUE, 'Member submits payment proof', '会员提交转账证明'),
    ('settlement_share', 'unpaid', 'confirmed', 'settlements.update', FALSE, TRUE, 'Organiser marks share paid/confirmed', '负责人确认收款'),
    ('settlement_share', 'unpaid', 'needs_info', 'settlements.update', TRUE, TRUE, 'Organiser requests payment info', '负责人要求补充资料'),
    ('settlement_share', 'pending', 'confirmed', 'settlements.update', FALSE, TRUE, 'Organiser confirms payment proof', '负责人核实付款成功'),
    ('settlement_share', 'pending', 'needs_info', 'settlements.update', TRUE, TRUE, 'Organiser flags payment proof for info', '付款证明需补充说明'),
    ('settlement_share', 'pending', 'unpaid', 'settlements.update', FALSE, FALSE, 'Organiser resets share to unpaid', '重置为未付款'),
    ('settlement_share', 'needs_info', 'pending', 'costs.update', FALSE, TRUE, 'Member resubmits payment proof', '会员重新提交证明'),
    ('settlement_share', 'needs_info', 'confirmed', 'settlements.update', FALSE, TRUE, 'Organiser confirms after clarification', '核实后确认收款'),
    ('settlement_share', 'needs_info', 'unpaid', 'settlements.update', FALSE, FALSE, 'Reset share to unpaid', '重置为未付款'),
    ('settlement_share', 'confirmed', 'needs_info', 'settlements.update', TRUE, TRUE, 'Reopen share on bill revision', '账单修订需补差额'),
    ('settlement_share', 'confirmed', 'pending', 'settlements.update', FALSE, FALSE, 'Re-verify share on revision', '账单修订重审'),
    ('settlement_share', 'confirmed', 'unpaid', 'settlements.update', FALSE, FALSE, 'Mark share unpaid after revision', '账单修订后待补缴'),

    -- Draft lifecycles
    ('event_plan_draft', 'draft', 'pending_approval', 'admin_plan.update', FALSE, TRUE, 'Submit plan draft for lead approval', '提交规划草稿待批'),
    ('event_plan_draft', 'draft', 'approved', 'admin_plan.update', FALSE, TRUE, 'Lead approves plan draft', '组长批准规划草稿'),
    ('event_plan_draft', 'draft', 'superseded', 'admin_plan.update', FALSE, FALSE, 'Superseded by another approved plan', '被其他已批准草稿取代'),
    ('event_plan_draft', 'returned', 'draft', 'admin_plan.update', FALSE, FALSE, 'Editor resumes returned draft', '重新编辑退回的草稿'),
    ('event_plan_draft', 'returned', 'pending_approval', 'admin_plan.update', FALSE, TRUE, 'Resubmit returned draft for approval', '重新提交审批'),
    ('event_plan_draft', 'returned', 'approved', 'admin_plan.update', FALSE, TRUE, 'Lead approves returned draft', '组长直接批准'),
    ('event_plan_draft', 'returned', 'superseded', 'admin_plan.update', FALSE, FALSE, 'Superseded by another approved plan', '被其他已批准草稿取代'),
    ('event_plan_draft', 'pending_approval', 'approved', 'admin_plan.update', FALSE, TRUE, 'Traffic lead approves draft', '交通组长批准规划'),
    ('event_plan_draft', 'pending_approval', 'returned', 'admin_plan.update', TRUE, TRUE, 'Traffic lead returns draft for edits', '退回修改'),
    ('event_plan_draft', 'pending_approval', 'draft', 'admin_plan.update', FALSE, FALSE, 'Recall submitted draft to editing', '撤回继续编辑'),
    ('event_plan_draft', 'pending_approval', 'superseded', 'admin_plan.update', FALSE, FALSE, 'Superseded by another approved plan', '被其他已批准草稿取代'),

    ('ride_change_draft', 'draft', 'pending_approval', 'admin_rides.update', FALSE, TRUE, 'Submit ride change draft for approval', '提交单程变更草稿待批'),
    ('ride_change_draft', 'draft', 'approved', 'admin_rides.update', FALSE, TRUE, 'Lead approves ride change draft', '组长批准变更草稿'),
    ('ride_change_draft', 'draft', 'superseded', 'admin_rides.update', FALSE, FALSE, 'Superseded by newer change', '已被新变更取代'),
    ('ride_change_draft', 'returned', 'draft', 'admin_rides.update', FALSE, FALSE, 'Resume returned ride change draft', '继续编辑退回草稿'),
    ('ride_change_draft', 'returned', 'pending_approval', 'admin_rides.update', FALSE, TRUE, 'Resubmit returned change draft', '重新提交审批'),
    ('ride_change_draft', 'returned', 'approved', 'admin_rides.update', FALSE, TRUE, 'Lead approves returned change draft', '组长直接批准'),
    ('ride_change_draft', 'returned', 'superseded', 'admin_rides.update', FALSE, FALSE, 'Superseded by newer change', '已被新变更取代'),
    ('ride_change_draft', 'pending_approval', 'approved', 'admin_rides.update', FALSE, TRUE, 'Lead approves ride change draft', '组长批准单程变更'),
    ('ride_change_draft', 'pending_approval', 'returned', 'admin_rides.update', TRUE, TRUE, 'Lead returns ride change draft', '退回修改'),
    ('ride_change_draft', 'pending_approval', 'draft', 'admin_rides.update', FALSE, FALSE, 'Recall ride change draft', '撤回修改'),
    ('ride_change_draft', 'pending_approval', 'superseded', 'admin_rides.update', FALSE, FALSE, 'Superseded by newer change', '已被新变更取代'),

    -- Help tickets & account recovery
    ('help_ticket', 'open', 'answered', 'admin_help.update', FALSE, TRUE, 'Staff replies to ticket', '职员已回复求助'),
    ('help_ticket', 'open', 'closed', 'help.update', FALSE, TRUE, 'Ticket closed', '求助已结案'),
    ('help_ticket', 'answered', 'open', 'help.update', FALSE, TRUE, 'Member replies / reopens ticket', '会员跟进重新开启'),
    ('help_ticket', 'answered', 'closed', 'help.update', FALSE, TRUE, 'Ticket resolved and closed', '问题已解决并结案'),
    ('help_ticket', 'closed', 'open', 'help.update', FALSE, TRUE, 'Reopen closed ticket', '重新开启已结案求助'),

    ('recovery_request', 'pending', 'awaiting_second', 'admin_recovery.update', FALSE, TRUE, 'First admin approves recovery', '首位管理员初审通过'),
    ('recovery_request', 'pending', 'approved', 'admin_recovery.update', FALSE, TRUE, 'Recovery approved', '账号找回已批准'),
    ('recovery_request', 'pending', 'rejected', 'admin_recovery.update', TRUE, TRUE, 'Recovery rejected', '账号找回被拒绝'),
    ('recovery_request', 'pending', 'superseded', 'admin_recovery.update', FALSE, FALSE, 'Superseded by newer approved recovery', '被新批准请求取代'),
    ('recovery_request', 'awaiting_second', 'approved', 'admin_recovery.update', FALSE, TRUE, 'Second admin approves recovery', '第二位管理员复核通过'),
    ('recovery_request', 'awaiting_second', 'rejected', 'admin_recovery.update', TRUE, TRUE, 'Second admin rejects recovery', '第二位管理员拒绝'),
    ('recovery_request', 'awaiting_second', 'superseded', 'admin_recovery.update', FALSE, FALSE, 'Superseded by newer approved recovery', '被新批准请求取代')
ON CONFLICT (workflow_key, from_status, to_status) DO NOTHING;

-- 5. Canonical pickup & service areas (IDs 1..=5 default fare areas, 6..=13 PJ/KL areas)
INSERT INTO areas (name, active, demo_batch)
SELECT name, active, NULL
FROM (
    VALUES
        ('UT', 1::bigint),
        ('Sec 17', 1::bigint),
        ('UM', 1::bigint),
        ('KK', 1::bigint),
        ('Pacific/RM', 1::bigint),
        ('八打灵再也 PJ', 1::bigint),
        ('SS2', 1::bigint),
        ('新市', 1::bigint),
        ('梳邦再也', 1::bigint),
        ('白沙罗', 1::bigint),
        ('蒲种', 1::bigint),
        ('吉隆坡市中心', 1::bigint),
        ('Kelana Jaya', 1::bigint)
) AS seed(name, active)
WHERE NOT EXISTS (SELECT 1 FROM areas)
ON CONFLICT (name) DO NOTHING;

-- 6. Canonical built-in groups (IDs 1..=4: all-members, youth, sports, visitor)
INSERT INTO groups (name, description, is_all, demo_batch)
VALUES
    ('全体会员', '所有获批准的会员', 1, NULL),
    ('青年团契', 'PJ State CMC 青年团契', 0, NULL),
    ('运动兴趣小组', '羽球、保龄球、皮划艇与散步', 0, NULL)
ON CONFLICT (name) DO NOTHING;

INSERT INTO groups (name, description, is_visitor, demo_batch)
VALUES ('访客', '会员带来的访客', 1, NULL)
ON CONFLICT (name) DO UPDATE SET is_visitor = 1;

-- 7. Starter member & staff workflow guides (editable in-app; operator edits kept)
INSERT INTO guide_workflows (slug, title_zh, title_en, summary_zh, summary_en, audience, steps, sort_order, published, updated_at)
VALUES
    ('plan-transport', '为活动安排交通', 'Plan transport for an event', '从报名到当天实况，完整走一遍交通安排流程。', 'Walk through arranging rides for an event, from sign-ups to the live map.', 'staff', '[{"title_en":"Find the event","title_zh":"找到活动","body_en":"Open Events and pick the service or activity that needs transport.","body_zh":"打开「活动」页，选择需要安排交通的聚会或活动。","link":"/events/*"},{"title_en":"Open the planning board","title_zh":"打开交通规划板","body_en":"From the event, open Plan transport. Review demand by area, auto-arrange or assign drivers manually, then save.","body_zh":"在活动里进入「规划交通」。按区域查看需求，自动编排或手动指派司机后保存。","link":"/admin/events/*/plan"},{"title_en":"Watch it run on the day","title_zh":"当天跟踪","body_en":"On the day, use the live map to follow drivers sharing GPS and react to delays.","body_zh":"活动当天通过实时地图查看共享位置的司机，及时处理延误。","link":"/admin/live"}]'::jsonb, 0, TRUE, app_now()),
    ('review-reimbursements', '审核与支付报销', 'Review and pay reimbursements', '交通组先审核，财务再记录付款。', 'Transport reviews claims first; finance records the payout.', 'staff', '[{"title_en":"Review the queue","title_zh":"审核队列","body_en":"Open the reimbursement review page. Check the claim and receipt, then approve, return or reject.","body_zh":"打开报销审核页。核对申请与收据，然后批准、退回或拒绝。","link":"/admin/reimbursements"},{"title_en":"Record the payout","title_zh":"记录付款","body_en":"Approved claims move to the payment queue. After transferring, record the payout with the reference.","body_zh":"已批准的申请进入付款队列。转账后记录付款及凭据编号。","link":"/admin/reimbursements"}]'::jsonb, 1, TRUE, app_now()),
    ('send-announcement', '发布通知', 'Send an announcement', '向全体或指定群体发送重要通知。', 'Send an important notice to everyone or a chosen group.', 'staff', '[{"title_en":"Compose it","title_zh":"撰写通知","body_en":"Open Announcements, write a bilingual title and body, and choose the audience.","body_zh":"打开「通知」，填写中英文标题与内容，并选择接收群体。","link":"/admin/announcements"},{"title_en":"Members get notified","title_zh":"会员收到通知","body_en":"Members see it under Notifications with a badge; urgent notices can also trigger reminders.","body_zh":"会员会在「通知」页看到并显示角标；重要通知还会触发提醒。","link":"/admin/announcements"}]'::jsonb, 2, TRUE, app_now()),
    ('manage-members', '管理会员', 'Manage members', '审批新会员、设置小组、停用或恢复账号。', 'Approve members, set groups, and disable or restore accounts.', 'staff', '[{"title_en":"The directory","title_zh":"会员名录","body_en":"Open Members to see everyone with contact details. Approve pending applicants, disable or restore accounts, and set groups.","body_zh":"打开「会员」查看名录与联系方式。审批待定申请人、停用或恢复账号、调整群体。","link":"/admin/members"}]'::jsonb, 3, TRUE, app_now()),
    ('work-help-desk', '处理帮助中心求助', 'Work the help desk', '跟进会员在帮助中心提出的问题。', 'Follow up on questions members raise in the help centre.', 'staff', '[{"title_en":"See every request","title_zh":"查看全部求助","body_en":"Open the Help centre and switch to All requests. Open status means the member is waiting.","body_zh":"打开「帮助中心」并切换到「全部求助」。open 状态表示会员仍在等待。","link":"/help"},{"title_en":"Reply and close","title_zh":"回复并结案","body_en":"Reply in the ticket thread, then close it once resolved. Closed tickets stay readable.","body_zh":"在对话中回复会员，问题解决后结案。已结案的求助仍可查看。","link":"/help"}]'::jsonb, 4, TRUE, app_now()),
    ('audit-settings', '查看审计日志', 'Read the audit log', '查看谁做了什么，可筛选并导出。', 'See who did what, filter it and export it.', 'staff', '[{"title_en":"The audit log","title_zh":"审计日志","body_en":"Open Audit to see who did what, with filters and CSV export. Retention follows the configured window.","body_zh":"打开「审计」查看操作记录，可筛选并导出 CSV。保存期限按配置执行。","link":"/admin/audit"}]'::jsonb, 5, TRUE, app_now()),
    ('getting-started', '开始使用', 'Getting started', '从邀请注册到保护账号与找回账号。', 'Accept an invitation, set up your account and recover access.', 'member', '[{"title_en":"Accept your invite","title_zh":"接受邀请","body_en":"Open your invitation, register a passkey, sign in and accept the terms.","body_zh":"打开邀请链接、登记通行密钥、登录并接受条款。","link":""},{"title_en":"Set up and recover your account","title_zh":"设置及找回账号","body_en":"Check your profile and language, add a passkey and configure 2FA. If you lose access, request recovery and wait for staff approval.","body_zh":"检查个人资料和语言，添加通行密钥并设置双重验证；若无法登录，请申请找回并等待职员审批。","link":"/me"}]'::jsonb, 6, TRUE, app_now()),
    ('request-a-ride', '申请接送', 'Request a ride', '为自己或代他人申请接送，也可关联活动。', 'Request a ride for yourself or someone else, and link it to an event.', 'member', '[{"title_en":"Create a ride request","title_zh":"新增接送申请","body_en":"Choose pickup, destination and time. Enter the proxy rider''s details when requesting for someone else.","body_zh":"填写上车点、目的地和时间；代他人申请时填写代乘者资料。","link":"/rides/new"},{"title_en":"Link an event","title_zh":"关联活动","body_en":"Select the related event so organisers can coordinate transport.","body_zh":"选择相关活动，方便负责人统筹交通。","link":"/rides/new"}]'::jsonb, 7, TRUE, app_now()),
    ('track-your-ride', '跟进行程', 'Track your ride', '回应司机安排、查看准备状态、分享位置、聊天或取消。', 'Respond to a driver, check readiness, share location, chat or cancel.', 'member', '[{"title_en":"Respond and get ready","title_zh":"回应并准备","body_en":"Open your ride to accept or decline the driver and confirm your readiness.","body_zh":"打开行程接受或拒绝司机安排，并确认已准备好。","link":"/rides"},{"title_en":"Coordinate or cancel","title_zh":"联系或取消","body_en":"Share your location when asked, use ride chat for updates and cancel promptly if plans change.","body_zh":"按需要分享位置，用行程聊天更新情况；计划有变时尽早取消。","link":"/rides/*"}]'::jsonb, 8, TRUE, app_now()),
    ('volunteer-driving', '义务驾驶', 'Volunteer driving', '登记司机资料、接单并完成行程。', 'Set up your driver profile, claim rides and complete trips.', 'member', '[{"title_en":"Set up and claim","title_zh":"设置资料并接单","body_en":"Add your vehicle and available seats in Profile, then choose a ride in Drive. Confirm any reassignment before setting off.","body_zh":"在个人资料填写车辆和座位，再到「驾驶」选择行程；重新指派后须先确认。","link":"/drive"},{"title_en":"Complete or withdraw","title_zh":"完成或退出","body_en":"Start the trip, mark pickup and complete it. Report delays, gate issues or no-shows in chat; withdraw early if unable to drive.","body_zh":"开始行程、标记接载并完成；延误、门禁或乘客未到请在聊天说明，无法驾驶时尽早退出。","link":"/drive"}]'::jsonb, 9, TRUE, app_now()),
    ('join-events', '参加活动', 'Join events', '报名活动、提供驾驶协助、候补或退出。', 'Sign up for events, offer to drive, join a waitlist or withdraw.', 'member', '[{"title_en":"Browse and sign up","title_zh":"浏览并报名","body_en":"Browse upcoming events and open one to sign up or offer to drive.","body_zh":"浏览即将举行的活动，打开活动报名或表示愿意驾驶。","link":"/events"},{"title_en":"Manage your place","title_zh":"管理报名","body_en":"Check signup or waitlist status and withdraw if plans change.","body_zh":"查看报名或候补状态；计划有变时退出活动。","link":"/events/*"}]'::jsonb, 10, TRUE, app_now()),
    ('organise-an-event', '筹办活动', 'Organise an event', '负责人管理活动、报名、出席和结束流程。', 'Create and manage events, signups, attendance and completion.', 'member', '[{"title_en":"Create and manage signups","title_zh":"新增活动并管理报名","body_en":"Organisers create or edit events, review signups and driver offers.","body_zh":"活动负责人新增或编辑活动，并查看报名及驾驶意向。","link":"/events/new"},{"title_en":"Record attendance and finish","title_zh":"记录出席并结束","body_en":"Record attendance, manage signups, cancel when needed or mark the event finished.","body_zh":"记录出席、管理报名；需要时取消活动或标记完成。","link":"/events/*"}]'::jsonb, 11, TRUE, app_now()),
    ('split-activity-costs', '分摊活动费用', 'Split activity costs', '负责人建立账单、发布、核实付款并结账。', 'Create, publish and close an activity bill.', 'member', '[{"title_en":"Create the bill","title_zh":"建立账单","body_en":"From an event, list expenses, choose participants and calculate each share.","body_zh":"从活动建立账单、列出费用、选择参与者并计算分摊。","link":"/events/*/settle"},{"title_en":"Publish and close","title_zh":"发布并结账","body_en":"Review and publish the split, verify submitted payments and close the bill when settled.","body_zh":"核对并发布分摊，确认付款资料并在结清后关闭账单。","link":"/settlements"}]'::jsonb, 12, TRUE, app_now()),
    ('pay-your-share', '缴付分摊费用', 'Pay your share', '查看应缴费用并提交付款证明。', 'Review what you owe and submit payment proof.', 'member', '[{"title_en":"Review your costs","title_zh":"查看应缴费用","body_en":"Open My costs to see published bills and your amount due.","body_zh":"打开「我的费用」查看已发布账单和应缴金额。","link":"/costs"},{"title_en":"Submit payment proof","title_zh":"提交付款证明","body_en":"Open the bill, upload transfer proof and wait for the organiser to verify it.","body_zh":"打开账单并上传转账证明，等待负责人核实。","link":"/costs"}]'::jsonb, 13, TRUE, app_now()),
    ('claim-reimbursement', '申请报销', 'Claim reimbursement', '提交 Grab 车费申请并按要求补交资料。', 'Submit a Grab fare claim and resubmit returned details.', 'member', '[{"title_en":"Submit a claim","title_zh":"提交申请","body_en":"Choose an eligible ride, enter payee details and attach the receipt.","body_zh":"选择符合条件的行程，填写收款资料并附上收据。","link":"/reimbursements/new"},{"title_en":"Resubmit a returned claim","title_zh":"补资料重新提交","body_en":"Read the staff note, correct the details and submit the returned claim again.","body_zh":"阅读职员备注、修正资料后重新提交退回的申请。","link":"/reimbursements/*"}]'::jsonb, 14, TRUE, app_now()),
    ('answer-a-driver-offer', '回复司机的接送邀请', 'Answer a driver''s offer', '义工司机愿意接送您时，查看后接受或拒绝。', 'When a volunteer offers to drive you, check the details and accept or decline.', 'member', '[{"title_en":"Open the ride","title_zh":"打开接送","body_en":"Home shows “… offered to drive you”, and the ride says “Your reply needed”. Open it to see the driver and their car.","body_zh":"首页会显示「… 愿意接送您」，接送状态为「待您回复」。打开即可查看司机与车辆。","link":"/rides"},{"title_en":"Accept or decline","title_zh":"接受或拒绝","body_en":"Accept and the transport team confirms the ride. Decline and the request goes back to other drivers.","body_zh":"接受后由交通组确认接送；拒绝则重新开放给其他司机。","link":"/rides/*"}]'::jsonb, 15, TRUE, app_now()),
    ('cant-make-it', '当天无法出行', 'Can''t make it on the day', '告诉司机您准备好了、需要稍等或无法出行。', 'Tell your driver you''re ready, running late, or can''t come.', 'member', '[{"title_en":"Open today''s ride","title_zh":"打开今天的接送","body_en":"On the day, your ride shows a readiness check right under the driver.","body_zh":"接送当天，司机资料下方会显示出行确认。","link":"/rides"},{"title_en":"Ready or running late","title_zh":"准时或稍慢","body_en":"Tap “Ready on time”, or “Need 5-10 mins” so your driver can plan.","body_zh":"点「准时出发」，或点「稍慢 5-10 分钟」方便司机安排。","link":"/rides/*"},{"title_en":"Can''t join today","title_zh":"今天无法出行","body_en":"Tap “Can''t join today” and add a reason if you like. Your driver skips your stop at once; the reason is seen by the driver and transport team. Days before, use “Cancel ride” instead.","body_zh":"点「今天无法出行」，可选填原因。司机会立即跳过您的站点，原因只有司机与交通组可见。提前几天请改用「取消接送」。","link":"/rides/*"}]'::jsonb, 16, TRUE, app_now()),
    ('join-as-a-group', '以群体报名活动', 'Sign up for an event as your group', '活动面向群体及其子群体；报名时选择以哪个群体参加。', 'Events are for groups and their sub-groups; choose which group you come as.', 'member', '[{"title_en":"Find events for you","title_zh":"找到适合您的活动","body_en":"Events lists what''s open to your groups, including events for a group yours belongs to.","body_zh":"「活动」列出对您群体开放的活动，包括您所属上级群体的活动。","link":"/events"},{"title_en":"Choose who you''re joining as","title_zh":"选择以哪个群体参加","body_en":"If more than one of your groups fits, pick one before signing up. It decides which drivers can take your ride.","body_zh":"若您有多个群体适用，报名前请选择其一；这决定哪些司机可以接送您。","link":"/events/*"},{"title_en":"Ask for a ride","title_zh":"申请接送","body_en":"Once you''re going, “I need a ride to the event” appears on the event page.","body_zh":"报名成功后，活动页面会出现「我需要接送」。","link":"/events/*"}]'::jsonb, 17, TRUE, app_now()),
    ('bring-a-visitor', '带访客参加活动', 'Bring a visitor to an event', '为非会员朋友预约接送，并发送一次性链接。', 'Book a ride for a friend without an account and send them a one-time link.', 'member', '[{"title_en":"Invite them","title_zh":"邀请访客","body_en":"Sign up for the event, then under “Bringing a visitor” tap “Invite a visitor” and enter their name and pickup.","body_zh":"先报名活动，然后在「带访客同行」中点「邀请访客」，填写姓名与上车地点。","link":"/events"},{"title_en":"Send the link","title_zh":"发送链接","body_en":"Share the link on WhatsApp. It opens 24 hours before pickup and works on the one phone that opens it first.","body_zh":"通过 WhatsApp 分享链接。链接于接送前 24 小时开放，只能在第一部打开它的手机上使用。","link":"/events/*"},{"title_en":"If something changes","title_zh":"如有变动","body_en":"Send a new link if they change phone, or turn the link off. The link stops by itself when the journey ends; cancel their ride from the ride page if they aren''t coming.","body_zh":"对方换手机可发送新链接，也可停用链接。行程结束后链接会自动失效；若对方不来，请在接送页面取消。","link":"/events/*"}]'::jsonb, 18, TRUE, app_now()),
    ('ask-for-help', '寻求协助', 'Ask for help', '提交问题、回复职员并在解决后结案。', 'Open a help ticket, reply to staff and close it when resolved.', 'member', '[{"title_en":"Open a request","title_zh":"提交求助","body_en":"Describe your question clearly and include the related ride when relevant.","body_zh":"清楚说明问题；若与行程有关，请关联行程。","link":"/help"},{"title_en":"Follow up and close","title_zh":"跟进并结案","body_en":"Reply in the ticket thread and mark it resolved once you have the answer.","body_zh":"在求助对话中回复；问题解决后标记为已解决。","link":"/help"}]'::jsonb, 19, TRUE, app_now()),
    ('notifications-and-report', '通知与报告', 'Notifications and reports', '查看通知、首页动态和每月报告。', 'Read notifications, the home feed and monthly reports.', 'member', '[{"title_en":"Read notifications","title_zh":"查看通知","body_en":"Open Notifications to read announcements and updates addressed to you.","body_zh":"打开「通知」阅读发给你的公告和更新。","link":"/notifications"},{"title_en":"Check the home feed and report","title_zh":"查看首页动态与报告","body_en":"The home page shows current activity; reports summarise your monthly rides and participation.","body_zh":"首页显示近期动态；报告汇总每月行程和参与情况。","link":"/report"}]'::jsonb, 20, TRUE, app_now()),
    ('admin-dashboard', '管理仪表板', 'Admin dashboard', '查看待处理工作并进入管理功能。', 'Review pending work and open staff tools.', 'staff', '[{"title_en":"Review the dashboard","title_zh":"查看仪表板","body_en":"The dashboard highlights queues and recent activity. Open each section to take action.","body_zh":"仪表板显示待处理队列和近期动态；进入各区处理事项。","link":"/admin"}]'::jsonb, 21, TRUE, app_now()),
    ('manage-rides', '管理接送', 'Manage rides', '审核申请、退回、重新指派及处理特殊情况。', 'Review requests, reassign drivers and handle exceptions.', 'staff', '[{"title_en":"Review and assign","title_zh":"审核与指派","body_en":"Approve or return requests, assign or reassign drivers and arrange alternative transport when needed.","body_zh":"批准或退回申请，指派或重新指派司机；需要时安排替代交通。","link":"/admin/rides"},{"title_en":"Resolve changes","title_zh":"处理变更","body_en":"Record no-shows and cancellations on the ride detail page.","body_zh":"在行程详情记录乘客未到和取消。","link":"/admin/rides"}]'::jsonb, 22, TRUE, app_now()),
    ('live-map', '实时地图', 'Live map', '监看正在进行的接送并处理延误。', 'Monitor active rides and respond to delays.', 'staff', '[{"title_en":"Monitor active drivers","title_zh":"监看行驶中的司机","body_en":"See active drivers sharing their location and their current trips.","body_zh":"查看正在分享位置的司机及其行程。","link":"/admin/live"}]'::jsonb, 23, TRUE, app_now()),
    ('manage-any-event', '管理活动', 'Manage any event', '职员查看和处理任何活动。', 'Review and manage events across the organisation.', 'staff', '[{"title_en":"Review events","title_zh":"查看活动","body_en":"With event permissions, review details, signups and attendance across events.","body_zh":"拥有活动权限的职员可查看各活动详情、报名和出席。","link":"/events"},{"title_en":"Edit or finish","title_zh":"编辑或结束","body_en":"Update or cancel an event, record attendance or mark it finished.","body_zh":"更新或取消活动、记录出席或标记完成。","link":"/events/*"}]'::jsonb, 24, TRUE, app_now()),
    ('view-all-bills', '查看所有账单', 'View all bills', '财务查看活动账单和付款状态。', 'Review activity bills and payment status.', 'staff', '[{"title_en":"Review bills","title_zh":"查看账单","body_en":"Finance staff with bill access can review published settlements and outstanding payment status.","body_zh":"拥有账单权限的财务职员可查看已发布分摊及未付款状态。","link":"/settlements"}]'::jsonb, 25, TRUE, app_now()),
    ('staff-reports', '职员报告', 'Staff reports', '查看管理报告并按需筛选。', 'Review staff reports and available filters.', 'staff', '[{"title_en":"Open reports","title_zh":"打开报告","body_en":"Review organisation-wide activity and export available summaries.","body_zh":"查看全体活动，并导出可用摘要。","link":"/admin/reports"}]'::jsonb, 26, TRUE, app_now()),
    ('invites', '邀请会员', 'Invites', '创建、分享和撤销会员邀请。', 'Create, share and revoke member invitations.', 'staff', '[{"title_en":"Create an invite","title_zh":"创建邀请","body_en":"Set invite details and share the generated link with the intended member.","body_zh":"填写邀请资料后，把生成链接交给指定会员。","link":"/admin/members"},{"title_en":"Revoke an invite","title_zh":"撤销邀请","body_en":"Revoke unused invites when they should no longer be accepted.","body_zh":"不再使用的邀请应及时撤销。","link":"/admin/members"}]'::jsonb, 27, TRUE, app_now()),
    ('account-recovery', '账号找回', 'Account recovery', '审核账号找回请求并遵守双管理员规则。', 'Review recovery requests under the two-admin rule.', 'staff', '[{"title_en":"Review the request","title_zh":"审核申请","body_en":"Verify the member''s identity before approving or rejecting a recovery request.","body_zh":"批准或拒绝找回申请前，先核实会员身份。","link":"/admin/members"},{"title_en":"Get a second approval","title_zh":"取得第二位管理员批准","body_en":"Two different admins must approve the same request. Approval supersedes the member''s other pending requests.","body_zh":"同一申请须由两位不同管理员批准；批准后该会员其他待处理申请会被取代。","link":"/admin/members"}]'::jsonb, 28, TRUE, app_now()),
    ('roles-and-permissions', '角色与权限', 'Roles and permissions', '管理角色并了解超级管理员保护规则。', 'Manage roles and understand superadmin safeguards.', 'staff', '[{"title_en":"Edit roles","title_zh":"编辑角色","body_en":"Grant only necessary permissions. Some system-role permissions are locked.","body_zh":"仅授予必要权限；部分系统角色权限不可修改。","link":"/admin/roles"},{"title_en":"Leadership roles","title_zh":"领导职务","body_en":"President, Vice-President, Secretary, Head of Traffic and Cell Group Leader hold admin tools but never system settings. Only the super admin, President and Vice-President may appoint or demote an administrator. A Cell Group Leader''s traffic tools (ride list, live map and per-event plan) cover only events they created, and claims need a separate finance role granted by the President or Vice-President.","body_zh":"会长、副会长、秘书、交通组组长和小组组长拥有管理功能，但不能进入系统设置。只有超级管理员、会长和副会长可以委任或卸任管理员。小组组长的交通功能（接送管理、实时地图与活动交通编排）只限其本人创建的活动；如需报销权限，须由会长或副会长另行授予财务职务。","link":"/admin/members"},{"title_en":"Superadmin safeguards","title_zh":"超级管理员保护规则","body_en":"Only a superadmin can grant or remove superadmin, and the super admin keeps ultimate power. The last superadmin cannot be removed or disabled, and role changes require MFA. A Vice-President promoting an ordinary member to administrator must confirm the President has acknowledged it first.","body_zh":"只有超级管理员可授予或移除超级管理员权限，并保留最终权力；最后一位超级管理员不可被移除或停用，角色变更须通过双重验证。副会长把普通会员升为管理员前，必须先确认会长已知悉并同意。","link":"/admin/roles"}]'::jsonb, 29, TRUE, app_now()),
    ('groups-areas-rates', '群组、区域与费率', 'Groups, areas and rates', '在设置中维护群组、服务区域和报销费率。', 'Maintain groups, service areas and reimbursement rates.', 'staff', '[{"title_en":"Maintain groups and areas","title_zh":"维护群组和区域","body_en":"Manage the groups and areas used by member access and ride requests.","body_zh":"管理会员权限和接送申请所用的群组与区域。","link":"/admin/settings"},{"title_en":"Update rates","title_zh":"更新费率","body_en":"Review reimbursement rates before saving; changes affect future claims.","body_zh":"保存前核对报销费率；变更会影响之后的申请。","link":"/admin/settings"}]'::jsonb, 30, TRUE, app_now()),
    ('edit-help-guides', '编辑帮助指南', 'Edit help guides', '编辑指南并选择会员或职员可见范围。', 'Edit guides and choose whether members or staff can see them.', 'staff', '[{"title_en":"Open Guides","title_zh":"打开指南","body_en":"In Help, choose Guides. Help editors can add, edit, publish or delete workflows.","body_zh":"在「帮助中心」选择「指南」；帮助编辑者可新增、编辑、发布或删除指南。","link":"/help?tab=guides"},{"title_en":"Set audience and links","title_zh":"设置对象与链接","body_en":"Choose Members or Staff. Members see published member guides; staff can see both audiences. Step links must be internal app routes.","body_zh":"选择「会员」或「职员」。会员只看已发布的会员指南；职员可查看两类指南。步骤链接须使用应用内路径。","link":"/help?tab=guides"}]'::jsonb, 31, TRUE, app_now())
ON CONFLICT (slug) DO NOTHING;
