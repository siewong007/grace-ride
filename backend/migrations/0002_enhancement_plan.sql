-- Grace Ride: Enhancement Plan (Phases 0-3) additive migration.
-- Idempotent so replays over an existing schema succeed cleanly.

-- 1. JSONB GIN index for private settlement revision receipt/proof/QR lookups and orphan GC.
CREATE INDEX IF NOT EXISTS idx_settlement_revisions_snapshot
    ON settlement_revisions USING GIN (snapshot jsonb_path_ops);

-- 2. Atomic claim timestamp for 24-hour unmatched ride alerts.
ALTER TABLE rides
    ADD COLUMN IF NOT EXISTS alert_24h_sent_at TEXT;

-- 3. Cascade mobile push token cleanup when the owning session expires or logs out.
ALTER TABLE mobile_push_tokens
    ADD COLUMN IF NOT EXISTS session_token TEXT REFERENCES sessions(token) ON DELETE CASCADE;

CREATE INDEX IF NOT EXISTS idx_mobile_push_tokens_session
    ON mobile_push_tokens(session_token)
    WHERE session_token IS NOT NULL;

-- 4. Optional finance payout proof attachment on reimbursements.
ALTER TABLE reimbursements
    ADD COLUMN IF NOT EXISTS paid_proof_file_id BIGINT REFERENCES files(id) ON DELETE SET NULL;

-- 5. Durable counter for traffic_marshal badge so audit_log retention never erases progress.
ALTER TABLE users
    ADD COLUMN IF NOT EXISTS traffic_marshal_assignments BIGINT NOT NULL DEFAULT 0;

UPDATE users u
SET traffic_marshal_assignments = sub.cnt
FROM (
    SELECT actor_id, COUNT(*)::BIGINT AS cnt
    FROM audit_logs
    WHERE actor_id IS NOT NULL AND action = 'ride.plan_assign'
    GROUP BY actor_id
) sub
WHERE u.id = sub.actor_id
  AND u.traffic_marshal_assignments = 0;
