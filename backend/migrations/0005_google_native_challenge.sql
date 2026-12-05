-- Allow 'google_native' ephemeral exchange tokens stored in auth_challenges.
ALTER TABLE auth_challenges DROP CONSTRAINT IF EXISTS chk_auth_challenges_kind;
ALTER TABLE auth_challenges
    ADD CONSTRAINT chk_auth_challenges_kind
        CHECK (kind IN ('reg', 'auth', 'reauth', 'bio_reg', 'bio_login', 'bio_reauth', 'google_totp', 'passkey_reset', 'google_native'));
