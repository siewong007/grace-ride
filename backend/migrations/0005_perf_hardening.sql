-- Wave 3B additive performance hardening migration.
-- Idempotent so replays over an existing schema succeed cleanly.

-- 1. Convert `rides` trip summary maintenance from per-row to per-statement transition tables
--    so bulk updates/inserts/deletes refresh each affected `trip_id` at most once per SQL statement.
DROP TRIGGER IF EXISTS trg_rides_sync_trip_summary ON rides;
DROP TRIGGER IF EXISTS trg_rides_sync_trip_summary_ins ON rides;
DROP TRIGGER IF EXISTS trg_rides_sync_trip_summary_upd ON rides;
DROP TRIGGER IF EXISTS trg_rides_sync_trip_summary_del ON rides;

CREATE OR REPLACE FUNCTION rides_sync_trip_summary_ins() RETURNS trigger
LANGUAGE plpgsql
SET search_path FROM CURRENT
AS $$
DECLARE
    tid bigint;
BEGIN
    FOR tid IN
        SELECT DISTINCT trip_id FROM new_rows WHERE trip_id IS NOT NULL
    LOOP
        PERFORM refresh_trip_summary(tid);
    END LOOP;
    RETURN NULL;
END
$$;

CREATE OR REPLACE FUNCTION rides_sync_trip_summary_del() RETURNS trigger
LANGUAGE plpgsql
SET search_path FROM CURRENT
AS $$
DECLARE
    tid bigint;
BEGIN
    FOR tid IN
        SELECT DISTINCT trip_id FROM old_rows WHERE trip_id IS NOT NULL
    LOOP
        PERFORM refresh_trip_summary(tid);
    END LOOP;
    RETURN NULL;
END
$$;

CREATE OR REPLACE FUNCTION rides_sync_trip_summary_upd() RETURNS trigger
LANGUAGE plpgsql
SET search_path FROM CURRENT
AS $$
DECLARE
    tid bigint;
BEGIN
    FOR tid IN
        SELECT DISTINCT affected.trip_id
        FROM (
            SELECT o.trip_id FROM old_rows o JOIN new_rows n ON n.id = o.id
            WHERE o.trip_id IS NOT NULL
              AND (o.trip_id, o.driver_id, o.event_id, o.leg, o.status, o.started_at, o.completed_at)
                  IS DISTINCT FROM
                  (n.trip_id, n.driver_id, n.event_id, n.leg, n.status, n.started_at, n.completed_at)
            UNION
            SELECT n.trip_id FROM old_rows o JOIN new_rows n ON n.id = o.id
            WHERE n.trip_id IS NOT NULL
              AND (o.trip_id, o.driver_id, o.event_id, o.leg, o.status, o.started_at, o.completed_at)
                  IS DISTINCT FROM
                  (n.trip_id, n.driver_id, n.event_id, n.leg, n.status, n.started_at, n.completed_at)
        ) affected
    LOOP
        PERFORM refresh_trip_summary(tid);
    END LOOP;
    RETURN NULL;
END
$$;

CREATE TRIGGER trg_rides_sync_trip_summary_ins
    AFTER INSERT ON rides
    REFERENCING NEW TABLE AS new_rows
    FOR EACH STATEMENT EXECUTE FUNCTION rides_sync_trip_summary_ins();

CREATE TRIGGER trg_rides_sync_trip_summary_upd
    AFTER UPDATE ON rides
    REFERENCING OLD TABLE AS old_rows NEW TABLE AS new_rows
    FOR EACH STATEMENT EXECUTE FUNCTION rides_sync_trip_summary_upd();

CREATE TRIGGER trg_rides_sync_trip_summary_del
    AFTER DELETE ON rides
    REFERENCING OLD TABLE AS old_rows
    FOR EACH STATEMENT EXECUTE FUNCTION rides_sync_trip_summary_del();

-- 2. Drop 12 strictly subsumed/redundant indexes to reclaim buffer space & reduce write amplification.
DROP INDEX IF EXISTS idx_notification_deliveries_pending_due;
DROP INDEX IF EXISTS idx_rides_event;
DROP INDEX IF EXISTS idx_plan_visitors_event;
DROP INDEX IF EXISTS idx_signups_user;
DROP INDEX IF EXISTS idx_oauth_accounts_user;
DROP INDEX IF EXISTS idx_proxy_riders_user;
DROP INDEX IF EXISTS idx_visitor_passes_ride;
DROP INDEX IF EXISTS idx_help_tickets_status;
DROP INDEX IF EXISTS idx_settlement_revisions_settlement;
DROP INDEX IF EXISTS idx_events_checkin_code;
DROP INDEX IF EXISTS idx_event_signups_pass_code;
DROP INDEX IF EXISTS idx_ride_change_drafts_status;

-- 3. Add missing functional, covering, cleanup, foreign-key, and search indexes for hot paths.
CREATE INDEX IF NOT EXISTS idx_reimbursements_paid_ref_norm
    ON reimbursements (LOWER(BTRIM(paid_ref)))
    WHERE status = 'paid' AND paid_ref <> '';

CREATE INDEX IF NOT EXISTS idx_payout_batches_paid_ref_norm
    ON payout_batches (LOWER(BTRIM(paid_ref)))
    WHERE status = 'paid' AND paid_ref <> '';

CREATE INDEX IF NOT EXISTS idx_settlement_shares_txn_ref_norm
    ON settlement_shares (LOWER(BTRIM(txn_ref)))
    WHERE txn_ref <> '';

CREATE INDEX IF NOT EXISTS idx_audit_logs_action_pattern
    ON audit_logs (action text_pattern_ops, id DESC);

CREATE INDEX IF NOT EXISTS idx_audit_logs_plan_assign_actor
    ON audit_logs (actor_id)
    WHERE action = 'ride.plan_assign';

CREATE INDEX IF NOT EXISTS idx_entity_status_history_changed_at
    ON entity_status_history (changed_at);

CREATE INDEX IF NOT EXISTS idx_trips_created_at
    ON trips (created_at);

CREATE INDEX IF NOT EXISTS idx_passkey_resets_expires_at
    ON passkey_resets (expires_at);

CREATE INDEX IF NOT EXISTS idx_invites_expires_all
    ON invites (expires_at);

CREATE INDEX IF NOT EXISTS idx_caregiver_passes_closed_at
    ON caregiver_passes (closed_at)
    WHERE closed_at IS NOT NULL;

CREATE INDEX IF NOT EXISTS idx_notifications_entity_all
    ON notifications (entity_type, entity_id, user_id, event_type)
    WHERE entity_type <> '';

CREATE INDEX IF NOT EXISTS idx_rides_event_passenger
    ON rides (event_id, passenger_id)
    WHERE event_id IS NOT NULL;

DROP INDEX IF EXISTS idx_rides_event_leg_status;
CREATE INDEX IF NOT EXISTS idx_rides_event_leg_status_pickup
    ON rides (event_id, leg, status) INCLUDE (pickup_at)
    WHERE event_id IS NOT NULL;

CREATE INDEX IF NOT EXISTS idx_recurring_schedules_driver_weekday
    ON recurring_ride_schedules (weekday)
    WHERE kind = 'driver' AND active = 1;

CREATE INDEX IF NOT EXISTS idx_files_owner_size
    ON files (owner_id) INCLUDE (size);

CREATE INDEX IF NOT EXISTS idx_rides_pickup_area
    ON rides (pickup_area_id)
    WHERE pickup_area_id IS NOT NULL;

CREATE INDEX IF NOT EXISTS idx_events_area
    ON events (area_id)
    WHERE area_id IS NOT NULL;

CREATE INDEX IF NOT EXISTS idx_reimbursements_requested_by
    ON reimbursements (requested_by)
    WHERE requested_by IS NOT NULL;

CREATE INDEX IF NOT EXISTS idx_reimbursements_paid_by
    ON reimbursements (paid_by)
    WHERE paid_by IS NOT NULL;

CREATE INDEX IF NOT EXISTS idx_payout_batches_created_by
    ON payout_batches (created_by);

CREATE INDEX IF NOT EXISTS idx_payout_batches_paid_by
    ON payout_batches (paid_by)
    WHERE paid_by IS NOT NULL;

CREATE INDEX IF NOT EXISTS idx_help_replies_user
    ON help_replies (user_id);

CREATE INDEX IF NOT EXISTS idx_ride_messages_user
    ON ride_messages (user_id)
    WHERE user_id IS NOT NULL;

CREATE INDEX IF NOT EXISTS idx_users_caregiver
    ON users (caregiver_user_id)
    WHERE caregiver_user_id IS NOT NULL;

CREATE INDEX IF NOT EXISTS idx_families_owner
    ON families (owner_id);

DO $$
BEGIN
    IF EXISTS (SELECT 1 FROM pg_extension WHERE extname = 'pg_trgm') THEN
        CREATE INDEX IF NOT EXISTS idx_help_tickets_subject_trgm
            ON help_tickets USING gin (subject gin_trgm_ops);
        CREATE INDEX IF NOT EXISTS idx_reimbursements_payee_trgm
            ON reimbursements USING gin (payee_name gin_trgm_ops);
    END IF;
END $$;
