# Security Policy

Grace Ride (恩典同行) coordinates volunteer carpooling, fellowship events, and activity cost-sharing for **PJ State CMC**, handling sensitive member personal data (home/pickup addresses, live trip GPS, mobility/health assistance flags, phone numbers, and reimbursement receipts).

## Supported Versions

Grace Ride runs as a continuously deployed single-tenant production service for PJ State CMC. Only the latest `master` deployment is actively supported with security updates:

| Version / Branch | Supported |
|---|---|
| `master` (`0.1.x` active deployment) | Yes |
| Older commits / snapshots | No (upgrade to `master`) |

## Reporting a Vulnerability Privately

**Do not open public GitHub issues, discussions, or pull requests for suspected security or privacy vulnerabilities.**

Report vulnerabilities privately to the PJ State CMC IT / Grace Ride maintainers:

1. **Email:** Contact the PJ State CMC IT / DPO address configured in `.env.production` (`ACME_EMAIL`, e.g. `it@pjstatecmc.org`) or reach out directly to the repository owner via GitHub private security reporting if enabled.
2. **Include:**
   - Affected route, endpoint, role, or component (e.g. `/api/rides`, `/visit/:token`, `frontend/public/sw.js`).
   - Step-by-step reproduction against a local `DEV_MODE=true` synthetic instance (`@example.org` demo accounts—never test against live member accounts or real personal data).
   - Expected vs. actual authorization, privacy projection, or state behavior, and potential impact.
3. **Response Targets:**
   - Initial acknowledgement within **48 hours**.
   - Triage and remediation plan within **7 days** (immediate containment within **24 hours** for active data exposure; see the PDPA breach runbook).

## Security Architecture Summary

Full control specifications and source pointers are maintained in [`docs/TECHNICAL.md`](docs/TECHNICAL.md):

- **Authentication, NIST SP 800-63-4 Alignment & Step-Up MFA:** Invite-only onboarding (single-use 14-day hashed tokens, no public self-registration), paired with a server-enforced API Terms gate (`403 TERMS_REQUIRED` until accepting Terms v4; `/api/auth/me`, `/api/auth/terms`, `/api/me/export`, and logout remain accessible). WebAuthn passkeys are primary (with `ANDROID_CERT_SHA256_FINGERPRINTS` serving `/.well-known/assetlinks.json` and `android:apk-key-hash:` origins for native Android passkeys on `com.graceride`, plus `IOS_APP_IDS` serving `/.well-known/apple-app-site-association` for iOS), paired on Android with hardware-backed `BIOMETRIC_STRONG` ECDSA P-256 challenge-response (`BiometricPrompt` + `AndroidKeyStore`, hardware key attestation via `attestation.rs` / `REQUIRE_BIOMETRIC_ATTESTATION`, invalidated on OS biometric changes, plus cold-start / idle-resume app-launch lock), Google OAuth 2.0 PKCE sign-in / linking / Google-verified password reset (`prompt=login, max_age=0`, `HttpOnly` nonce cookies), and password (behind a subtle redirect prompt) + single-use TOTP and salted SHA-256 backup codes. Password authentication follows **NIST SP 800-63B-4 §3.1.1.2**: 15-character minimum for newly set/reset passwords (up to 1024 bytes, Unicode NFC normalization, spaces and Unicode passphrases allowed without composition rules or periodic expiry), screening against common/compromised, context-specific, repetitive, and sequential patterns (`password_policy.rs`), salted Argon2id hashing, show/hide toggles, and a 25-consecutive-failure cap (< NIST 100-attempt ceiling). Eligible leaders can issue 24 h enrollment-only one-time passkey reset links (`routes/passkey_reset.rs`, `0003_passkey_resets.sql`, enforcing leadership hierarchy and two distinct leaders for privileged or 30-day recently-privileged accounts). Urgent (`priority = "urgent"`) subscriber security alerts (`notify_security_event`, NIST SP 800-63B-4 §4.6) are dispatched whenever authenticators, passwords, or recovery requests change. Accessing any non-Member area (`Transport`, `Finance`, `Admin`) requires AAL2 verification via passkey, biometric, or 2FA (`util::require`), enforces a 12-hour max session TTL and a server-enforced ≤60-minute idle screen lock ceiling (`security::evaluate_session_lock`, HTTP `423`), rotates session tokens on MFA/unlock, revokes sibling sessions on credential changes, closes active SSE streams immediately on revocation (`stream::revoke_user`), and surfaces active session counts in `/api/auth/me`. On Android, session cookies, lock state, and widget snapshots are encrypted via `AndroidKeyStore` AES-256-GCM (`SecureStore`), with `FLAG_SECURE` (`SecureScreenEffect`) protecting sensitive screens; on iOS, cookies and widget snapshots are stored exclusively in Keychain (`kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly`).
- **Transport & Cryptographic Standards (NIST SP 800-52 Rev. 2 / SP 800-131A Rev. 2):** Ingress (`deploy/*.Caddyfile`) and all backend outbound `reqwest` clients enforce **TLS 1.2 / TLS 1.3** (`min_tls_version(TLS_1_2)` with `rustls`); database secrets (`users.totp_secret`, `app_secrets`) use AES-256-GCM envelope encryption (`crypto.rs`, `SECRETS_ENCRYPTION_KEY`), pre-roll deploy DB dumps encrypt at rest with `age` or `SECRETS_ENCRYPTION_KEY` OpenSSL fallback, and backup/restore scripts pass PostgreSQL credentials via ephemeral `pgpass` files.
- **Granular RBAC & Chain of Command:** 29 page keys and 73 page/action permissions across 14 built-in roles plus custom roles, governed by a 5-tier leadership rank hierarchy (`superadmin > president > vice_president > finance > auditor`). `Finance` permissions can never be self-granted, role-permission edits cannot bypass dual-control recovery or VP acknowledgement rules, monthly payout batches enforce two-person separation (`created_by != paid_by`, hiding payout instructions and pay controls from ineligible operators), and privileged account recovery or passkey reset requires two distinct administrators/leaders.
- **Scoped Capability Passes:** Zero-account guest links (`/visit/:token`) bind to an isolated `gr_visit` `HttpOnly` cookie scoped to `/api/visit` that never yields an authenticated member session (`CurrentUser`). Caregiver Safe Arrival links (`/care/:token`) store SHA-256 token hashes, open 24 hours before pickup (closing on expiry or terminal ride state), and omit street addresses and raw coordinates while surfacing trip status and readiness controls.
- **Browser, CSRF, CSP, Privacy & Outbox Hardening:** `__Host-`-prefixed `Secure` `HttpOnly` `SameSite=Lax` session cookies (12 h TTL for staff, 30 d for members), mandatory `Origin` / `Sec-Fetch-Site` checks on all state-changing requests, bounded per-IP rate limiters (evicting the oldest windows at the 50k cap rather than locking out new addresses) plus per-member limits (including `3/h` on secret-redacted PDPA exports via `GET /api/me/export`), optional Cloudflare Turnstile human verification on public web auth, account recovery, invite acceptance, and visitor-pass claim endpoints (verified server-side via `siteverify` before consuming one-time tokens), strict CSP (`script-src 'self'` by default, conditionally allowing `https://challenges.cloudflare.com` in `script-src`/`frame-src`/`connect-src` only when Turnstile is enabled, `frame-ancestors 'none'`, `CSP: sandbox` on uploaded files), `X-Robots-Tag: noindex, nofollow` + `robots.txt`, Sentry capability-URL redaction, magic-byte upload verification (`JPEG`, `PNG`, `WebP`, `GIF`, `HEIC`, `PDF`) plus fail-closed EXIF/XMP/IPTC stripping on JPEG/PNG/WebP uploads, DNS-pinned SSRF checks (`notifications/ssrf.rs`), bounded outbound HTTP reads, and HMAC-SHA256 signing on outbound webhooks via the durable `notification_deliveries` outbox, per-user lock-screen notification redaction, viewer-scoped pickup area masking prior to staff approval, `LiveTripLocationService` GPS strictly scoped to active `in_progress` rides, per-user scoped Android `OfflineActionQueue` replay, and a privacy-safe Service Worker that never caches `/api/*` responses paired with immediate wiping of local offline ride snapshots (`gr_today_rides_v1`) and offline action queues (`gr_offline_actions_v1`) on logout, lock, or HTTP `401`.

## Further Reading

- [Security Model — Threat Model, Controls & Accepted Risks](docs/TECHNICAL.md#7-security-model)
- [Compliance, PDPA & Malaysian Law — Data Inventory & 72-Hour Breach Runbook](docs/TECHNICAL.md#8-compliance-pdpa--malaysian-law)
- [Native Android Security, Signing & Passkeys](docs/ANDROID.md)
- [Native iOS Security, Keychain & Associated Domains](docs/IOS.md)
