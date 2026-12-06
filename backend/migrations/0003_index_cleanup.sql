-- Drop redundant single-column ride indexes superseded by (driver_id, pickup_at)
-- and (passenger_id, pickup_at), while adding partial/composite indexes for hot paths.
DROP INDEX IF EXISTS idx_rides_driver;
DROP INDEX IF EXISTS idx_rides_passenger;

CREATE INDEX IF NOT EXISTS idx_notification_deliveries_pending_due
    ON notification_deliveries (next_attempt_at, id)
    WHERE status = 'pending';

CREATE INDEX IF NOT EXISTS idx_rides_event_leg_status
    ON rides (event_id, leg, status)
    WHERE event_id IS NOT NULL;

CREATE INDEX IF NOT EXISTS idx_reimbursements_paid_proof_file
    ON reimbursements (paid_proof_file_id)
    WHERE paid_proof_file_id IS NOT NULL;
