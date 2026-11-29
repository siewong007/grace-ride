-- Auto-read on resolve (`notifications::resolve`) marks unread notifications about one
-- ride / event / help ticket / reimbursement / settlement read on every write to it.
-- Without this the UPDATE scans the whole table.
CREATE INDEX IF NOT EXISTS idx_notifications_entity_unread
    ON notifications (entity_type, entity_id)
    WHERE read_at IS NULL AND entity_id IS NOT NULL;
