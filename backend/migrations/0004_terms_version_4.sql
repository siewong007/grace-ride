-- Bump default terms_version to 4 (NIST SP 800-63-4 & SP 800-52 Rev. 2 alignment notice).
-- Existing accounts with terms_version < 4 are prompted to re-consent via TermsGate.
ALTER TABLE users ALTER COLUMN terms_version SET DEFAULT 4;
