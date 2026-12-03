-- Replayed with 0001 when an older migration history is cleared, so both
-- statements have to succeed on a database that already has this table.
CREATE TABLE IF NOT EXISTS passkey_resets (
    user_id BIGINT PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
    requested_by BIGINT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    approved_by BIGINT REFERENCES users(id) ON DELETE CASCADE,
    token_hash TEXT UNIQUE,
    expires_at TEXT NOT NULL,
    CHECK ((approved_by IS NULL) = (token_hash IS NULL))
);

ALTER TABLE auth_challenges DROP CONSTRAINT IF EXISTS chk_auth_challenges_kind;
ALTER TABLE auth_challenges
    ADD CONSTRAINT chk_auth_challenges_kind
        CHECK (kind IN ('reg', 'auth', 'reauth', 'bio_reg', 'bio_login', 'bio_reauth', 'google_totp', 'passkey_reset'));
