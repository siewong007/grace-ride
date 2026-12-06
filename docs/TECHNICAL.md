# Grace Ride (恩典同行) — Technical Manual

Complete engineering, operational, security, legal/compliance, licensing, and brand reference for **Grace Ride**, the invite-only ride and activity coordination platform built for **PJ State CMC**.

> [!IMPORTANT]
> **Single-Manual Policy:** `docs/TECHNICAL.md` owns 100% of detailed technical, operational, security, compliance, and licensing documentation, paired with one file per document type across the repository: [`../README.md`](../README.md) (overview), [`ANDROID.md`](ANDROID.md) (native Android app), [`IOS.md`](IOS.md) (native iOS app), [`USER_MANUAL.md`](USER_MANUAL.md) (member guide), and [`ADMIN_MANUAL.md`](ADMIN_MANUAL.md) (operations guide). Update the relevant manual in the same change whenever behavior, configuration, schema, or dependencies change. Do not create separate audit logs, ADR files, beta/phase plans, or duplicate PDFs—rely on Git history for historical context.

---

## Table of Contents

1. [Local Development & Tooling](#1-local-development--tooling)
2. [Features & Module Inventory](#2-features--module-inventory)
3. [User & Operational Workflows](#3-user--operational-workflows)
4. [System Architecture & Database](#4-system-architecture--database)
5. [Configuration & Deployment Runbook](#5-configuration--deployment-runbook)
6. [Testing & Verification](#6-testing--verification)
7. [Security Model](#7-security-model)
8. [Compliance, PDPA & Malaysian Law](#8-compliance-pdpa--malaysian-law)
9. [Copyright, Third-Party Notices & Brand Kit](#9-copyright-third-party-notices--brand-kit)

---

## 1. Local Development & Tooling

### Prerequisites

- **PostgreSQL 18** (native install, or containerized via `docker-compose.dev.yml` / `make db-up`)
- **Rust** stable toolchain (`cargo`, `rustfmt`, `clippy`, plus `cargo-audit` for advisory scans)
- **Node.js 22+** (`.nvmrc` pins `22`) and `npm`

### Local Environment Setup

From the repository root, create or boot the development database and start the API server:

```bash
# Option A: Native local PostgreSQL
createdb grace_ride_dev                 # once, if it does not exist
cp backend/.env.example backend/.env

# Option B: Docker PostgreSQL 18 (creates both grace_ride_dev & grace_ride_test on volume grace-ride-dev-pg)
make db-up
cp backend/.env.example backend/.env
# When using docker-compose.dev.yml, point backend/.env at:
#   DATABASE_URL=postgres://grace:grace@127.0.0.1:5432/grace_ride_dev

cd backend
cargo run                              # API on http://127.0.0.1:8080 (or `make dev-api` from root)
```

> [!NOTE]
> `./dev-env.sh` wraps Rust commands (`Makefile` defaults `CARGO ?= ./dev-env.sh cargo`): if the maintainer's external SSD toolchain (`/Volumes/APPLE EXTERNAL SSD /Rust`) is mounted, it uses that `CARGO_HOME`/`RUSTUP_HOME`; otherwise it falls back transparently to the standard host Rust toolchain on macOS/Linux.

In a second terminal, start the Vite frontend server (`tsconfig.json` uses TypeScript project references across `tsconfig.app.json`, `tsconfig.test.json`, and `tsconfig.node.json`):

```bash
cd frontend
npm ci
npm run dev                            # http://localhost:5173 (proxies /api to :8080)
```

Startup applies the schema in `backend/migrations/`, then the reference rows in `backend/seed.sql`. When `DEV_MODE=true` on `localhost`, `seed::run` loads deterministic synthetic demo fixtures. Never drop a database as a routine update procedure, and **never** set `DEV_MODE=true` in production (startup aborts if `DEV_MODE=true` on a non-localhost `PUBLIC_URL`).

### Pinned Toolchain & Dependency Versions

Versions below are the ones the lockfiles resolve to. Bump them in `backend/Cargo.toml` / `frontend/package.json`, then re-run `make lint test audit` and the Docker image build before merging.

| Layer | Version |
|---|---|
| Rust | stable (`backend/rust-toolchain.toml`) |
| Axum / `axum-extra` | 0.8 / 0.12 |
| SQLx | 0.9 (PostgreSQL only) |
| Tokio | 1.x |
| `reqwest` | 0.13 (`json`, `query`, `rustls`; TLS 1.2/1.3 via AWS-LC, `min_tls_version(TLS_1_2)`) |
| `unicode-normalization` | 0.1 (Unicode NFC password normalization per NIST SP 800-63B-4) |
| `sentry` (backend) / `@sentry/react` | 0.49 (`default-features = false`, opt-in via `SENTRY_DSN`) / 11.18 (opt-in via `VITE_SENTRY_DSN`) |
| `cookie` / `url` | 0.18.3 (`RUSTSEC-2026-0594`) / 2.5.9 (`RUSTSEC-2026-0592`) |
| `base64` / `sha2` / `hex` | 0.23 / 0.11 / 0.4 |
| Node.js | 22 (`.nvmrc`) |
| React / React DOM | 19.3 |
| React Router | 7.x |
| TypeScript / `@typescript/native` | 6.0 / 7.0 (`typescript-eslint` 8.72.2 is held: 8.73+ requires a TypeScript 7.1 nightly peer) |
| Vite / Vitest | 8.3 / 5.1 |
| i18next / `react-i18next` | 27.2.9 / 18.0.3 |
| Leaflet / `react-leaflet` | 1.9 / 5.0 |
| `lucide-react` / `wasm-pack` | 1.81 / 0.13 (WebAssembly builds from `crates/graceride-core`: `rqrr`, `quick-xml`, `miniz_oxide`, `crc32fast`, `pdf-writer`; Brotli-11 budgets `qr` ≤ 105 KiB, `admin` ≤ 195 KiB, `studio` ≤ 75 KiB, `member` ≤ 45 KiB checked by `scripts/check_wasm_budgets.mjs`) |
| `@playwright/test` | 1.65.0 exactly (CI asserts it matches the `mcr.microsoft.com/playwright:v1.65.0-noble` image; bumping needs fresh Linux screenshot baselines) |
| Android (Native) | `com.graceride` (`v0.1.5`, `versionCode 6`, Kotlin namespace `org.pjstatecm.graceride`) · Kotlin 2.4.21 · AGP 9.5.3 · Gradle 9.9.2 · Coroutines 1.11.0 · Core Splashscreen 1.2.0 · Jetpack Compose BOM 2025.10.00 · Navigation 2.9.5 · Material 3 · Glance 1.1.1 · WorkManager 2.10.1 · ZXing 3.5.4 · Play Services Code Scanner 16.1.0 · Coil 2.7.0 (`coil-gif`) · Retrofit 2.11.0 · OkHttp 4.12.0 (`okhttp-sse`) · Credential Manager 1.5.0 (minSdk 28, target/compileSdk 36) · `GraceRideCoreBridge.kt` UniFFI facade |
| iOS (Native) | `org.pjstatecm.graceride` (`GraceRideKit` SPM + `GraceRideFFI` 3-slice UniFFI XCFramework SPM + WidgetKit `group.org.pjstatecm.graceride`) · Swift 5.10 · SwiftUI (iOS 17+, macOS 14+ SPM tests) · zero third-party dependencies |

> [!IMPORTANT]
> **Dynamic SQL (SQLx 0.9):** `sqlx::query*` accepts only `&'static str`. SQL assembled from fixed fragments (column lists, placeholders, visibility clauses) must be wrapped in `crate::dyn_sql!(...)`; user values always travel through `.bind()`. `sqlx::AssertSqlSafe(...)` is the escape hatch for an already-built `String`. See `backend/src/util.rs`.

### Demo Accounts (`DEV_MODE=true` only)

- **Shared demo password:** `GraceRide2026!` (in `DEV_MODE`, password logins also satisfy the staff MFA gate)
- **Simulated TOTP secret:** `MFRGGZDF73DGXYP3`
- **Seeded synthetic accounts (`@example.org` — RFC 2606 reserved):**
  - **Superadmin:** `superadmin@example.org` (holds every permission, including `/admin/settings` and `superadmin` role management)
  - **Leadership & Admin:** `admin@example.org`, `president@example.org`, `vicepresident@example.org`, `secretary@example.org`
  - **Operations & Finance:** `traffichead@example.org`, `cellleader@example.org`, `transport@example.org`, `finance@example.org`, `auditor@example.org`
  - **Drivers & Members:** `driver@example.org`, `driver2@example.org`, `member@example.org`, `amina@example.org`, `sophie@example.org`, `yawen@example.org`, `zhiqiang@example.org`, `meiling@example.org`, `enci@example.org`, `guorong@example.org`

### `Makefile` Shortcuts

Run `make` (or `make help`) to list all documented targets:

| Target | Action |
|---|---|
| `make dev-api` | Run the Rust API in dev mode (`./dev-env.sh cargo run`) |
| `make dev-web` | Run Vite dev server on `:5173` |
| `make db-up` / `make db-down` | Start / stop local PostgreSQL 18 (`grace_ride_dev` + `grace_ride_test`) via `docker-compose.dev.yml` |
| `make fmt` | Format backend Rust code (`cargo fmt`) |
| `make lint` | Run `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings`, and `npm run lint` |
| `make lint-android` | Run Android Lint check (`./gradlew :app:lintDebug --no-daemon`) |
| `make test` | Run `cargo test --locked`, `npm run typecheck` (`tsc -b`), and `npm test` (Vitest) |
| `make test-api` / `make test-web` | Run backend Cargo tests or frontend typecheck + Vitest suites individually |
| `make test-android` | Run Android JVM unit tests and compile instrumentation tests (`:app:testDebugUnitTest :app:compileDebugAndroidTestKotlin`) |
| `make test-ios` | Run `GraceRideKit` Swift package unit tests and build unsigned iOS Simulator target (`xcodebuild ... CODE_SIGNING_ALLOWED=NO build`) |
| `make test-e2e` | Run Playwright browser end-to-end suites (`npm run test:e2e`) |
| `make audit` | Run `cargo audit` (`backend/.cargo/audit.toml`) and `npm audit --omit=dev --audit-level=high` |
| `make build` | Build production frontend bundle (including `/third-party-licenses.txt` and `.json`) + `cargo build --release --locked` |
| `make image` | Build `grace-ride:latest` Docker image |
| `make up` | Start generic Docker Compose production stack (`docker-compose.yml`) with `.env.production` |
| `make deploy-aic` | Build `linux/amd64` image and roll directly onto the AIC VPS via `scripts/deploy_aic.sh` |
| `make seed-full` / `seed-scenarios` / `seed-scale` / `seed-verify` / `seed-reset` | Run modular `backend/src/seed/` dev CLI workflows against local dev Postgres (`DEV_MODE=true`) |
| `make backup` | Snapshot database + uploads into `./backups` via `scripts/backup.sh` (auto-sources `.env.production` or `backend/.env` if needed) |
| `make restore` | Restore an archive (`ARCHIVE=backups/grace-ride-….tar.gz[.age]`) via `scripts/restore.sh` |
| `make restore-drill` | Non-destructive restore + upload reconciliation drill (`ARCHIVE=…`) via `scripts/restore_drill.sh` |
| `make osrm-setup` | Download & build Malaysia/Singapore/Brunei OSRM MLD graph via `scripts/setup_osrm_malaysia.sh` |
| `make capacity` | Run the 1,000-member / 10-driver capacity baseline (`scripts/capacity_baseline.sh`) |

---

## 2. Features & Module Inventory

Paths below are repository-relative. "Implemented" means present in source code; see [Boundaries & Outstanding Work](#boundaries--outstanding-work) and [Section 6](#6-testing--verification) for operational and verification scope.

| Module & Routes | Implemented Behavior | Primary Source |
|---|---|---|
| **Identity & Onboarding**<br>`/login`, `/invite/:token`, `/reset-passkey`, `/terms`, `/licences`, `/me`, `/studio` | Invite-only onboarding (14-day single-use token) with production Web→Native invite handoff (`androidInviteHandoff.ts`: hands Android Chrome invites to `com.graceride` with `?web=1` fallback, and tries `graceride://open/invite/<token>` on iOS while keeping the web form open), Terms & PDPA v4 consent gate (`TERMS_VERSION = 4`, 18-section PDPA & NIST notice in English/Chinese/Bahasa Malaysia in `terms.{en,zh,ms}.ts`, enforced server-side with `403 TERMS_REQUIRED` on protected endpoints), member approval, Login embedded in-app browser warning (`inAppBrowser.ts`) & Guided Account Recovery modal, password sign-in tucked behind a subtle redirect line across Web/Android/iOS (`password_policy.rs`: 15-char Unicode NFC passphrases up to 1024 bytes, breached/context blocklist, Argon2id, 25-failure cap, accessible `<PasswordInput>` show/hide toggle), profile & language (`en`/`zh`, `Accept-Language` fallback), self-service PDPA JSON data export (`GET /api/me/export` → `graceride-my-data.json`, redacting secrets, 3/h limit, `pdpa.export` audit), active session count (`active_sessions_count`), urgent subscriber security alerts (`notify_security_event`), custom avatar (photo/GIF/WebP cropped/resized to 512 px in the browser, initial/icon/animated Bloub mascot shapes on a chosen colour, `clear_photo` removal), interactive **Grok Bot Studio** (`/studio` on Web, `GrokBotStudioScreen` on Android, `AvatarStudioScreens` on iOS: `grokbot:<shape>:<face>:<color>` with 8 shapes × 16 faces × 12 clay colours + animated moves, PNG/SVG export & shareable URL params), WebAuthn passkeys, Android hardware-backed biometric attestation (`attestation.rs`), AES-256-GCM envelope encryption (`crypto.rs`, `SECRETS_ENCRYPTION_KEY`), Google OAuth 2.0 PKCE Sign-In & verification (`GOOGLE_CLIENT_ID` / `GOOGLE_CLIENT_SECRET`, limited strictly to invited members who verified their matching Google account, supporting both Web redirects and `client: "native"` + single-use `POST /api/auth/google/native/exchange` via `auth_challenges` for Custom Tabs & `ASWebAuthenticationSession`), email + password login + TOTP MFA + Google-verified self-service password reset (`password_reset_tokens`), single-use hashed backup codes, passkey in-place re-auth, leader-issued enrollment-only one-time passkey resets (`routes/passkey_reset.rs`, `passkey_resets`, `POST /api/admin/users/{id}/passkey-reset`, `POST /api/auth/passkey/reset/{start,finish}`, `ResetPasskey.tsx`), server-enforced idle/manual session lock (`session_lock_guard`, `/api/auth/lock` & `/api/auth/unlock`), alert channel preferences (`push_subscriptions`, server Telegram/WhatsApp config via `GET /api/push/config` + one-tap `https://t.me/<bot>` linking), and admin-reviewed account recovery (dual-admin for privileged accounts) | `backend/src/routes/auth/`, `backend/src/routes/passkey_reset.rs`, `backend/src/password_policy.rs`, `backend/src/attestation.rs`, `backend/src/crypto.rs`, `backend/src/google_oauth.rs`, `backend/src/routes/community/profile.rs`, `backend/src/auth.rs`, `backend/src/security.rs`, `frontend/src/pages/Login.tsx`, `Invite.tsx`, `ResetPasskey.tsx`, `androidInviteHandoff.ts`, `Profile.tsx`, `GrokBotStudioPage.tsx`, `grokBotStudio.ts`, `components/AvatarEditor.tsx`, `components/Terms.tsx`, `pages/Licenses.tsx` |
| **Family & Proxy Riders**<br>`/me/family`, `/invite/:token` | One named list per member. An approved owner adds a phone number: a matching member gets an in-app request, and an unknown number gets a single-use link that expires in 3 days. Accepting opens a pending account on that list. The list holds at most 8 people, counting members, open requests, and unused unexpired links. It does not share rides or change church groups. Frequent proxy riders (`/api/proxy-riders`, `ProxyRidersSection`) store reusable elder/dependent profiles for one-tap booking (managed on `/me/family`, inline in `RideNew`, and natively on Android/iOS). | `backend/src/routes/community/family.rs`, `backend/src/routes/rides/proxy.rs`, `frontend/src/pages/family/FamilySection.tsx`, `ProxyRidersSection.tsx` |
| **Roles, Permissions & Members**<br>`/admin/members`, `/admin/roles` | 29 page keys across 4 areas (`8 Member + 11 Transport + 2 Finance + 8 Admin = 29 pages`) totaling 73 page/action permissions; 14 built-in roles (including `traffic_member`) + custom roles; 5-tier ranked chain of command (`superadmin > president > vice_president > finance > auditor`); hierarchical groups & sub-groups (`groups.parent_id`, max depth 3, cycle-checked, built-in `Visitor` group); member approval (strictly requiring `pending` status while retaining current roles), disabling, invites, and recovery | `backend/src/perms.rs`, `backend/src/routes/roles.rs`, `backend/src/routes/admin/`, `frontend/src/pages/admin/Members.tsx`, `Roles.tsx` |
| **Passenger Rides & Caregiver Links**<br>`/rides` (ride history, linked from Profile), `/rides/new?event=`, `/rides/:id`, `/care/:token` | Rides exist only for events: `POST /rides` requires `event_id` and a `going` signup (`EVENT_RIDE_NEEDS_SIGNUP`). Post-start event-day requests open directly in return-only mode; outbound & paired return-leg round-trip requests (`leg`, `paired_ride_id`), return-leg supper choice (`POST /rides/{id}/supper-choice`), saved places (`saved_places`) with GPS `lat`/`lng` persistence and explicit `clear_coords` wiping, area auto-inference (`areaMatch.ts`), `"Use my current location"` GPS capture & Leaflet drag-pin picker (`LocationPinPicker.tsx`), inline Manage modals in `RideNew` for saved places & proxy riders, preserving rider/pickup area/schedule across booking edits, driver offer accept/decline, cancellation, seat count & assistance needs, approximate-area pickup privacy prior to approval, pickup-day readiness updates, one-ride-per-leg duplicate guard per member and per proxy rider (`DUPLICATE_EVENT_RIDE`, 64-bit advisory lock keys), scoped zero-login Caregiver "Safe Arrival" links (`caregiver_passes`, `routes/care.rs`, `CarePass.tsx` — opens 24 h before pickup, hides street address while showing status/driver/ETA and readiness toggle, and displays a reconnecting state with last known status on transient network/server errors without retaining private route details), local read-only snapshot of today's own active rides (`offlineSnapshot.ts` — drops terminal snapshots without clearing queued actions), and offline trip status action queue (`offlineQueue.ts` / `gr_offline_actions_v1`; both cleared on sign-out, lock, or `401`) | `backend/src/routes/rides/`, `backend/src/routes/care.rs`, `frontend/src/pages/Rides.tsx`, `RideNew.tsx`, `RideDetail.tsx`, `CarePass.tsx`, `LocationPinPicker.tsx`, `offlineSnapshot.ts`, `offlineQueue.ts` |
| **Volunteer Driving**<br>`/drive` (driving history, vehicle & areas, linked from Profile; open requests are offered on the event page via `GET /driver/requests?event_id=`, and a claim requires the driver's own `going` signup, `EVENT_DRIVE_NEEDS_SIGNUP`) | Driver profile & multi-vehicle management (`GET/POST/PUT/DELETE /driver/vehicles`, `/select`, rejecting duplicate plates with `409` and auto-promoting the next vehicle when the active one is deleted), vehicle type, seats & `spare_seats` clamped to `max(1, vehicle.seats - 1)`, accessibility capabilities (`wheelchair_ok` / `low_step` / `child_seat`), service areas, carpool trip grouping, open-request claiming, withdrawal, staff reassignment confirmation (including after-start driver substitution), trip lifecycle (`start` → `pickup` / `no_show` → `complete`, with driver `no_show` gated on `in_progress` and past pickup time and empty `picked_up_at` unless pickup was recorded), driver delay & arrival-at-gate alerts (also on native Android `DriveHubScreen`, `DriverSettingsScreen` & `RideDetailScreen` and native iOS `DriveHubScreen`, `DriverSettingsScreen` & `RideDetailAndChatScreens`), and group-scoped event ride matching (`audience::MATCH_GROUP_SQL`, including `is_all` audience support for groupless drivers) | `backend/src/routes/rides/`, `frontend/src/pages/Drive.tsx`, `components/drive/`, `frontend/src/components/TripActions.tsx`, `android/.../DriveHubScreen.kt`, `DriverSettingsScreen.kt` |
| **Maps, Routing & Chat**<br>Embedded on ride & admin views | Leaflet + OpenStreetMap tiles, server-proxied Photon address autocomplete (signed-in only), cached Nominatim geocoding, OSRM pickup ordering & ETA calculation, active-trip driver GPS + opt-in passenger GPS, concurrent live-driver cap (`MAX_LIVE_DRIVERS`), amber stale-location indicator, Google Maps / Waze handoff links, trip-scoped chat (`ride_messages` linked to `trips`) with emoji reactions (`ride_message_reactions`, one per member per message from a fixed set) and delivered/read receipts (`ride_chat_reads` per-member cursors: `GET /rides/{id}/messages` marks delivered, `POST /rides/{id}/messages/read` marks read; a sender sees sent → delivered → read once every other trip member is past the message) | `backend/src/routing/`, `backend/src/routes/rides/`, `frontend/src/components/LiveMap.tsx`, `Chat.tsx` |
| **Transport Staff & Planning**<br>`/admin/traffic`, `/admin/rides`, `/admin/live`, `/admin/events/:id/plan` | Unified **Traffic Hub** (`/admin/traffic`, `TrafficHub.tsx`) combining Event Plans, Rides (with batch selection & single-ride change drafts), Live Map, and Areas (Area Photos, Fixed Fares, Service Areas); multi-version `event_plan_drafts` & `ride_change_drafts` with 10-minute single-editor lease locks & traffic lead approval (`routes/plan/`, `routes/rides/drafts.rs`); per-ride reimbursement exclusion (`PUT /rides/{id}/reimbursement-excluded`); interactive event transport planning board with desktop drag-and-drop + mobile/accessible picker modal, filters, undo history (`Ctrl/Cmd+Z`), accessibility-aware in-group auto-arrange suggestions with explainability drawer, return-leg driver matching (`applyMatchReturnDrivers`), ER-diagram style transport plan image export (`planImageExport.ts`), printable privacy-redacted **Return Whiteboard** (`ReturnWhiteboard.tsx` + `planSharePrivacy.ts` — initials and car labels only, marking unreliable drop-off zones for confirmation), plan visitors (`routes/plan_visitors.rs`) & visitor special reimbursements (`kind='visitor_special'`, high-amount > RM 100 warning), audited out-of-group admin override (`ride.assign_outside_group`), and atomic batch save under driver row locks | `backend/src/routes/plan/`, `backend/src/routes/plan_visitors.rs`, `backend/src/routes/rides/drafts.rs`, `backend/src/arrange.rs`, `frontend/src/pages/admin/TrafficHub.tsx`, `Rides.tsx`, `Live.tsx`, `PlanTransport.tsx`, `ReturnWhiteboard.tsx`, `planSharePrivacy.ts`, `planImageExport.ts` |
| **Events, Audiences & Check-In**<br>`/events`, `/events/new`, `/events/:id`, `/events/:id/checkin` | Group and sub-group event audiences (`audience::visible_events_sql`; non-eligible viewers see neither the event nor its title on rides, masked as `"Church event"` / `教会活动`), hidden `draft` status with draft filtering & publish/unpublish (`POST /events/{id}/publish`, `/unpublish`), custom event icons (`events.icon`), recurring event series (`series_id`), event duplication (`POST /events/{id}/duplicate`, `?duplicate=`), required `"joining as"` attribution group (`event_attribution_groups`, `as_group_id`), optional event cover photo (`photo_file_id`), capacity & FIFO waitlist auto-promotion, explicit `"going on my own"` self-transport declaration (`POST /events/{id}/transport`), event-day focus banner (`EventTodayBanner.tsx` — keeps today's registered event visible after start with return-ride/pickup/unmatched/draft shortcuts), unified `EventScheduleTimeline` with inline actions & return-ride support, driver offers, ride requests gated on `"going"` signup, attendance module toggle (`attendance_enabled`), organiser walk-in/attendance sheet, member personal pass codes (`pass_code`) with organiser pass scanning (`POST /events/{id}/checkin/scan-member`), self-service QR check-in (`checkin_code` — opens 2 h before start and closes 12 h after; ambiguous shared codes prompt scanning the event's own QR), post-event driver dispersal & supper reimbursements (`routes/events/post_event.rs`, `PostEventReimbursementModal.tsx`), and live ICS calendar feed (`calendar_token_hash`) | `backend/src/audience.rs`, `backend/src/routes/events/`, `frontend/src/pages/Events.tsx`, `EventDetail.tsx`, `EventForm.tsx`, `EventCheckin.tsx`, `components/event/EventTodayBanner.tsx`, `components/event/EventScheduleTimeline.tsx`, `components/events/PostEventReimbursementModal.tsx` |
| **Visitor Passes**<br>`/visit/:token` | Going members and organisers can invite a guest without an account, creating a proxy ride recorded under the `Visitor` group (driver-matched via the host's group) and a one-time link; opens 24 h before pickup, claimed by a single browser via explicit `POST` (`gr_visit` cookie scoped to `/api/visit`), displays live ride status & readiness buttons (`ready`, `running late`, `can't make it`), and closes permanently on completion, cancellation, revocation, reissue, or `valid_until` (event start + 12 h) | `backend/src/routes/visitors.rs`, `frontend/src/pages/Visit.tsx`, `frontend/src/components/VisitorInvites.tsx` |
| **Reimbursements**<br>`/reimbursements`, `/admin/reimbursements` | Receipt-backed substitute-transport claims (kind allowlisted, claimant access to staff-uploaded receipts, self-review blocked, unique live-claim index `idx_reimb_live_ride` per ride), resubmit on return, transport review queue (approve/return/reject), finance payout queue & monthly payout batches (`payout_batches`, `batch_id`, UTF-8 BOM + formula-safe CSV export, enforced 2-person `created_by != paid_by` separation, payout instructions and pay controls shown only to eligible payers) with payee verification & payment reference recording; flat area-to-area mileage fares (`area_fares`, one price per pair, either direction, with bulk XLSX/CSV matrix/list import & export via `routes/admin/fares.rs`, `fareSheet.ts`, `xlsxCodec.ts`), completion-generated volunteer driver reimbursement amounts (paying the trip's highest fare once, respecting per-ride `reimbursement_excluded`), post-event dispersal reimbursements (`routes/events/post_event.rs`), visitor special reimbursements (`kind='visitor_special'`, `routes/plan_visitors.rs`), and driver mileage-receipt claims (`kind='mileage'`) for routes with no fare yet (cell-leader traffic scope never includes claim approval) | `backend/src/routes/community/reimbursements.rs`, `payout_batches.rs`, `backend/src/routes/admin/fares.rs`, `backend/src/routes/events/post_event.rs`, `backend/src/routes/plan_visitors.rs`, `frontend/src/pages/Reimbursements.tsx`, `admin/Reimbursements.tsx`, `admin/AreaFares.tsx`, `fareSheet.ts`, `xlsxCodec.ts` |
| **Activity Cost Splitting**<br>`/events/:eventId/settle`, `/settlements`, `/costs` | Equal or custom integer-cent participant shares, church subsidies, optional payee DuitNow QR image (`payee_qr_file_id`), one-tap exact RM copy, receipt transaction reference extraction (`POST /files/{id}/extract-ref`), attended-member eligibility, draft/publish/revise lifecycle (`paid_cents` preserved across revisions so prior payments move to `needs_info` for reconciliation rather than resetting to `unpaid`), external payment proof upload, payee verification, duplicate-reference detection, share disputes, and settlement closure | `backend/src/routes/settlements/`, `frontend/src/pages/Settlements.tsx`, `Costs.tsx` |
| **File Storage**<br>`/api/files/*` | Magic-byte validated uploads (`JPEG`, `PNG`, `WebP`, `GIF`, `HEIC`, `PDF`), 8 MB file limit (9 MB body limit), 100 uploads/member/24 h, random storage filenames, `CSP: sandbox`, forced download for PDFs, receipt transaction reference extraction (`POST /api/files/{id}/extract-ref`), and per-use access authorization (uploader, visible event cover photo, settlement organiser/payee/QR, reimbursement claimant/reviewer/finance, pickup area photos, and authorized help-guide screenshots) | `backend/src/routes/files.rs` |
| **Pickup Area Photos**<br>`/admin/settings?tab=photos`, `/admin/traffic` (Areas tab), ride page, ride request form | Up to 10 captioned photos per pickup area (`area_photos`, consolidated in `0001_init.sql`) so passengers recognise where to wait. `admin_area_photos` (view/create/update/delete): create = add and change/remove own (traffic team members), update = any caption and reorder, delete = any; Head of Traffic and area managers hold all four. JPEG/PNG/WebP only; the browser shrinks to 1600 px JPEG (drops metadata) and the server strips JPEG Exif/XMP/IPTC on attach (failing closed on malformed framing). Every active member can open the images (`can_access_file`); removing a photo deletes its file. Audited as `area.photo.add/update/delete/reorder` | `backend/src/routes/area_photos.rs`, `frontend/src/components/AreaPhotos.tsx`, `frontend/src/pages/admin/AreaPhotos.tsx` |
| **Community, Help & Guides**<br>`/`, `/help`, `/help/guides/*`, `/notifications`, `/admin/announcements` | Announcements (for every member, or for chosen groups and their sub-groups via `announcement_groups`, using the same audience rule as events in `audience.rs`: only those members see them on Home and are notified; the admin page lists all with `?manage=true`), answer-first member Help centre (prioritizing today's active ride and awaiting replies before ticket creation), support threads with claim/reply/close/reopen guards (no-op reopen on open tickets, closed tickets reject claims/replies), centralized notification engine (`backend/src/notifications/`: `meta.rs`, `mobile_push.rs`, `outbox.rs`, `ssrf.rs`, `resolve.rs`) with structured metadata (`category`, `event_type`, `priority`, `entity_type`, `entity_id`), per-user notification preferences (`GET/PUT /api/notifications/preferences` — muted categories, quiet hours, `hide_lock_details`, `driver_remind_mins` 15–180), durable Postgres outbox (`notification_deliveries`) with bounded retry/backoff dispatching Web Push, Telegram, WhatsApp, direct FCM HTTP v1 (RS256 service-account OAuth2), and direct APNs HTTP/2 (ES256 `.p8` JWT with auto `UNREGISTERED` / `410` token cleanup), auto-read on resolve (`resolve.rs`, `idx_notifications_entity_unread`, `POST /api/notifications/read-path`, `notificationSync.ts`, plus OS tray clearing on Android & iOS — writes mark the actor's notifications read and resolving actions clear shared `staff_queue` copies, restoring unread when released/withdrawn/declined, while syncing the bell, app-icon badge, and notification tray without touching trip-chat alerts until the ride opens), one-tap Telegram pairing tokens (`/api/push/telegram/link-token`) & webhook (`/api/push/telegram/webhook/{secret}`), mobile push token registry (`/api/push/mobile-token`), DNS-pinned SSRF guards & HMAC-SHA256 webhook signing, throttled offline chat alerts, SSE live updates (`/api/stream`) with polling fallback, encrypted native Web Push delivery (RFC 8291 `aes128gcm` + RFC 8292 `ES256` VAPID with self-test `/api/push/test` and automatic `404`/`410` stale-endpoint pruning), decoupled passenger & driver pickup reminders (auto-rearmed on `driver_id` or `pickup_at` changes) & escalation jobs, progressive 4-tier volunteer achievement badges (`none` → `bronze` → `silver` → `gold` → `platinum`, `user_badge_icons` custom icons via `PUT /admin/users/{id}/badges/{badge_key}/icon`, with opt-out), and bilingual step-by-step guides (member & staff audiences, formatted step text, optional step screenshots, stable step IDs, and persistent floating walkthrough card) | `backend/src/notifications/`, `backend/src/routes/community/`, `backend/src/web_push.rs`, `backend/src/jobs.rs`, `backend/src/stream.rs`, `frontend/src/notificationSync.ts`, `frontend/src/pages/Help.tsx`, `HelpGuides.tsx`, `HelpGuideDetail.tsx`, `HelpGuideEditor.tsx`, `components/GuideRunner.tsx`, `components/GuideSteps.tsx`, `guideProgress.ts`, `badgeIcon.tsx` |
| **Reports & Exports**<br>`/report`, `/admin/reports` | Role-scoped personal & staff reporting: member activity/driving/ride/reimbursement/organised-event summaries across `monthly`/`quarterly`/`yearly` periods (with per-section & badge-category redaction and PDPA `report.member_view` audit trail on non-self views), capabilities discovery (`GET /admin/reports/capabilities`), multi-domain `Overview` with period-over-period comparisons (`GET /admin/reports/overview`), `Events & Groups` per-`as_group_id` & tracked-attendance analytics (`GET /admin/reports/events`), `Demand & Shortages` by area/group/slot + area driver supply (`GET /admin/reports/demand`, scoped to own events for `cell_leader`), `Finance & Claims` with `report.finance_view` audit logging, aging alerts, monthly payout trend, batch CSV links, and strict separation of transport review (`admin_reimb_review`), finance payouts + claim-level SoD verification (`admin_reimb_pay`), and bills collection (`admin_bills`), hardened rank/allowlist badge icon customization (`PUT /admin/users/{id}/badges/{badge_key}/icon`), formula-safe UTF-8 CSV exports, and CJK-capable CP1252-safe PDF generation (`pdfWriter.ts`) | `backend/src/routes/community/reports.rs`, `backend/src/routes/admin/reports/`, `frontend/src/pages/Report.tsx`, `admin/Reports.tsx`, `admin/reports/`, `reportExport.ts`, `pdfWriter.ts` |
| **Administration & Settings**<br>`/admin`, `/admin/menu`, `/admin/audit`, `/admin/settings` | Operational dashboard & tab counts (with 24-hour pre-pickup unmatched in-group rides alerts via `alert_unmatched_24h`, `/api/admin/dashboard` `unmatched_24h_*`, and role-scoped `GET /api/admin/traffic/unmatched-24h` in Dashboard & Traffic Hub), filterable/exportable audit log (with denormalized `entity_name`), hierarchical groups & service areas, organization-wide seasonal themes (`GET /api/theme`, `PUT /api/admin/settings/theme`, `system_settings.seasonal_theme`, live SSE sync via `publish_theme`), external alert channel settings (`GET/PUT /admin/settings/alerts` storing auto-generated/rotatable P-256 VAPID keys, Telegram bot token/username, and WhatsApp webhook secrets in `app_secrets` for async `notification_deliveries` outbox dispatch), configurable data-retention & anonymisation settings (`inactive_account_retention_days` & `ride_history_retention_days`, default `0` off, `90..=3650` d, executed by `jobs::run_once`), and organization auto-lock timeout defaults (`admin_settings` restricted to `superadmin`) | `backend/src/routes/admin/`, `backend/src/web_push.rs`, `backend/src/jobs.rs`, `frontend/src/pages/admin/Dashboard.tsx`, `Audit.tsx`, `Settings.tsx`, `Menu.tsx` |
| **Shared UI, PWA Shell & Native Mobile Apps**<br>App-wide, `android/` & `ios/` | Minimalist white/neutral surfaces with logo-blue (`#1F5DB4`) primary actions, dark mode, adjustable text size, organization-wide **Seasonal Themes** (`normal`, `christmas`, `hari_raya`, `chinese_new_year`, `deepavali` via `seasonal.ts`, `SeasonalTheme.tsx`, `styles/seasonal.css`, `theme-boot.js` on Web; `SeasonalTheme.kt`/`Theme.kt` on Android; `SeasonalTheme.swift`/`Theme.swift` on iOS) with per-user opt-out and reduced-motion support, desktop sidebar `My tools` shortcuts, mobile QuickJump search & `SwipeTabs.tsx` bottom-tab navigation, tablet icon-rail, route-level lazy code splitting with single-language lazy i18n chunks (`core.{en,zh}.ts` + route-scoped namespaces), conditional `@sentry/react` loading (with capability-URL redaction), isolated feature CSS (`styles/*.css`), animated boot splash handoff, numbered & keyset pagination, PWA manifest/icons, installed-PWA header refresh & `PullToRefresh.tsx`, `robots.txt` + `X-Robots-Tag`, build-stamped auto-versioned Service Worker (`frontend/public/sw.js` — cache-first for `/assets/*`, stale-while-revalidate for unhashed static files, Origin-varying precached module reload handling, never caching `/api/*` in `CacheStorage`), and offline trip status action queue (`offlineQueue.ts`). Companion native Android app (`android/`, Play `applicationId` `com.graceride`, Kotlin namespace `org.pjstatecm.graceride`, Material 3, MVVM) mirrors the web API and session model via Retrofit (`ApiProvider`) and `AndroidKeyStore` AES-256-GCM `SecureStore`, including `AdaptiveLayout` (`AdaptiveContentFrame`, `AdaptiveTwoColumnRow`, `AdaptiveTabRow`) for phones/foldables, `NavigationSuiteScaffold` adaptive rail, `ThemeMode` switcher, `FLAG_SECURE` (`SecureScreenEffect`), Native Google Sign-In/Linking via Custom Tabs (`graceride://auth/google`), OkHttp SSE (`RealtimeStreamClient`) + FCM/UnifiedPush (`PushTokenRegistrar`, `GraceRideMessagingService`) + `WorkManager` (`BackgroundNotificationWorker`) + tray sync, `OfflineCache` + `NetworkMonitor`, native `DriveHub`, `TripChatSheet` + inline notification reply, `LiveTripLocationService` + `LiveTrackCard`, ZXing + Play Services Code Scanner QR check-in, Glance home-screen widget (`GraceRideWidget`), `Terms`, `DriverSettings`, `ProxyRiders`, `SavedAddresses`, `GrokBotStudio` (`GrokBotMotion.kt`), animated Canvas mascots + 77 lossless WebP icon assets, 4-tier badge medallions, driver trip execution on `RideDetail`, permission-gated Staff Reports entry, PDPA JSON export, and AndroidX Custom Tabs (`WebHandoff`). Companion native iOS app (`ios/`, `org.pjstatecm.graceride`, SwiftUI iOS 17+, `GraceRideKit` SPM + WidgetKit `group.org.pjstatecm.graceride` + `GraceRideUITests`) provides passkey + native Google OAuth auth, Keychain-backed cookies/widget snapshots, durable `OfflineActionQueue`, `GrokBotMotion` complex moves, CoreLocation `LiveTripLocationManager`, AVFoundation QR scanning, native Visit/CarePass/Family/Reimbursements/Settlements/Help/Report/PasskeyResets screens, PDPA JSON export, APNs + tray sync, `Localizable.xcstrings` (`899` EN/zh-Hans strings), and seasonal theme support. | `frontend/src/App.tsx`, `styles.css`, `styles/*.css`, `seasonal.ts`, `components/SeasonalTheme.tsx`, `components/PullToRefresh.tsx`, `components/Layout.tsx`, `components/SwipeTabs.tsx`, `components/ui/`, `public/sw.js`, `public/theme-boot.js`, `public/robots.txt`, `locales/`, `offlineQueue.ts`, `android/` ([`docs/ANDROID.md`](ANDROID.md)), `ios/` ([`docs/IOS.md`](IOS.md)) |
| **Capacity & Operations**<br>Backend & `scripts/` | PostgreSQL connection pool with timezone & statement timeouts, 60 s reminder/escalation/schedule loop, periodic housekeeping job, `/api/health` + binary `healthcheck` subcommand, `age`/`gpg`-capable backup/restore/drill scripts, self-hosted OSRM setup script, Bloub-style animated GIF icon generator, and synthetic 1,000-member capacity test harness | `backend/src/lib.rs`, `jobs.rs`, `backend/tests/capacity.rs`, `scripts/backup.sh`, `restore.sh`, `restore_drill.sh`, `setup_osrm_malaysia.sh`, `capacity_baseline.sh`, `generate_animated_icon_gifs.py` |

### Boundaries & Outstanding Work

- **No commercial fares or automated bank payouts:** Rides are voluntary and free of fares or commissions. Direct payment-gateway transfers and Grab booking API integrations are not built; settlements optionally display a static DuitNow QR uploaded by the payee and record external payment proofs, while volunteer/substitute reimbursement records and monthly payout batches are settled manually by finance.
- **Privacy-scoped offline storage:** `frontend/public/sw.js` caches static SPA shell assets (`/` and `/assets/*`) and handles push/notification display, intentionally never caching `/api/*` responses in `CacheStorage`. Local offline storage is strictly limited to `frontend/src/offlineSnapshot.ts` (`gr_today_rides_v1`, read-only snapshot of today's own active rides) and `frontend/src/offlineQueue.ts` (`gr_offline_actions_v1`, buffering live trip status updates when offline and auto-syncing on reconnect); `clearOfflineSnapshots()` wipes both immediately on logout, HTTP `401`, or Auto-Lock. General offline booking, editing, and transport planning are not built.
- **PWA platform capabilities:** `public/manifest.webmanifest` declares app shortcuts (My rides, Events, Notifications), `display_override` and categories. `hooks/useWakeLock.ts` holds a Screen Wake Lock during driver and passenger live location sharing, the attendance and member-pass QR modals, and the QR camera scanner, re-acquiring it when the page becomes visible again. `webShare.ts` opens the native share sheet for care links, visitor passes and check-in links, falling back to WhatsApp or copy. `appUpdate.ts` registers the service worker and shows `UpdateBanner` when an update to `sw.js` is waiting (updates no longer call `skipWaiting()` on install; the banner posts `SKIP_WAITING`) or when `/version.json` (emitted by the Vite build, id = `GITHUB_SHA` prefix or a timestamp) differs from the page's `__APP_BUILD_ID__`. `main.tsx` requests `navigator.storage.persist()` so the browser is less likely to evict the offline snapshot and queue.
- **24h unmatched ride alerts & visitor map scope:** `as_group_id` powers both per-group analytics and the 24-hour pre-pickup unmatched in-group rides alerts (`alert_unmatched_24h` + `/api/admin/dashboard` + `GET /api/admin/traffic/unmatched-24h`, scoped to own events for `cell_leader`). Visitor pages link out to external maps rather than embedding `LiveMap`.
- **Single-instance runtime assumptions:** Per-IP rate buckets, geocoding/route memory caches, SSE broadcast channels, and the 60 s background job loop run in-process. Running multiple API replicas requires moving SSE to PostgreSQL `LISTEN/NOTIFY` and guarding jobs with advisory locks.
- **Pending church governance sign-off:** Legal review of PDPA notices, final retention periods for profiles/rides/receipts, motor insurance guidance, and written PJ State CMC logo permission remain pre-launch church actions (see [Section 8](#8-compliance-pdpa--malaysian-law)).

---

## 3. User & Operational Workflows

### Membership & Account Access

1. An authorized administrator creates a single-use invitation (`/admin/members`). In production, opening `/invite/:token` in Android Chrome automatically hands off to `com.graceride` (with a `?web=1` browser fallback), while iOS probes `graceride://open/invite/<token>` and keeps the web form open. The invitee enters their details and accepts the current Terms & Privacy Notice (`TERMS_VERSION`).
2. Staff approves the pending member and assigns church groups and roles (`pending` status is strictly required, retaining any pre-assigned roles). Pending accounts are blocked from member and staff endpoints by server-side extractors regardless of how credentials are sent. A family invite is a second way onto that pending list. `/api/me/family` is allowed before approval.
3. Members sign in via passkey (WebAuthn), hardware-backed Android biometric ECDSA P-256 (`BiometricPrompt` + `AndroidKeyStore`), verified Google account (for invited members who linked their matching Google email during onboarding or in `/me?section=security`), or email + password (+ TOTP if configured; the password option stays available behind the subtle redirect line on the Login screen across Web, Android, and iOS). Self-service Forgot Password is restricted to members with a verified Google account (verified via fresh Google OAuth `prompt=login, max_age=0`); unverified members or non-members receive an error and must sign in or obtain an invitation. Accessing any non-Member page (`Transport`, `Finance`, `Admin`) requires a passkey, biometric, or 2FA-verified session (`util::require`). Members manage language, biometrics (Android), passkeys, Google linking, password, TOTP, single-use backup codes, alert channels, saved places, seasonal theme opt-out, and auto-lock timeout in `/me`.
4. Account recovery & passkey reset: Account recovery is verified offline by staff, who issue a hashed 24 h one-time link. Recovering any account that holds staff permissions requires two distinct administrators to initiate and confirm; only the confirming administrator receives the link, and completion wipes prior sessions, passkeys, biometric credentials, TOTP, and backup codes. Separately, eligible leaders (`perms::can_issue_passkey_reset`, strictly lower role; unranked `admin` limited to non-admin unranked members) can issue an enrollment-only 24 h one-time passkey reset link (`/reset-passkey#<token>`, requiring two distinct eligible leaders if the target holds privileged permissions or `last_privileged_at` within 30 days). Completing a passkey reset replaces the member's passkeys, wipes sessions/challenges, and immediately closes active SSE streams (`stream::revoke_user`).

### Requesting & Delivering a Ride

```text
pending_driver -> pending_passenger -> pending_approval -> confirmed -> in_progress -> completed
staff reassignment / transport plan -> pending_driver_confirm -> confirmed
terminal alternatives: cancelled, no_show, alt_transport
```

1. **Request:** A member submits pickup time, area, full address (or saved place with optional GPS coordinates / Leaflet drag-pin picker), destination, seats, optional return leg (plus supper intention on return), and optional assistance needs (`/rides/new`; opening from a started event today opens directly in return-only mode, and edits preserve rider, pickup area, and schedule). Frequent proxy riders (`proxy_riders`) can be selected or managed inline without losing form state, and bookers/caregivers can share a zero-login `/care/:token` Safe Arrival link (active starting 24 h before pickup; transient network/server errors display a reconnecting state and last known status without retaining private route details).
2. **Match & Approve:** A volunteer driver claims an open request (`pending_passenger`), the passenger accepts (`pending_approval`), and transport staff approves after capacity verification (`confirmed`). Before approval, drivers see only the approximate pickup area (plus area photos); approval reveals contact/address details and opens trip chat.
3. **Active Trip:** Passenger readiness (`ready`, `late`, `unable to join`) and driver updates (`delay`, `arrived at gate`, `start`, `pickup`, `no_show`, `complete`) coordinate the pickup. When web connectivity drops mid-trip, `offlineQueue.ts` buffers live trip status actions in `gr_offline_actions_v1` and flushes them automatically upon reconnect. Live GPS is accepted only during `in_progress` rides and deleted upon completion. Chat closes when the trip ends (including when the last passenger is marked `no_show`).
4. **Concurrency & Safety Guards:**
   - One active own ride per leg per member per event (`DUPLICATE_EVENT_RIDE`), and the same per-leg guard applies to each named proxy rider (backed by 64-bit advisory lock keys).
   - Drivers cannot claim rides whose pickup time has passed; unmatched/unconfirmed requests expire automatically 6 hours after pickup time.
   - Drivers can record a `no_show` only once the trip is `in_progress` and the scheduled pickup time has passed (staff retain the pre-emptive override). Completing a ride without recording pickup leaves `picked_up_at` empty.
   - Every state transition checks the expected `driver_id` and source status so stale tabs cannot act on a reassigned ride.
   - Staff approval, driver confirmation, and transport-plan saves acquire row locks on receiving drivers, verify seat capacity, attach the carpool `trip_id` atomically, and re-arm the 1-hour pickup reminder (`trg_rides_rearm_reminder`).
   - `"Unable to join"` is rejected once a passenger has been picked up. Cancelling, withdrawing, no-show, or switching to alternative transport invalidates the cached trip route.
   - Disabling a driver's account automatically returns their unstarted rides to the pool, flags confirmed rides (`needs_attention = 1`) for staff, and notifies affected passengers. Reassigning always notifies the outgoing driver.
5. **Traffic Hub & Event Transport Planning (`/admin/traffic`, `/admin/events/:id/plan`):** Staff manage upcoming event plans, ride queues (with batch selection and single-ride change drafts), live fleet tracking, and areas/photos/fares inside the unified Traffic Hub. Traffic group members can create, clone, and save multi-version plan drafts (`event_plan_drafts`) and single-ride change drafts (`ride_change_drafts`) under 10-minute single-editor lease locks, run accessibility-aware in-group auto-arrange suggestions with the explainability drawer, export the shared schedule as an ER-diagram PNG (`planImageExport.ts`) or preview/print the privacy-redacted **Return Whiteboard** (`ReturnWhiteboard.tsx`), perform after-start driver substitutions, and submit drafts to a traffic lead for approval or return. Approved plan batches commit in a single transaction under driver row locks.

### Events, Attendance, Visitors & Money

- **Events & Group Audiences:** Organisers create events as `draft` (hidden until published) or `published`, optionally with a custom icon (`events.icon`), targeting one or more groups (single events or recurring series); sub-groups automatically inherit visibility (`groups.parent_id`). Signups require a `"joining as"` group (`as_group_id`, auto-selected when unambiguous), copied onto linked event rides so historical reports remain stable if a member later changes groups. Going members can explicitly declare `"going on my own"` (`self_transport`, `POST /events/{id}/transport`), and Event Detail displays a unified `EventScheduleTimeline` with inline actions. Events can be cancelled or finished only while `published`, and cancelled events are immutable.
- **Attendance & QR Check-In:** Events enable attendance tracking by default (`attendance_enabled = 1`). Organisers can record attendance manually (only `"attended"` marks create walk-in signups; capacity increases promote waitlisted members in FIFO order, while withdrawing and rejoining resets waitlist position to the back). Self check-in opens 2 hours before start and closes 12 hours after (codes shared across multiple events prompt scanning the event's own QR). Active members can participate without booking a ride, scan the event QR code (`/events/:id/checkin?code=<checkin_code>`), or present their personal signup `pass_code`.
- **Visitor Passes & Plan Visitors:** Going members and organisers can invite a guest from the event page, booking a proxy ride and generating `/visit/:token` scoped strictly to that journey. Separately, traffic leads can record non-account visitors directly on the transport plan (`plan_visitors`) to account for car capacity and export `[Visitor]` rows without creating rides or notifications.
- **Activity Settlements:** Organisers record expenses, optional church subsidies, optional DuitNow QR image, and equal/custom integer-cent shares. Drafts can be deleted only while still `draft` (guarded atomically against concurrent publish), and only `published` bills can be closed. Revising a published bill preserves `paid_cents` and moves previously paid/pending shares to `needs_info` so reconciliations never lose payment history.
- **Reimbursements:** Substitute-transport claims require receipt uploads, transport review, and manual finance payout recording (individually or grouped into monthly `payout_batches`, showing payout instructions and pay controls only to eligible payers where `created_by != paid_by`). Completed volunteer rides on mileage-claimable events (unless flagged `reimbursement_excluded`) compute flat area-to-area fares (`area_fares`, paying the trip's highest fare once); routes with no fare yet prompt drivers to submit a mileage receipt claim (`kind='mileage'`). Organisers and traffic leads can also batch-approve post-event driver dispersal/supper claims (`routes/events/post_event.rs`), and traffic leads can initiate `visitor_special` claims (flagged if > RM 100) from the plan.
- **Help Centre & Guides:** Closed help tickets reject concurrent replies rather than silently reopening. Help editors (`admin_help.update`) author bilingual member and staff guides with step links, formatted notes, and uploaded step screenshots; users can follow guides either as a checklist or as a floating cross-page walkthrough card.

### Development & Maintenance Workflow

1. Inspect `git status` / `git diff` first and preserve unrelated working-tree changes.
2. Check server-side permissions (`perms.rs`), audience visibility (`audience.rs`), and privacy projections whenever touching endpoints or exports.
3. Run relevant backend, frontend, and browser checks ([Section 6](#6-testing--verification)) and report actual command outcomes—never extrapolate pass counts from historical runs.
4. Keep documentation consolidated in `README.md` (concise overview) and `docs/TECHNICAL.md` (complete technical reference).

---

## 4. System Architecture & Database

### Runtime Topology

```text
Clients:
  ├── Web Browser: React 19 + TypeScript + Vite SPA, Leaflet, Service Worker (sw.js), i18next (zh/en terms)
  ├── Native Android App (`com.graceride`): Kotlin + Jetpack Compose + Material 3, AndroidKeyStore AES-256-GCM CookieJar, Retrofit + OkHttp SSE, WorkManager, Glance widget
  └── Native iOS App (`org.pjstatecm.graceride`): SwiftUI iOS 17+ + GraceRideKit SPM + WidgetKit, Keychain CookieJar, Passkeys, CoreLocation, AVFoundation
  -> HTTPS / Caddy (or Cloudflare -> Host Caddy -> loopback on AIC VPS)
     -> Single Axum Rust binary (/app/grace-ride)
        ├── /api/*                      JSON REST routes + cookie auth + session_lock_guard + CSRF/rate limits
        ├── /api/theme                  Public seasonal theme configuration (live-updated over SSE)
        ├── /api/stream                 Authenticated Server-Sent Events (SSE) push channel
        ├── /api/visit/*                Isolated visitor-pass endpoints (gr_visit cookie)
        ├── /api/care/*                 Scoped caregiver Safe Arrival endpoints (hashed token)
        ├── /.well-known/assetlinks.json Digital Asset Links for Android passkeys & App Links (`com.graceride`)
        ├── /.well-known/apple-app-site-association Universal Links & Associated Domains (`IOS_APP_IDS`)
        └── /*                          Compiled SPA static assets + sw.js + /third-party-licenses.{txt,json}
     -> PostgreSQL 18 (SQLx pool, startup migrations, timezone & statement timeouts)
     -> Persistent upload directory (/data/uploads)
     -> Photon / Nominatim / OSRM (proxied autocomplete, cached geocoding & routing)
     -> In-process Tokio tasks (60s reminders/escalations/stale-rides/schedules + outbox & housekeeping)
```

### Code Ownership

| Path | Responsibility |
|---|---|
| `backend/src/main.rs`, `state.rs` | CLI entry (`healthcheck` mode or server), env validation, tracing logs, WebAuthn setup, graceful `SIGTERM`/`SIGINT` shutdown |
| `backend/src/lib.rs` | PostgreSQL connection & migration history classifier, startup initialization, Axum router & middleware stack |
| `backend/src/auth.rs`, `perms.rs`, `security.rs`, `password_policy.rs`, `attestation.rs`, `crypto.rs` | Session & visitor extractors (including `403 TERMS_REQUIRED` API Terms gate), bounded 15s `SessionCache` invalidated on permission/setting mutations, 29-page / 73-permission catalog, 14 built-in roles, 5-tier rank rules & `can_issue_passkey_reset`, `session_lock_guard` (with AAL2 ≤60 min idle-lock ceiling for privileged staff), CSRF/CSP headers, IP rate limiters, NIST SP 800-63B-4 password policy (`password_policy.rs`), Android hardware key attestation verification (incl. `keyCertSign` & CRL telemetry), and AES-256-GCM multi-key `Keyring` (`enc:v2:<kid>:` via `SECRETS_ENCRYPTION_KEYS` + `enc:v1:` fallback) |
| `backend/src/routes/`, `storage.rs` | Modularized domain HTTP handlers (`auth` including `google.rs`, `passkey_reset`, `rides`, `care`, `events`, `visitors`, `plan`, `plan_visitors`, `area_photos`, `settlements`, `files`, `community`, `admin` — including `admin/codes.rs`, `admin/ops.rs`, & SQL-aggregated `admin/reports/` `{mod,overview,events,demand,finance}.rs`, `roles` — organized into domain submodules under `backend/src/routes/*/`) plus `FileStorage` (`LocalFileStorage`, `.thumbs/` sidecar thumbnails, and per-user/total byte quotas) |
| `backend/src/codes.rs`, `workflow.rs`, `pg_listener.rs` | Cached `CodeRegistry` (`code_groups`, `code_items`, `setting_definitions`, `feature_flags`), declarative `workflow_transitions` + `entity_status_history` helpers, and PostgreSQL `LISTEN gr_config_changed` / `gr_stream_events` multi-replica SSE & cache invalidation bridge |
| `backend/src/notifications/` | Centralized notification engine (`mod.rs`, `meta.rs`, `mobile_push.rs`, `outbox.rs`, `ssrf.rs`, `resolve.rs`): metadata inference, preferences/quiet-hours filtering, durable `notification_deliveries` outbox (Web Push, FCM HTTP v1, APNs HTTP/2, Telegram, WhatsApp), DNS-pinned SSRF checks & HMAC-SHA256 webhook signing, and auto-read on resolve (`staff_queue` broadcast clearing & `/api/notifications/read-path`) |
| `backend/src/audience.rs`, `google_oauth.rs` | Shared recursive group-tree visibility SQL (`visible_events_sql`), joining-as validation, driver group matching (`MATCH_GROUP_SQL`), and Google OAuth 2.0 / OIDC PKCE client |
| `backend/src/arrange.rs`, `routing/` | Re-exports `#![forbid(unsafe_code)]` planning/TSP algorithms from `crates/graceride-core`; Photon autocomplete proxy, Nominatim geocoding, and OSRM route caching |
| `backend/src/jobs.rs`, `stream.rs`, `web_push.rs` | Isolated 1-minute reminder/escalation/stale-ride/visitor-expiry/recurring-schedule/outbox sub-jobs, orphan-file GC & retention cleanup, graceful background task join on shutdown, SSE fan-out (`publish_theme`, `revoke_user`), and RFC 8291/8292 Web Push encryption |
| `backend/src/i18n/`, `error.rs`, `util.rs`, `seed/` | Bilingual backend error/notification catalogs with q-weight `Accept-Language` parsing (`REQUEST_LANG`), denormalized `audit_logs.entity_name` audit helpers, KL-time helpers, modular dev/edge/scenario/scale demo seeding (`mod,helpers,bootstrap,core,edge,scenarios,scale,verify,cli`) |
| `backend/migrations/` | Frozen baseline schema `0001_init.sql` (re-squashed 2026-12-05, absorbing `0002`–`0007`). The next change is a new `0002_….sql`. Reference rows are `backend/seed.sql`. |
| `frontend/src/App.tsx`, `auth.tsx`, `perms.ts`, `staffNav.tsx`, `androidInviteHandoff.ts`, `notificationSync.ts` | Lazy client routing, session context, permission gates, boot splash handoff, staff navigation, Web→Native invite handoff, and notification read-path / SW tray sync |
| `frontend/src/pages/`, `components/`, `components/ui/` | Member, visitor, caregiver, and admin screens (including `TrafficHub.tsx`, `ReturnWhiteboard.tsx`, `ResetPasskey.tsx`, & `GrokBotStudioPage.tsx`); `LiveMap`, `LocationPinPicker`, `AreaPhotos`, `Chat`, `Terms`, `AutoLock`, `PullToRefresh`, `SeasonalTheme`, `SwipeTabs`, `BackNavigation`, `GuideRunner`, `GuideSteps`, and modularized shared UI primitives (`components/ui/` re-exported via `components/ui.tsx`) |
| `frontend/src/styles.css`, `prefs.ts`, `seasonal.ts`, `locales/`, `pdfWriter.ts`, `offlineSnapshot.ts`, `offlineQueue.ts`, `grokBotStudio.ts`, `fareSheet.ts`, `xlsxCodec.ts`, `wasm/` | CSS design tokens (`styles/*.css` including `seasonal.css`), theme/font-size/seasonal preferences, `en`/`zh`/`ms` locale bundles, async Worker/WASM-backed WinAnsi/JPEG CJK-capable PDF writer, streaming/bounded WASM XLSX + fare-sheet codec, offline cache/action queue & TSP stop-order fallback, WASM-backed Grok Bot Studio geometry & delta motion engine, pure-Rust QR codec (`rqrr` + SVG `qrcode`, no `qrcode` npm dep), and lazy `.wasm` loaders (`qr`, `admin`, `studio`, `member`) |
| `frontend/public/sw.js`, `theme-boot.js`, `robots.txt`, `frontend/scripts/third-party-licenses.mjs` | Privacy-safe app-shell/push service worker, pre-paint theme & seasonal boot script, crawler opt-out, and prebuild licence generator producing `/third-party-licenses.txt` and `/third-party-licenses.json` (rendered as a list by `/licences`) |
| `android/`, `docs/ANDROID.md` | Native Android client (`com.graceride`, Kotlin namespace `org.pjstatecm.graceride`, Jetpack Compose, Material 3, MVVM, `AdaptiveLayout`, `SeasonalTheme.kt`, `AndroidKeyStore` AES-256-GCM, OkHttp SSE, WorkManager, Glance widget, QR check-in, Drive Hub, Trip Chat, `LiveTripLocationService`, Fastlane Play lanes) |
| `ios/`, `docs/IOS.md` | Native iOS client (SwiftUI iOS 17+, `GraceRideKit` SPM package, WidgetKit + AppIntents, Passkeys, Live Trip CoreLocation, AVFoundation QR scanner) |
| `deploy/`, `Dockerfile`, `docker-compose.yml`, `docker-compose.dev.yml`, `scripts/`, `SECURITY.md` | Multi-stage container build, generic single-VM prod (`docker-compose.yml`) vs local dev (`docker-compose.dev.yml`) Compose configs, AIC/OSRM Compose overlays, Caddyfiles, `scripts/lib/pgpass.sh` + `backup.sh`/`restore.sh`/`restore_drill.sh`/`deploy_aic.sh`, `setup_osrm_malaysia.sh`, `capacity_baseline.sh`, and vulnerability reporting policy |

### Permission Catalog (`backend/src/perms.rs`)

Every handler checks `Page` + `Act` (`view`, `create`, `update`, `delete`), never hardcoded role names (except fixed structural invariants in [Section 7](#7-security-model)):

- **Member Area (`Area::Member` — standard member session):**
  `rides` (`V,C,U,D`), `drive` (`V,C,U,D`), `events` (`V,C,U,D`), `settlements` (`V,C,U,D`), `costs` (`V,U`), `reimbursements` (`V,C,U`), `help` (`V,C,U`), `report` (`V`).
- **Transport Area (`Area::Transport` — requires passkey/2FA session):**
  `admin_dashboard` (`V`), `admin_rides` (`V,U,D`), `admin_live` (`V`), `admin_plan` (`V,U`), `admin_events` (`V,U,D`), `admin_reimb_review` (`V,U`), `admin_announcements` (`V,C,D`), `admin_help` (`V,U`), `admin_reports` (`V`), `admin_fares` (`V,U`), `admin_area_photos` (`V,C,U,D`).
- **Finance Area (`Area::Finance` — requires passkey/2FA; never self-granted):**
  `admin_reimb_pay` (`V,U`), `admin_bills` (`V`).
- **Admin Area (`Area::Admin` — requires passkey/2FA):**
  `admin_members` (`V,U`), `admin_invites` (`V,C,D`), `admin_recovery` (`V,U`), `admin_groups` (`V,C,U,D`), `admin_areas` (`V,C,U`), `admin_roles` (`V,C,U,D`), `admin_audit` (`V`), `admin_settings` (`V,U`).

### Storage, Schema & Migrations

SQLx runs `backend/migrations/` at startup (`lib.rs::connect_db_with`) on a dedicated connection without a statement timeout before opening the request pool. Every pooled connection sets `TimeZone = <APP_TIMEZONE>`, `statement_timeout`, and `idle_in_transaction_session_timeout`.

| File | Purpose |
|---|---|
| `migrations/0001_init.sql` | **Frozen** baseline schema (`IF NOT EXISTS` DDL). Guarded by `schema_baseline.rs` — do not edit this file. |
| `migrations/0002_enhancement_plan.sql` | Phase 1–2 schema enhancements (denormalized audit search helpers, UnifiedPush / push delivery & PDPA / dynamic settings additions). |
| `migrations/0003_index_cleanup.sql` | Index optimization: drops redundant single-column `idx_rides_driver` and `idx_rides_passenger`; adds partial/composite `idx_notification_deliveries_pending_due` and `idx_rides_event_leg_status`. |
| `seed.sql` | Unified SQL reference rows: `system_settings`, `code_groups` (19), `code_items`, `setting_definitions` (8), `feature_flags` (6), `workflow_transitions` (9 workflows), all 13 canonical `areas` (inserted only when `areas` is empty so deleted areas never resurrect), 4 built-in `groups`, and all 32 starter `guide_workflows`. Applied idempotently on every open via `lib.rs::apply_reference_seed_pool`. Does not overwrite admin edits or insert demo members. |

**Migration & Data Conventions:**
- **Upgrade safety (`lib.rs::classify_history`):** Keep `0001_init.sql` untouched and add only new numbered `NNNN_*.sql` migrations (replay-safe with `IF NOT EXISTS` / guarded blocks). `scripts/deploy_aic.sh` and `.github/workflows/deploy.yml` also check `_sqlx_migrations` count before deploying an older binary to block accidental schema drift rollback (overridable via `ALLOW_SCHEMA_DRIFT_ROLLBACK=1`). If version 1 matches a deployment but a later applied file was modified or is missing from the binary, startup halts with an error.
- **Constraint validation:** Add new `CHECK` constraints `NOT VALID` and validate in a guarded block that logs a warning on legacy offending rows rather than aborting deployment. Inspect unvalidated constraints via `SELECT conrelid::regclass, conname FROM pg_constraint WHERE NOT convalidated;`.
- **Timestamps & Money:** Times are stored as local `YYYY-MM-DDTHH:MM[:SS]` text in `APP_TIMEZONE` (default `Asia/Kuala_Lumpur`), read in Rust via `util::local_now()` / `util::now()` and in SQL defaults via `app_now()`. Pass query cutoffs from Rust parameters rather than `LOCALTIMESTAMP`. Monetary amounts are integer cents (`BIGINT`); boolean flags on legacy tables use checked `BIGINT` `0`/`1`; emails are enforced lowercase.
- **Roles & JSONB:** Application writes comma-separated role names to `users.roles`, which database triggers synchronize into `member_roles` (the table read by authorization checks). Structured payloads (`guide_workflows.steps`, `settlement_revisions.snapshot`, `invites.group_ids`, `event_plan_drafts.assignments`, `event_plan_drafts.visitors`, `user_notification_prefs.muted_categories`, `code_items.metadata`, `feature_flags.rollout_group_ids`) use `JSONB`.
- **Code Setup & Endpoints:** Master reference codes are exposed via `GET /api/codes` (`ETag` + `304`) and `GET /api/features`, managed under `/api/admin/codes` & `/api/admin/settings/features` (live-reloaded via `pg_notify` + SSE `'codes'`), with workflow metadata at `/api/admin/workflow/*` and fare history at `/api/admin/settings/fares/history`.
- **Lists & Real-Time Updates:** Endpoints use either numbered pagination (`page`/`limit` envelope) or keyset cursors (`items` + `next_before`) backed by composite `(timestamp, id)` indexes. Authenticated SSE (`/api/stream`) nudges active tabs to refetch without requiring WebSockets.

---

## 5. Configuration & Deployment Runbook

### Environment Variables (`backend/src/state.rs`, `routing/mod.rs`)

| Variable | Default | Notes / Validation |
|---|---|---|
| `DATABASE_URL` | `postgres://localhost/grace_ride_dev` | PostgreSQL connection URL |
| `PUBLIC_URL` | `http://localhost:5173` | Canonical browser URL; WebAuthn RP ID binds to its host. Must be `https://` outside localhost |
| `BIND` | `127.0.0.1:8080` | Socket address for the Axum HTTP listener (`0.0.0.0:8080` in Docker) |
| `DEV_MODE` | `false` | Seeds demo data and relaxes MFA for password logins; **refused unless `PUBLIC_URL` is localhost** |
| `SECRETS_ENCRYPTION_KEY` | *(unset in dev)* | 64-hex-char (or 32-byte base64) key for AES-256-GCM encryption of TOTP secrets and `app_secrets` at rest; **required when `DEV_MODE=false` on `https://`** |
| `ADMIN_EMAIL` | *(unset)* | On first production boot, creates initial `superadmin` + `admin` and logs a one-time passkey setup link |
| `UPLOAD_DIR` | `./data/uploads` | Persistent directory for validated receipt and photo uploads (`/data/uploads` in Docker) |
| `STATIC_DIR` | *(unset)* | Path to built SPA (`frontend/dist` or `/app/web`) served by Axum in production |
| `TRUST_PROXY` / `TRUSTED_PROXY_COUNT` | `false` / `1` | Trust `X-Forwarded-For` hops (`1..=8` from right when `TRUSTED_PROXY_COUNT` is set; otherwise skips trailing internal proxy IPs) — enable only behind Caddy |
| `LOG_FORMAT` | `text` | Set to `json` in production for structured JSON stdout logging |
| `RUST_LOG` | `grace_ride=info,tower_http=info` | Tracing filter (`grace_ride=info,tower_http=warn` recommended in production) |
| `APP_TIMEZONE` | `Asia/Kuala_Lumpur` | IANA timezone; **choose once before real data exists** (changing later does not convert stored text times) |
| `DB_MAX_CONNECTIONS` | `10` | Pool size (`1..=100`); keep below PostgreSQL `max_connections` (`20` on AIC VPS) |
| `DB_ACQUIRE_TIMEOUT_SECS` | `5` | Pool checkout timeout (`1..=120`) |
| `DB_STATEMENT_TIMEOUT_SECS` | `15` | Per-statement limit in seconds (`0..=3600`, `0` = unlimited; migrations are exempt) |
| `MAX_LIVE_DRIVERS` | `10` | Concurrent active GPS-sharing drivers cap (`1..=100`) |
| `SESSION_TIMEOUT_MINS` | `15` | Initial default org auto-lock timeout in minutes (`0` = disabled; editable in `/admin/settings`) |
| `CHAT_RETENTION_DAYS` | `180` | Days after trip completion before trip chat messages are purged |
| `NOTIFICATION_RETENTION_DAYS` | `90` | Days read notifications are kept (`7..=3650`; unread kept `max(365, value)` days) |
| `AUDIT_RETENTION_DAYS` | `730` | Days audit log entries are retained |
| `HOUSEKEEPING_INTERVAL_MINS` | `60` | Minutes between retention/session/empty-trip cleanup runs (`1..=1440`; reminders always tick every 60 s) |
| `ROUTING_ENABLED` | `true` | Set `false` to keep all addresses in-house (uses straight-line GPS estimates and disables autocomplete) |
| `OSRM_URL` | `https://router.project-osrm.org` | OSRM routing base URL (**self-host before production launch**) |
| `NOMINATIM_URL` | `https://nominatim.openstreetmap.org` | Nominatim geocoding base URL |
| `PHOTON_URL` | `https://photon.komoot.io` | Photon address-autocomplete base URL |
| `GEOCODER_USER_AGENT` | `GraceRide/0.1` | Set contact URL/email for Nominatim policy compliance (e.g. `GraceRide/0.1 (+https://…)`) |
| `GEOCODER_COUNTRY` | `my` | ISO country bias/filter for geocoding and autocomplete |
| `PUSH_ALLOWED_HOSTS` | *(built-in browser push hosts)* | Optional comma-separated host or `.suffix` override for Web Push subscription endpoints outside `DEV_MODE` |
| `SENTRY_DSN` | *(unset)* | Optional Sentry DSN for backend panic/error monitoring (blank disables Sentry; never enable with PII payloads) |
| `VITE_SENTRY_DSN` / `VITE_APP_VERSION` | *(unset)* | Optional Vite build-time env vars enabling frontend Sentry error reporting and release tagging (`frontend/src/main.tsx`) |
| `TURNSTILE_SITE_KEY` / `TURNSTILE_SECRET_KEY` | *(unset)* | Optional Cloudflare Turnstile keypair (both must be set to enable; dummy test keys and non-HTTPS verify URLs are refused outside localhost) |
| `TURNSTILE_VERIFY_URL` | `https://challenges.cloudflare.com/turnstile/v0/siteverify` | Override for Turnstile `siteverify` endpoint (primarily for local integration tests) |
| `GOOGLE_CLIENT_ID` / `GOOGLE_CLIENT_SECRET` | *(unset)* | Optional Google OAuth 2.0 / OIDC credentials enabling Google Sign-In, member Google verification, and Google-verified password reset (redirect URI `<PUBLIC_URL>/api/auth/google/callback`) |
| `GOOGLE_AUTH_URL` / `GOOGLE_TOKEN_URL` / `GOOGLE_USERINFO_URL` | Google OAuth endpoints | Optional overrides for Google OAuth endpoints (must use `https://` outside localhost; primarily for integration tests) |
| `ANDROID_CERT_SHA256_FINGERPRINTS` | *(unset)* | Optional comma-separated 32-byte colon-hex SHA-256 signing fingerprints (`AA:BB:...`) serving `/.well-known/assetlinks.json` and registering `android:apk-key-hash:` WebAuthn origins for native Android passkeys (`com.graceride`) |
| `REQUIRE_BIOMETRIC_ATTESTATION` | `true` outside `DEV_MODE` when Android certs are set | Enforce Android hardware key attestation on biometric credential enrollment (requires `ANDROID_CERT_SHA256_FINGERPRINTS` outside `DEV_MODE`) |
| `ANDROID_ATTESTATION_ROOT_SPKI_SHA256` | Google hardware attestation roots | Optional comma-separated 64-hex-char root CA SPKI SHA-256 overrides for Android key attestation chain verification |
| `IOS_APP_IDS` | *(unset)* | Optional comma-separated Apple App IDs (`<TEAM_ID>.<BUNDLE_ID>`) serving `/.well-known/apple-app-site-association` for iOS Universal Links and Passkey Associated Domains |
| `ALLOW_PLAINTEXT_PRE_ROLL_DUMP` | `false` *(deploy script env in `/opt/grace-ride/secrets.env`)* | Escape hatch allowing unencrypted pre-roll DB dumps during AIC deploys only when neither `BACKUP_AGE_RECIPIENT` (`age`) nor `SECRETS_ENCRYPTION_KEY` (`openssl`) is configured |
| `TEST_DATABASE_URL` | `postgres://localhost/grace_ride_test` | Test-only PostgreSQL URL used by Cargo integration tests and `scripts/capacity_baseline.sh` (**never** point at production) |
| `PG_CONTAINER` / `DOCKER_DB_CONTAINER` | *(unset)* | Optional running PostgreSQL container name (e.g. `grace-ride-db`) used by `scripts/backup.sh`, `scripts/restore.sh`, and `scripts/restore_drill.sh` via `docker exec` |
| `BACKUP_SCHEMA` | *(all schemas)* | Optional PostgreSQL `--schema` filter for `scripts/backup.sh` (used by isolated integration test schemas) |
| `REQUIRE_ENCRYPTION` | `true` | Default-on: `scripts/backup.sh` refuses to write unencrypted archives unless `BACKUP_AGE_RECIPIENT` or `BACKUP_GPG_RECIPIENT` is set (set `false` only for unencrypted test archives) |
| `BACKUP_AGE_RECIPIENT` / `BACKUP_GPG_RECIPIENT` | *(unset)* | Public `age` recipient (`age1…`) or GPG recipient used by `scripts/backup.sh` to encrypt archives at rest |
| `BACKUP_AGE_KEY_FILE` | *(unset)* | Path to private `age` identity key used by `scripts/restore.sh` and `scripts/restore_drill.sh` to decrypt `.tar.gz.age` archives |
| `ADMIN_DATABASE_URL` | *(unset)* | Maintenance PostgreSQL URL (e.g. `postgres://localhost/postgres`) used by `scripts/restore_drill.sh` to create/drop disposable drill databases |
| `OSRM_DATA_DIR` | `./osrm-data` (`/opt/grace-ride/osrm-data` in Compose) | Host directory storing pre-processed Malaysia/Singapore/Brunei OSRM MLD graph files |

### Option A: Standard Single-VM Deployment (`docker-compose.yml`)

Suitable for a standalone Linux VM (e.g. 1 vCPU / 1–2 GB RAM) where Docker Compose runs PostgreSQL 18 (`database` internal network only), the Grace Ride container (`init: true`, `512m` memory / `512` PID caps), and Caddy (`frontend` network only, automatic Let's Encrypt HTTPS with `X-Forwarded-For` overwritten from `{client_ip}`):

1. Point DNS `A`/`AAAA` records (e.g. `ride.pjstatecmc.org`) at the server and open TCP `80`/`443` (plus UDP `443` for HTTP/3).
2. Install Docker + Compose plugin, copy the repository, and configure `.env.production`:
   ```bash
   cp deploy/.env.production.example .env.production
   # Edit DOMAIN, ACME_EMAIL, PUBLIC_URL, ADMIN_EMAIL, POSTGRES_PASSWORD (keep DEV_MODE=false)
   ```
3. Build and start the stack:
   ```bash
   docker compose --env-file .env.production up -d --build
   ```
4. Retrieve the initial administrator's one-time passkey setup link and open it on their device:
   ```bash
   docker compose logs app | grep "one-time link"
   ```
5. Verify health:
   ```bash
   curl -fsS https://ride.pjstatecmc.org/api/health
   ```
6. **Updates:** `git pull && docker compose --env-file .env.production up -d --build`.

### Option B: AIC Cloud VPS Automated Deployment (`.github/workflows/deploy.yml`)

Production deploys to `https://graceride.saliminn.my` on the shared AIC VPS (`deploy/docker-compose.aic.yml` + `deploy/graceride.Caddyfile`):

- **Architecture:** Host Caddy owns ports `80`/`443` and reverse-proxies `graceride.saliminn.my` to `127.0.0.1:8090` using a Cloudflare Origin CA certificate (`/etc/caddy/certs/graceride-origin.{pem,key}` under Cloudflare **Full (strict)** mode, with SSE buffering disabled on `/api/stream` and `X-Forwarded-For` overwritten from `{client_ip}`). PostgreSQL (`grace-ride-db`, tuned to `max_connections=20`) stays internal on the Docker `database` network. Secrets live in `/opt/grace-ride/secrets.env`.
- **Self-Hosted Malaysia Routing (`deploy/docker-compose.osrm.yml`):** Run `scripts/setup_osrm_malaysia.sh /opt/grace-ride/osrm-data` once to download and checksum-verify Geofabrik's Malaysia/Singapore/Brunei extract (`md5sum`, `md5`, or `openssl dgst -md5` fallback) and build an MLD routing graph, set `OSRM_URL=http://grace-ride-osrm:5000` in `/opt/grace-ride/secrets.env`, and launch with `-f /opt/grace-ride/docker-compose.aic.yml -f /opt/grace-ride/docker-compose.osrm.yml`. Alternatively, set `ROUTING_ENABLED=false` in `secrets.env` to keep all addresses in-house using straight-line GPS estimates.
- **CI-Gated Rollout:** Pushing to `master` runs `.github/workflows/ci.yml`. Only when CI succeeds (or via manual `workflow_dispatch` on `master`) does `deploy.yml` build a `linux/amd64` image via `docker/setup-buildx-action` + `docker/build-push-action` with GitHub Actions layer caching, verify ≥1.5 GB free disk, sync `deploy/docker-compose.aic.yml` and `deploy/docker-compose.osrm.yml` into `/opt/grace-ride/` (preserving `.prev` copies for rollback), ensure `grace-ride-db` is running and healthy (supporting first boot on a fresh VPS), take an encrypted pre-roll PostgreSQL dump in `/opt/grace-ride/pre-roll-backups/pre-<SHA>.dump.{age,enc}` (using `BACKUP_AGE_RECIPIENT` + `age`, falling back to `openssl enc -aes-256-cbc -pbkdf2 -iter 200000` with `SECRETS_ENCRYPTION_KEY`, and refusing plaintext unless `ALLOW_PLAINTEXT_PRE_ROLL_DUMP=true`; `chmod 700`/`600`, keeping the latest 2 dumps when `users_before > 0`), upload and load the image tarball over SSH using the configured `VPS_PORT` and pinned `VPS_HOST_KEY`, swap the `grace-ride` app container, and verify both local `127.0.0.1:8090/api/health` and public `$PUBLIC_URL/api/health` (automatically restoring `old_tag` and `.prev` Compose files if either check fails). The same pre-roll encryption and health-check logic is available locally via `scripts/deploy_aic.sh` (`make deploy-aic`).
- **Android Play Store & iOS TestFlight Rollouts (`.github/workflows/android-play.yml`, `.github/workflows/ios-testflight.yml`):** Manual `workflow_dispatch` only (never triggered on push). Android uses Fastlane (`android/fastlane/`) and Gradle release signing to upload `com.graceride` AABs (`docs/ANDROID.md#play-releases-with-fastlane`); iOS uses Fastlane (`ios/fastlane/`) on `macos-15` to archive and upload `GraceRide.ipa` to TestFlight (`docs/IOS.md`).
- **GitHub Environment Configuration (`production`):** Secret `VPS_SSH_PRIVATE_KEY` is stored in the `production` GitHub environment; optional `VPS_USER` repository/environment variable defaults to `root`; `VPS_HOST`, `VPS_PORT`, `VPS_HOST_KEY`, and `PUBLIC_URL` are pinned directly in `.github/workflows/deploy.yml`'s `env:` block.
- **Skipping Deploy:** Include `[skip ci]` in a commit message to skip CI and deployment (note: `ci.yml` has no Markdown path filter, so regular doc commits to `master` trigger CI and deploy).
- **Rollback Caveat:** Failed rollout health checks automatically restore the previous container image tag, which does **not** undo additive SQL migrations. Always write backward-compatible additive migrations.

#### AIC TLS deployment check

Run this check before and after changing host Caddy, the origin certificate, or Cloudflare TLS settings. Record the deployment revision, UTC time and results for each run.

**Prepare rollback.** On the VPS, identify the active config and reload command with `systemctl cat caddy`. Record the Caddy version and retain the previous package if upgrading it. Record Cloudflare's current origin key agreement policy, trust settings and **Full (strict)** mode. Back up the Grace Ride site config and any other files the change will touch in a root-only directory, preserving ownership and permissions. Resolve the active `ORIGIN_CERT` and `ORIGIN_KEY` paths. For a rotation, stage the new pair under fresh filenames and keep the previous valid, trusted pair available for rollback. Record the public certificate's SHA-256 fingerprint and expiry. Keep private keys on the host.

**Check both TLS hops.** From an external machine, send a fresh request through the proxied production hostname. Use a curl build with TLS 1.3 support and a current trust store.

```sh
curl --tlsv1.3 --tls-max 1.3 --max-time 20 --silent --show-error --fail \
  --dump-header - "https://graceride.saliminn.my/api/health?tls_check=$(date +%s)"
```

Require HTTP 200 and the application's healthy response. Copy the `cf-ray` response header. In Cloudflare HTTP request logs, look up its Ray ID (omit the data-center suffix). Select a request with `OriginResponseStatus` 200 and, after a change, a fresh origin handshake (`OriginTLSHandshakeDurationMs` greater than zero). Retry if the response was cached or the origin connection was reused. Record the following fields from the same request. [Cloudflare HTTP request field definitions](https://developers.cloudflare.com/logs/logpush/logpush-job/datasets/account/http_requests/)

| Hop | Evidence |
| --- | --- |
| Client → Cloudflare | Record `ClientSSLProtocol` and `ClientTLSKeyExchangeGroup`. The result describes this curl client's connection. |
| Cloudflare → host Caddy | Record `OriginSSLProtocol` and `OriginTLSKeyExchangeGroup`. Confirm the zone still uses **Full (strict)**. |

For the proposed hybrid rollout, the target on each hop is TLS 1.3 with `X25519MLKEM768`. Record a classical group as fallback. If logs or group fields are unavailable, or the value is `UNK`, use browser connection details for the edge or the VPS check below for the origin. Record **unverified** for any hop without a measured group. A successful health request alone establishes connectivity. Use a hybrid-capable client to verify the edge target before diagnosing a classical result as an edge configuration problem.

**Verify the origin group on the VPS.** From the local hotel-app-rust checkout, use its documented AIC admin SSH identity and pinned known-hosts file. The command below streams a bounded `tcpdump` capture from the shared VPS into a private local directory. It selects IPv6 packets on the origin interface whose TCP payload starts with a TLS handshake record. The interface and origin IPv6 address shown are those used for the December 3 check.

```sh
capture_dir=$(mktemp -d) || exit 1
ssh -T -o BatchMode=yes -o IdentitiesOnly=yes -o StrictHostKeyChecking=yes \
  -o UserKnownHostsFile=deploy/credentials/aic-known-hosts \
  -i deploy/credentials/aic-vps-ed25519 -p 20049 root@162.19.81.122 \
  "timeout 80 tcpdump -p -i eth0 -U -s 2500 -w - 'ip6 and host 2001:41d0:306:277a::2450 and tcp port 443 and ip6[40+((ip6[52] & 0xf0)>>2)] = 22'" \
  > "$capture_dir/hello.pcap"
```

1. Once tcpdump reports that it is listening, run the public health request above in a second terminal. Cloudflare can reuse an existing origin connection. Allow time for a new handshake. Exit status 124 is expected when the capture reaches its time limit.
2. Open `$capture_dir/hello.pcap` locally in Wireshark. Filter on `tls.handshake.type == 1 && tls.handshake.extensions_server_name == "graceride.saliminn.my"`. Check the source IPv6 against [Cloudflare’s published ranges](https://www.cloudflare.com/ips/). Select a matching ClientHello and note its `tcp.stream` number.
3. Replace `N` with that number in `tcp.stream == N && tls.handshake.type == 2 && tls.handshake.extensions_key_share_key_exchange`. In Caddy’s ServerHello, expand **Supported Versions** and **Key Share**. Record the selected TLS version and group. Group `4588` (`0x11ec`) means `X25519MLKEM768`. The ClientHello can offer several groups. If the capture lacks a decodable pair, repeat the check or record **unverified**. [Wireshark TLS fields](https://www.wireshark.org/docs/dfref/t/tls.html) · [TLS group registration](https://www.rfc-editor.org/rfc/rfc10024.html#section-7.1)
4. Record the UTC timestamp and result, then delete the local capture. The shared interface can also see handshakes for other sites.

**Production observations, December 3, 2026.** Two separate connections to `graceride.saliminn.my` negotiated the hybrid group. Each row records the evidence for its own hop.

| Hop | Time (UTC) | Negotiated group | Evidence |
| --- | --- | --- | --- |
| Chrome → Cloudflare | About 12:05 | `X25519MLKEM768` | Chrome reported the group on the HTTP 200 health request, Ray ID `a6427112690b6da1-LAX`. A separate Cloudflare trace also reported TLS 1.3 and the same group. |
| Cloudflare → Caddy | 13:58:36 | `X25519MLKEM768` | The VPS capture matched a Cloudflare source IPv6 and Grace Ride SNI to Caddy’s TLS 1.3 ServerHello on the same connection. Caddy selected group `4588`. |

**Post-deployment verification, December 3, 2026.** After commit `8291750` deployed, both TLS hops for `graceride.saliminn.my` negotiated TLS 1.3 with `X25519MLKEM768` on separate connections.

| Hop | Time (UTC) | Time (Malaysia, UTC+8) | Evidence |
| --- | --- | --- | --- |
| Chrome → Cloudflare | 14:47:26 | 22:47:26 | Chrome reported `X25519MLKEM768` on the HTTP 200 `/api/health` request with Ray ID `a6435dd41ca913e3-KUL`. |
| Cloudflare → Caddy | 14:48:12 | 22:48:12 | The VPS capture matched a Cloudflare source IPv6 address and the Grace Ride hostname to Caddy’s ServerHello on the same TCP connection. Caddy selected group `4588` (`0x11ec`, `X25519MLKEM768`). |

**Post-deployment verification, December 4, 2026.** After commit `fc2fbd2` deployed, both hops for `graceride.saliminn.my` negotiated `X25519MLKEM768` on separate connections.

| Hop | Time (UTC) | Time (Malaysia, UTC+8) | Evidence |
| --- | --- | --- | --- |
| Chrome → Cloudflare | 03:13:44 | 11:13:44 | Chrome reported `X25519MLKEM768` over HTTP/3 on a fresh `/api/health` request. It returned HTTP 200 with Ray ID `a647a30c6efa9a8c-KUL`. |
| Cloudflare → Caddy | 03:13:44 | 11:13:44 | The VPS capture matched a Cloudflare source IPv6 address and the Grace Ride hostname to Caddy’s TLS 1.3 ServerHello. Caddy selected group `4588` (`0x11ec`, `X25519MLKEM768`). |

**Test real clients.** Use a test account. Record the OS, browser or app version, time, and pass/fail for each client. Confirm a fresh authenticated request reaches the origin using the request logs or Caddy access log. A cached screen can appear healthy while the API is unreachable.

| Client | Connectivity check |
| --- | --- |
| Web | Open the production URL in a private window, sign in, then reload Events. In browser network tools confirm the Events API returns 200 over HTTPS. |
| iOS | Launch the production-targeted Grace Ride app on an iPhone, sign in and refresh Events. Confirm the list loads without a connection or certificate error. |
| Android | Use the production-targeted release build on an Android phone, sign in and refresh Events. Confirm the same result. The default debug build targets the emulator's local backend. |

**Apply or roll back.** Validate the complete host config, including its imports, using the service's binary, environment, file access and config path. For a standard systemd install using the default paths:

```sh
sudo -u caddy caddy validate --config /etc/caddy/Caddyfile --adapter caddyfile &&
  sudo systemctl reload caddy
```

If validation fails, restore the staged files before reloading. If the reload causes new handshake failures, Cloudflare 525/526 responses, or a supported client loses connectivity, restore the previous Grace Ride config and matching certificate/key paths and permissions. Restore any changed Cloudflare policy or trust settings and keep **Full (strict)** enabled. If the binary changed, restore the saved compatible version as well and restart the service after validation to load that binary. For config or certificate changes alone, validate and reload as above. Preserve unrelated sites on this shared host. Repeat both hop checks and all three client tests, compare against the baseline, and record the rollback result. The app container rollback does not restore host Caddy or Cloudflare settings.

### Backups, Restore Drills & Monitoring

- **Nightly Encrypted Backups (`scripts/backup.sh`):** Dumps PostgreSQL (`pg_dump -Fc` via `DATABASE_URL` or `PG_CONTAINER=grace-ride-db`), tars the upload volume, optionally encrypts with `age` (`BACKUP_AGE_RECIPIENT=age1…`, enforceable via `REQUIRE_ENCRYPTION=true`) or `gpg` (`BACKUP_GPG_RECIPIENT`), cleans up partial/failed archives and removes the unencrypted `.tar.gz` after encryption via its `EXIT` trap, and prunes archives older than `KEEP_DAYS` (default `30`):
  ```bash
  PG_CONTAINER=grace-ride-db REQUIRE_ENCRYPTION=true BACKUP_AGE_RECIPIENT="age1..." \
    scripts/backup.sh /var/lib/docker/volumes/grace-ride_app-data/_data /srv/backups 30
  ```
  Store the `age` private key offline (the host only needs the public recipient key) and sync `/srv/backups/*.age` off-site.
- **Non-Destructive Restore Drill (`scripts/restore_drill.sh`) — run before launch and quarterly:**
  ```bash
  PG_CONTAINER=grace-ride-db BACKUP_AGE_KEY_FILE=/root/.config/grace-ride/backup-age.key \
    scripts/restore_drill.sh /srv/backups/grace-ride-YYYYMMDD-HHMMSS.tar.gz.age
  ```
  `restore_drill.sh` decrypts and restores into a disposable `grace_ride_drill_*` database (preserving query parameters on `ADMIN_DATABASE_URL` and isolating `DATABASE_URL`/`PG_CONTAINER` env vars) and temporary directory without touching production, reconciles every `files.stored_name` row against extracted files on disk, prints table counts, and drops the temporary database on exit.
- **Full Production Restore (`scripts/restore.sh`):**
  ```bash
  docker compose stop app
  PG_CONTAINER=grace-ride-db BACKUP_AGE_KEY_FILE=/root/.config/grace-ride/backup-age.key \
    scripts/restore.sh /srv/backups/grace-ride-YYYYMMDD-HHMMSS.tar.gz.age /var/lib/docker/volumes/grace-ride_app-data/_data
  docker compose start app
  ```
  Always take a fresh backup before restoring over production.
- **Monitoring, Storage & Scheduled Backups:** Point an external uptime monitor at `GET /api/health` (returns `200` with `{ status, db, version, db_latency_ms, uptime_secs }` or `503` on DB failure; container `HEALTHCHECK` runs `/app/grace-ride healthcheck`). Privileged operators (`admin_settings:view`) can inspect pool, SSE connections, `session_cache_entries`, outbox state, `files_storage_bytes`, `attestation_crl`, and `codes_etag` via `GET /api/admin/health/detail` or scrape Prometheus exposition metrics via `GET /api/admin/metrics`. Uploads enforce `MAX_USER_STORAGE_BYTES` (default 100 MB) and `MAX_TOTAL_STORAGE_BYTES` (default 5 GB) with cached `?thumb=1` sidecars (`private, max-age=31536000, immutable` on `CacheableMedia`). Automated scheduling templates live in `scripts/backup_cron.example` and `deploy/grace-ride-backup.{service,timer}`, `deploy/docker-compose.aic.yml` configures Postgres 18 query/checkpoint/timeout tunables, and `.github/workflows/ci.yml` includes a weekly scheduled `security-audit` job (`cargo audit` + `npm audit --omit=dev --audit-level=high`). Monitor Docker JSON logs for `background job failed`, HTTP `5xx`, `rate limited`, and `blocked cross-origin request`.

---

## 6. Testing & Verification

`.github/workflows/ci.yml` is the authoritative verification pipeline (PostgreSQL 18 service container, Rust stable fmt/clippy/test/audit, Playwright `v1.65.0-noble` frontend lint/unit/build/e2e/audit, Android JDK 17 `:app:testDebugUnitTest` / `:app:testReleaseUnitTest` / `:app:lintDebug` / `:app:assembleDebug` / `:app:compileDebugAndroidTestKotlin` plus disposable-key `:app:assembleRelease` & API 36 emulator cold-start smoke check via `scripts/test_android_release.sh`, iOS `macos-15` `GraceRideKit` `swift test` + unsigned Simulator `xcodebuild`, and Docker image build).

### Local Verification Commands

**WebAssembly & Backend** (uses disposable per-test schemas inside `TEST_DATABASE_URL` and cleans up stale test schemas automatically—**never** point `TEST_DATABASE_URL` at a real database):

```bash
./scripts/build_wasm.sh                  # compiles pkg/{qr,admin,studio,member} + extracts wasm-licenses.json
./scripts/build_mobile_ffi.sh            # builds graceride-ffi + generates Kotlin/Swift UniFFI bindings
createdb grace_ride_test                 # once (or `make db-up` via docker-compose.dev.yml)
cargo test -p graceride-core --all-features --locked
cd backend
export TEST_DATABASE_URL=postgres://localhost/grace_ride_test
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --locked
cargo audit                              # advisory ignores live in .cargo/audit.toml and backend/.cargo/audit.toml

# Optional helper: print the default permission matrix for all 14 built-in roles
cargo run --example role_matrix
```

**Frontend & Browser E2E:**

```bash
cd frontend
npm ci
npm run lint                             # ESLint + jsx-a11y + react-hooks (--max-warnings 0)
npm run typecheck                        # tsc -b across app, test, and node project references
npm run test                             # Vitest + Testing Library suites
npm run build                            # prebuild license bundle + tsc -b + vite build
npm run test:e2e                         # Playwright suites against vite preview (:4173)
npm audit --omit=dev --audit-level=high
```

**Native Android Tests:**

```bash
cd android
./gradlew :app:testDebugUnitTest        # 216 JVM unit tests across 19 test files (MockWebServer & ViewModel suites)
./gradlew -Pandroid.onlyEnableUnitTestForTheTestedBuildType=false :app:testReleaseUnitTest
./gradlew :app:lintDebug                # Android Lint
./gradlew :app:connectedDebugAndroidTest # 60 Compose UI tests across 10 files (emulator/device)
# Release APK startup & App Links smoke test on connected emulator:
bash ../scripts/test_android_release.sh
```

**Native iOS Tests (`macOS + Xcode`):**

```bash
make test-ios                           # 46 GraceRideKit SwiftPM unit tests across 12 suites + unsigned Simulator xcodebuild (incl. GraceRideUITests)
```

> [!WARNING]
> **Visual Baselines:** Playwright screenshot baselines (`frontend/e2e/visual.spec.ts-snapshots/*-linux.png`) are rendered inside `mcr.microsoft.com/playwright:v1.65.0-noble`. Keep the container tag in `.github/workflows/ci.yml` synced with `@playwright/test` in `frontend/package-lock.json`, and regenerate visual snapshots in that Linux container rather than macOS.

### Test Suite Inventory

| Layer | Suites | Coverage Scope |
|---|---|---|
| **Core API & Flows** | 59 integration test files under `backend/tests/` (including `api.rs`, `extended_features.rs`, `enhancements_plan.rs`, `security_audit_fixes.rs`, `security_remediation_f01_f08.rs`, `bughunter_remediation.rs`, `full_audit_fixes.rs`, `notifications.rs`, `notification_resolve.rs`, `passkey_reset.rs`, `google_auth.rs`, `biometric_auth.rs`, `turnstile.rs`, `scenario_matrix.rs`, `flows.rs`, `gaps.rs`, `regressions.rs`, `bugfix_regressions.rs`, `edge_data.rs`, `profile_avatar.rs`, `family.rs`, `member_bulk_approval.rs`) | End-to-end HTTP handler integration against PostgreSQL: sessions, API-level `403 TERMS_REQUIRED` gate, self-service PDPA export (`GET /api/me/export`), configurable disabled-account anonymisation & old-ride scrubbing, 24 h unmatched in-group ride alerts, passkeys (software WebAuthn), Google OAuth PKCE & reset, leader passkey resets, Android hardware biometrics, Turnstile verification, TOTP replay/rate-limits, invites, bulk member approvals, dual-admin recovery, family groups, custom avatars & Grok Bot Studio validation, rides, round-trips, saved places (`clear_coords`), recurring schedules, care links, events & series, QR passes, calendar feeds, settlements, payout batches, notification preferences/outbox/SSRF/auto-read resolve, files, session lock/auto-lock timeouts, request-size limits, security/audit regression checks, and handler error branches |
| **RBAC, Rank & Scope** | `backend/tests/perms.rs`, `rank.rs`, `leadership.rs`, `billing_scope.rs`, `reports_rbac.rs`, `audit.rs` | Dynamic role editing, 5-tier ranked chain of command, President/VP admin appointment rules, `can_issue_passkey_reset`, cell-leader scoping, finance separation, role-scoped admin reports, audit log filtering/retention/export |
| **Events, Attendance & Visitors** | `backend/tests/audience.rs`, `attendance.rs`, `event_drafts.rs`, `event_icon.rs`, `event_photo.rs`, `event_update_atomic.rs`, `visitors.rs` | Recursive sub-group visibility, single-source `audience.rs` SQL guard, masked event titles, event draft/publish/unpublish & `self_transport`, custom event icons, QR check-in windows & walk-in attendance, cover photo access, transactional audience updates, one-time visitor pass lifecycle & cookie isolation |
| **Rides, Planning & Concurrency** | `backend/tests/plan.rs`, `plan_visitors.rs`, `area_fares.rs`, `area_photos.rs`, `post_event_reimbursement.rs`, `reimbursement_event.rs`, `ride_drafts_and_reimb_exclusion.rs`, `visitor_special_reimbursements.rs`, `after_start_return_reassignment.rs`, `routing.rs`, `trip_integrity.rs`, `workflow_fixes.rs`, `workflow_review_probe.rs` | Transport planning board batch locks, multi-version plan & single-ride drafts with lease locks, plan visitors & visitor special claims, fixed area-to-area fares & bulk updates, pickup area photos & EXIF stripping, post-event & per-ride reimbursement exclusion, after-start driver substitution, geocoding/OSRM routing & privacy, carpool trip triggers, stale-assignment & proxy-rider duplicate ride guards, driver-disable ride release, readiness reminder timing & care-pass guards |
| **Admin, Help & Sorting** | `backend/tests/admin_ux.rs`, `help_desk.rs`, `guides.rs`, `rides_sort.rs`, `users_sort.rs`, `reimbursements_sort.rs` | Admin UX endpoints, support ticket claiming/closing/reopening races, step-by-step guide CRUD & step validation, allowlisted sort columns |
| **Schema & Capacity** | `backend/tests/schema_baseline.rs`, `db_audit_fixes.rs`, `db_perf_and_scenarios.rs`, `enhancements.rs`, `capacity.rs`, `scripts/capacity_baseline.sh` | Frozen `0001_init.sql` checksum, pre-squash upgrade replay without row loss, reference `seed.sql`, EXIF stripping / `ETag` / orphan-file GC / `audit_logs.entity_name` / recent sign-in enforcement, constraint/index integrity, SSD planner cost pinning & EXPLAIN scale check, synthetic 1,000-member / 10-driver fixture & reminder timing |
| **Frontend Unit (Vitest)** | 97 test files (`frontend/src/**/*.test.{ts,tsx}`, including `contract-sync.test.ts`, `api.test.tsx`, `auditFixes.test.tsx`, `ux-enhancements.test.tsx`, `extended-features.test.tsx`, `bugfixes.test.tsx`, `scenario-matrix.test.tsx`, `grok-bot-studio.test.tsx`, `grokBotMotion.test.ts`, `offlineQueue.test.ts`, `fareSheet.test.ts`, `area-photos.test.tsx`, `events-redesign.test.tsx`, `pwaCapabilities.test.tsx`, `turnstile_flows.test.tsx`, `google_auth.test.tsx`, `seasonal.test.tsx`, `androidInviteHandoff.test.ts`, `inviteHandoff.test.tsx`, `wasm/{qr,admin,member}.test.ts`, `pages/CarePass.test.tsx`, `pages/Notifications.test.tsx`, `pages/admin/Reports.test.tsx`, `admin/ReimbursementBatches.test.tsx`, `admin/TrafficHub.test.tsx`, `admin/PlanTransport.test.tsx`, `admin/planImageExport.test.ts`, plus `frontend/scripts/verify-offline-auth.mjs`) | Cross-client contract sync against `backend/src/perms.rs` and `backend/src/i18n/keys.rs`, request cancellation & auth polling hygiene, auth/public gates, Google OAuth & Turnstile flows, Web→Native invite handoff, seasonal theme rendering/opt-out, permissions, member/driver/rider/visit/care/attendance/report flows, Grok Bot Studio & motion engine, offline snapshot & action queue, Traffic Hub/plan logic/interactive multi-strategy WASM planner scenarios/Return Whiteboard/ER image export/fare sheet import-export, client-side WASM password validation & receipt extraction, admin pages/consistency/tab-counts, modal focus retention, Service Worker privacy/SWR/Origin-module-reload/redirect guards, help guides & `guideProgress` step-ID persistence, i18n key parity (`en`/`zh`), date formatting, calendar links, CSS tokens, WebAuthn helpers, CJK CP1252-safe `pdfWriter`, XML-safe `xlsxCodec` |
| **Android Unit & Compose UI** | `android/app/src/test/` (222 JVM unit tests across 25 files via MockWebServer, including `AuditFixesRegressionTest`, `BughunterRemediationTest`, `DomainTest`, `LocationServicePolicyTest`, `NotificationsTest`, `OnboardingSignupTest`, `PerformanceRegressionTest`, `PlanImagePrivacyTest`, `SecurityAndOfflineTest`), `android/app/src/androidTest/` (60 Compose UI tests across 10 files, including `ComposeUiTest`, `FoldableLayoutAndFlowsAndroidTest`, `PlanImagePrivacyAndroidTest`, `RoleAndFeatureMatrixAndroidTest`, `ScreenAuditCaptureAndroidTest`) | Retrofit API/DTO serialization, `ApiProvider` hot-swap, `AndroidKeyStore` AES-256-GCM session & widget snapshot persistence, offline cold-start lock & `OfflineCache` resilience, per-user `OfflineActionQueue`, `RealtimeStreamClient` & `NotificationHelper` channels/redaction, `LiveTripLocationService` `in_progress` policy, ride & driver trip mutations, driver vehicle settings, proxy riders, saved addresses, Grok Bot Studio & `GrokBotMotion`, event drafts/publish, cost share proof upload, redacted PNG plan export, phone/foldable adaptive UI, Compose M3 role/feature matrix & ViewModels |
| **iOS Unit & UI Tests (SwiftPM / XCTest)** | `ios/GraceRideKit/Tests/GraceRideKitTests/` (46 unit tests across 12 suites: `ApiSessionTests`, `BughunterRemediationTests`, `DomainTests`, `GrokBotAndWidgetTests`, `GrokBotMotionTests`, `LocationServicePolicyTests`, `NotifLinkRouterTests`, `OfflineActionQueueTests`, `ParityFeaturesTests`, `PersistentCookieJarTests`, `SecurityAndOfflineTests`, `ViewModelTests`), `ios/GraceRideFFI/Tests/GraceRideFFITests/` (6 XCTests over compiled 3-slice `GraceRideFFI.xcframework`), plus `ios/GraceRideUITests/` (launch/primary surface XCTest target) | URLSession cookie jar (RFC 6265), Keychain-only widget & session storage, route/deep-link sanitization, `LocationServicePolicy`, durable `OfflineActionQueue`, `GrokBotMotion` 8 complex moves, parity DTOs/permissions, seasonal theme parsing, passkey/hidden-password/reset ViewModels, offline cache & snapshot hygiene, and native Rust UniFFI round-trips (`GraceRideCoreBridge`: QR encode/decode, Grok Bot SVG, NIST password NFC validation, JPEG EXIF stripping, receipt ref extraction, fare CSV/stop-order) |
| **Browser E2E (Playwright)** | 8 spec files (`frontend/e2e/smoke.spec.ts`, `wasm-features.spec.ts`, `visual.spec.ts`, `admin-a11y.spec.ts`, `events-layout.spec.ts`, `help-guides.spec.ts`, `swipe-tabs.spec.ts`, `full-scenarios.spec.ts`) | Mocked-API routing/login smoke tests, client-side WASM password blocking & Studio SVG morphing (`wasm-features.spec.ts`), public `/care/:token` & `/visit/:token` & `/invite/:token` journeys, Terms v4 & AutoLock unlock flows, event timeline & event-day layouts, mobile swipe-tab navigation, mobile & desktop light/dark visual regression snapshots, axe accessibility scans across member and admin screens, and step-by-step guide / walkthrough navigation |

### Verification Limits (Pre-Launch Evidence Still Required)

- Playwright E2E suites run against mocked API responses; full multi-role browser journeys against a live test PostgreSQL + Axum backend should be executed before launch.
- Real-device mobile verification (iOS Safari / Android Chrome passkeys, GPS permission denial/staleness, QR camera scanning, weak cellular handoffs, and trip-end location clearing).
- Production-like backup & restore drill reconciling PostgreSQL rows with `/data/uploads` files, plus sustained concurrent load testing against self-hosted OSRM.

---

## 7. Security Model

### Protected Assets & Threat Model

Grace Ride holds home/pickup addresses, phone numbers, live trip GPS, health-related assistance flags, chat messages, and payment receipts/payee details for ~1,000 church members (many elderly). Primary threats are account takeover, unauthorized insider browsing, cross-site attacks against signed-in browsers, link preview/scanner consumption of one-time tokens, and leaked database/upload backups.

### Technical Controls

| Domain | Enforced Control | Source |
|---|---|---|
| **Invite-Only & Terms Gate** | Single-use 14-day invitation tokens; no public self-registration. Pending accounts are blocked at the extractor layer until staff approval (except `/api/me/family`). Active accounts with `terms_version < TERMS_VERSION` are blocked server-side (`403 TERMS_REQUIRED`) across protected endpoints until re-accepting Terms v4, while `/api/auth/me`, `/api/auth/terms`, `/api/me/export`, and logout remain accessible. | `routes/auth/`, `routes/admin/`, `auth.rs`, `security.rs` |
| **Passkeys, Biometrics & Staff MFA** | WebAuthn passkeys primary (with `ANDROID_CERT_SHA256_FINGERPRINTS` serving `/.well-known/assetlinks.json` and `android:apk-key-hash:` origins for native Android passkeys on `com.graceride`, plus `IOS_APP_IDS` serving `/.well-known/apple-app-site-association`); Android hardware-backed `BIOMETRIC_STRONG` ECDSA P-256 challenge-response (`/api/auth/biometric/*`, domain-separated `graceride-biometric-v1:{purpose}:{challenge}`, hardware key attestation via `attestation.rs` / `REQUIRE_BIOMETRIC_ATTESTATION`, `setInvalidatedByBiometricEnrollment(true)`, plus cold-start / 2-minute idle app-launch `BiometricGateScreen`); Google OAuth 2.0 PKCE + Google-verified password reset (`prompt=login, max_age=0`, `HttpOnly` nonce cookies); password (behind the subtle redirect prompt) + TOTP supported. Newly set/reset passwords follow **NIST SP 800-63B-4 §3.1.1.2** (`password_policy.rs`: 15-char minimum, up to 1024-byte max, Unicode NFC normalization, spaces/Unicode allowed, no forced composition rules or periodic expiry, screened against common/compromised, context-specific, repetitive, and sequential patterns, hashed with salted Argon2id, with accessible show/hide toggle and paste/autofill, plus debounced client-side WASM policy hints via `usePasswordPolicyHint` / `graceride-wasm-member` across `Login.tsx`, `Invite.tsx`, and `Profile.tsx` before authoritative server validation). Similarly, receipt uploads run best-effort local EXIF stripping (`stripImageMetadataLocal`) and client-side reference detection (`Reimbursements.tsx`) before server enforcement. Every non-Member page (`Transport`, `Finance`, `Admin`) rejects sessions lacking passkey/biometric/2FA verification (`util::require`). Android stores session cookies/secrets and widget snapshots in `AndroidKeyStore` AES-256-GCM (`SecureStore`), iOS uses Keychain (`kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly`), and Android applies `FLAG_SECURE` (`SecureScreenEffect`) on sensitive screens. | `password_policy.rs`, `routes/auth/`, `attestation.rs`, `google_oauth.rs`, `lib.rs`, `state.rs`, `util.rs`, `perms.rs`, `android/.../BiometricAuthManager.kt`, `android/.../SecureStore.kt`, `ios/.../SecureStore.swift` |
| **Session Cookies & Timeouts** | 48-char random token (~285 bits entropy) in `HttpOnly`, `SameSite=Lax`, `__Host-`-prefixed `Secure` cookie (cookie-only; `Authorization` headers are ignored). Stored solely as SHA-256 hash; tokens rotate on MFA/unlock transitions, sibling sessions revoke on credential changes, and active session count is surfaced in `/api/auth/me` (`active_sessions_count`). TTL: **12 h** max for accounts holding any staff permission (AAL2), **30 days** max for regular members (AAL1), plus server-enforced idle lock capped at **≤60 min** for privileged staff (default 15 min). Revoked on logout, disable, passkey reset, or recovery (along with calendar feed tokens, Web Push subscriptions, and active SSE streams via `stream::revoke_user`). | `auth.rs`, `security.rs`, `stream.rs`, `routes/admin/`, `routes/passkey_reset.rs` |
| **Rate Limits & Enumeration Defense** | Bounded in-memory per-IP buckets (with TTL expiry and oldest-window eviction at the 50k cap rather than locking out new addresses): login `10/min`, TOTP/unlock `10/5 min` (plus per-member TOTP & backup-code `10/5 min` limits), passkey/biometric reauth `20/5 min`, recovery `3/h`, invites `20/10 min`, visitor lookup/claim `30/10 min`, caregiver links `60/10 min`, calendar feeds `30/10 min`, uploads `30/10 min`, receipt ref extraction `30/10 min`, push test `/api/push/test` `10/10 min`, PDPA data export `/api/me/export` `3/h` per member; plus `100 uploads / member / 24 h`. Persisted per-account password login lockouts (`login_failures`) enforce both a 5-failures/15-min burst throttle and a 25-consecutive-failure cap (< NIST 100-attempt ceiling). Unknown emails, passkey-less accounts, and unknown biometric credential IDs receive indistinguishable decoy challenges to prevent member/device enumeration. | `security.rs`, `routes/auth/` |
| **Bot Protection (Turnstile)** | Opt-in via `TURNSTILE_SITE_KEY` + `TURNSTILE_SECRET_KEY` (discovered by the SPA via `GET /api/auth/turnstile`). Enforces server-side `siteverify` validation with expected `hostname` and per-flow `action` binding (`passkey_login`, `biometric_login`, `recovery_request`, `invite_accept`, `visitor_claim`) before reading/consuming one-time invite or visitor tokens; `/care/:token` stays frictionless for elderly readiness taps. | `turnstile.rs`, `routes/auth/`, `routes/visitors.rs`, `frontend/src/turnstile.ts`, `TurnstileWidget.tsx` |
| **2FA, Credential Integrity & Subscriber Alerts** | TOTP steps are single-use (atomic DB conditional update blocks replay); TOTP secrets are AES-256-GCM envelope-encrypted (`crypto.rs`). Existing authenticators cannot be silently overwritten from a session. Adding/removing passkeys, biometric credentials, Google link, password, or 2FA requires authentication within the last **15 minutes** (renewable in place via `/api/auth/passkey/reauth/*` or `/api/auth/biometric/reauth/*`). Per **NIST SP 800-63B-4 §4.6**, urgent (`priority = "urgent"`) subscriber security alerts (`notify_security_event`) are sent across registered channels whenever passwords, TOTP/backup codes, passkeys, biometrics, Google links, or recovery links are added, changed, removed, or requested. | `routes/auth/`, `crypto.rs`, `notifications/` |
| **Account Recovery & Passkey Resets** | Offline identity check → 24 h one-time SHA-256 hashed link shown once (no KBA/security questions). Privileged accounts require **two distinct administrators** (initiator ≠ approver; link shown only to approver). Finalizing wipes all old sessions, passkeys, biometric credentials, TOTP, backup codes, calendar feed tokens, and push subscriptions. Separately, eligible leaders (`perms::can_issue_passkey_reset`, strictly lower role; `admin` restricted to non-admin unranked members) can issue an enrollment-only 24 h one-time passkey reset link (`passkey_resets` in `0003_passkey_resets.sql`, requiring two distinct eligible leaders when the target holds privileged permissions or `last_privileged_at` within 30 days). Completing replaces passkeys, clears sessions/challenges, and closes active SSE streams. | `routes/admin/`, `routes/passkey_reset.rs`, `perms.rs` |
| **Visitor & Caregiver Pass Isolation** | Visitor links (`visitor_passes`) store SHA-256 hashes; `GET` previews never consume the link, while explicit `POST` claims a `gr_visit` `HttpOnly` `SameSite=Lax` cookie scoped to `/api/visit` (`VisitorPass` never yields `CurrentUser`) and closes on terminal ride state, `valid_until`, reissue, or revocation. Caregiver "Safe Arrival" links (`caregiver_passes`, `/care/:token` → `/api/care/{token}`) also store SHA-256 hashes, open 24 hours before pickup, omit street addresses and raw coordinates, mask return-leg destinations prior to approval, hide driver/vehicle details once completed, expose only pickup/driver status and pre-pickup `ready`/`delayed` actions for a single active ride, and close automatically on expiration or terminal ride states. | `routes/visitors.rs`, `routes/care.rs`, `security.rs`, `jobs.rs` |
| **CSRF, Browser & Transport Hardening** | `SameSite=Lax` cookies + mandatory `Origin` / `Sec-Fetch-Site` validation on all non-`GET` requests; strict CSP (`script-src 'self' 'wasm-unsafe-eval'`, `frame-ancestors 'none'`, conditionally extending `script-src`/`frame-src`/`connect-src` with `https://challenges.cloudflare.com` only when Turnstile is enabled, never `'unsafe-eval'`), `Permissions-Policy` (`geolocation=(self), camera=(self)` only), `X-Content-Type-Options: nosniff`, `X-Robots-Tag: noindex, nofollow` + `robots.txt`, COOP/CORP, HSTS, and Sentry capability-URL redaction. Ingress (`deploy/*.Caddyfile`) and all backend outbound `reqwest` clients pin **TLS 1.2 / TLS 1.3** (`min_tls_version(TLS_1_2)`, `use_rustls_tls`) per **NIST SP 800-52 Rev. 2**. | `security.rs`, `main.rs`, `frontend/public/robots.txt`, `deploy/*.Caddyfile`, `google_oauth.rs`, `turnstile.rs`, `routing/mod.rs`, `notifications/ssrf.rs`, `util.rs`, `jobs.rs` |
| **RBAC & Outbound Alert Safety** | Permissions stored in `roles` / `role_permissions` (`member_roles` trigger-synced). Unremovable invariants: `superadmin` always holds all 73 permissions and cannot be edited; only `superadmin` grants/revokes `superadmin`, edits a `superadmin`, or grants `admin_settings`; last active `superadmin` cannot be demoted/disabled; nobody can self-grant `Finance` permissions or strip their own `admin_roles` management right; role-permission edits cannot bypass 72 h recovery dual-control or VP acknowledgement rules; payout batch instructions and pay controls render only for eligible payers (`created_by != paid_by`); `cell_leader` traffic views and demand/monthly reports are scoped to own created events (never global) and never include claim approval. Outbound alert webhooks (`notifications/ssrf.rs`, `outbox.rs`) enforce DNS-pinned SSRF resolution (rejecting private/loopback/reserved IPs with redirects disabled and bounded HTTP reads), sign payloads with HMAC-SHA256, mask saved webhook URLs in admin responses, and neutralize spreadsheet formula prefixes (`=`, `+`, `-`, `@`, `\t`, `\r`, and `\|`, `%` in fare CSV) in payout-batch and UI CSV exports. | `perms.rs`, `routes/roles.rs`, `routes/admin/`, `routes/community/`, `notifications/`, `util.rs` |
| **Chain of Command** | 5 ranked roles: `superadmin > president > vice_president > finance > auditor`. Each tier appoints only the tier immediately below it and may command (demote/disable/enable/edit role within own permissions) strictly lower tiers—never self, peers, or superiors. Unranked roles (`admin`, `secretary`, `traffic_head`, `traffic_member`, custom) cannot touch ranked members. Appointing/demoting/disabling `admin` or granting `admin_roles.update` requires `superadmin`, `president`, or `vice_president` (VP promoting an ordinary member to `admin` must record the President's acknowledgement). Serialized under the roles-mutation database lock. | `perms.rs`, `routes/admin/`, `routes/roles.rs` |
| **Least-Privilege Projections** | Viewer-specific JSON projections: drivers see only pickup area (and only destination area on return legs) until staff approval, across `/rides`, `/plan`, and `/calendar/{token}.ics` feeds; passengers see driver phone only after approval; receipts/files and `/files/*/extract-ref` check per-use ownership/role (`files::can_access_file`) with bounded 512 KiB reads; `admin` is not implicitly `finance`; signup lists are organiser/admin-events only; hidden events mask their title as `"Church event"` on rides and calendar feeds; passenger route polylines omit segments containing other riders' pickups. | `routes/*`, `audience.rs`, `routing/` |
| **Uploads & Body Caps** | JSON/API bodies capped at `128 KB` (uploads `9 MB` body / `8 MB` file; bulk fare upload `1 MB`); names ≤60 chars, phones 10–20 chars. Magic-byte MIME verification (`JPG`/`PNG`/`WEBP`/`GIF`/`HEIC`/`PDF`), strict fail-closed EXIF/XMP/IPTC stripping on JPEG/PNG/WebP uploads (rejecting malformed framing), random disk filenames, `CSP: sandbox`, attachment ownership verification on events, settlements, and help guides. | `lib.rs`, `util.rs`, `routes/files.rs`, `routes/area_photos.rs` |
| **Live GPS & Routing Privacy** | GPS accepted only on `in_progress` rides, deleted on completion, swept when stale, capped at `MAX_LIVE_DRIVERS`. Android's `LiveTripLocationService` enforces a pre-GPS server liveness check plus SSE, watchdog, and session-lock/sign-out auto-stop. Geocoding/routing sends only address text and coordinates (never member names, phones, or client IPs; Photon is server-proxied). Geocode cache expires after 30 days; addresses are omitted from server logs. | `routes/rides/`, `routing/`, `jobs.rs`, `android/.../LiveTripLocationService.kt` |
| **Audit Trail** | Logs every state mutation (logins, failed logins with IP, sign-outs, MFA/passkey changes, role/member updates, ride/event/bill/help/draft/area-photo actions, uploads, and actor-less system escalations/expiries) naming changed fields rather than sensitive payloads. Retained for `AUDIT_RETENTION_DAYS`. | `util::audit`, `routes/admin/` |
| **Container & Supply Chain** | Non-root user (`uid 10001`), `read_only: true` rootfs, `cap_drop: [ALL]`, `no-new-privileges`, memory/PID limits; lockfiles enforced (`--locked`, `npm ci`); CI runs `cargo audit` and `npm audit` + weekly Dependabot. | `Dockerfile`, `docker-compose*.yml`, `.github/` |

### Auto-Lock, Offline Cache & Backup Codes

- **TOTP Backup Codes:** Single-use codes generated on `/me`, stored hashed (SHA-256 salted by user ID), and wiped on account recovery.
- **Server-Enforced Session Lock & Local Snapshot Hygiene:** Organization `session_timeout_mins` and per-member `auto_lock_mins` (`>0` override, `0` org default, `-1` off for regular members only; privileged staff sessions are capped at `PRIVILEGED_MAX_IDLE_MINS = 60` and reject `-1` or `>60` per NIST SP 800-63B-4 §5.2 AAL2) drive both the client `AutoLockProvider` overlay (`inert` background + QuickJump blocking) and server-side `security::evaluate_session_lock` (`sessions.locked_at` / `sessions.last_seen_at`, computed synchronously to close lock-screen race windows). Locked or idle-expired sessions are blocked (`423`) across `/api/stream`, `/api/auth/logout-all`, and protected API endpoints until re-authenticated via `/api/auth/unlock`, `/api/auth/passkey/reauth/*`, or `/api/auth/biometric/reauth/*`. On Web, locking, logging out, or receiving HTTP `401` immediately invokes `clearOfflineSnapshots()`, wiping both `gr_today_rides_v1` (`offlineSnapshot.ts`, also refused while locked) and `gr_offline_actions_v1` (`offlineQueue.ts`) from `localStorage` (and `logout` clears `gr_autolock_mins` / `gr_locked_user`), check-in codes are scrubbed from URLs into router state, and `public/sw.js` never writes `/api/*` responses or capability-token navigation URLs (`/care/*`, `/visit/*`, `/invite/*`, `/recover/*`, `?code=`) to `CacheStorage` (while still serving precached build modules across Origin-varying offline reloads). On Android, `SecureStore` (`AndroidKeyStore` AES-256-GCM) persists the locked state across offline cold starts, stores widget snapshots exclusively in Keystore (scrubbing legacy plaintext prefs), replays `OfflineActionQueue` only for the signed-in member who queued them, and wipes session cookies and `OfflineCache` synchronously on lock, sign-out, or `401`. On iOS, widget snapshots are stored exclusively in Keychain and wiped alongside cookies/caches on lock or sign-out.

### NIST Guidelines Alignment (SP 800-63-4, SP 800-52 Rev. 2, SP 800-131A Rev. 2, CSF 2.0)

Grace Ride is a private church ministry platform (not a U.S. federal agency system and not formally FedRAMP/NIST-certified) engineered to align with the latest NIST cybersecurity and digital identity standards: **NIST SP 800-63-4** (including **SP 800-63A-4**, **SP 800-63B-4**, and **SP 800-63C-4**, finalized July/August 2025), **NIST SP 800-52 Rev. 2**, **NIST SP 800-131A Rev. 2**, and **NIST CSF 2.0** (`GV`, `ID`, `PR`, `DE`, `RS`, `RC`). Regular members operate at **AAL1** (with optional phishing-resistant passkeys/biometrics), while privileged staff/transport/finance/admin workflows enforce **AAL2** (`mfa_ok == true` via WebAuthn passkeys, attested Android biometrics, or password + TOTP/backup codes).

| NIST Reference | Requirement | Grace Ride Control & Source |
|---|---|---|
| **SP 800-63B-4 §3.1.1.2** | ≥15-char minimum when password is sole factor (≥8 with MFA), ≥64-char support, Unicode & spaces allowed, no composition rules, no periodic expiry | `MIN_PASSWORD_CHARS = 15`, `MAX_PASSWORD_BYTES = 1024`, no symbol/case rules, no password rotation schedule (`backend/src/password_policy.rs`, Web `Login.tsx` / `Profile.tsx` / `Invite.tsx`) |
| **SP 800-63B-4 §3.1.1.2** | Unicode Normalization Form C (NFC) prior to validation/hashing | `password_policy::normalize_nfc` applied in `validate_new_password`, `hash_password`, and `verify_password` (`backend/src/routes/auth/mod.rs`) |
| **SP 800-63B-4 §3.1.1.2** | Compromised/common/context-specific password blocklist & actionable error | Embedded breached/common list, context terms (`graceride`, `pjstatecmc`, email, name, phone), repetitive/sequential checks → `PASSWORD_COMPROMISED` (`backend/src/password_policy.rs`) |
| **SP 800-63B-4 §3.1.1.2** | Salted, memory-hard hashing & show/paste/autofill support | Argon2id (`m=19456 KiB`, `t=2`, `p=1`, 128-bit CSPRNG salt); accessible `<PasswordInput>` toggle on Web & eye toggle on Android/iOS; paste & password-manager `autoComplete` preserved |
| **SP 800-63B-4 §3.2.2** | Online guessing rate limiting (≤100 consecutive failures cap) | 5 failures / 15 min burst throttle + `MAX_CONSECUTIVE_LOGIN_FAILURES = 25` cap in `login_failures`, plus 10/5m TOTP/backup-code caps & 11-attempt session revocation (`routes/auth/mod.rs`, `totp.rs`, `security.rs`) |
| **SP 800-63B-4 §3.1.2–3.1.9** | Phishing-resistant MFA option at AAL2 & replay-resistant OTP/lookup codes | WebAuthn/FIDO2 passkeys, Android `BIOMETRIC_STRONG` ECDSA P-256 with key attestation, single-use TOTP steps (`totp_last_step`) + AES-256-GCM secret encryption, 40-bit salted SHA-256 single-use backup codes |
| **SP 800-63B-4 §4.2, §4.6** | Re-authentication for authenticator changes, no KBA recovery, urgent subscriber alerts | 15-min recent sign-in window (`require_recent_sign_in`); offline/dual-admin recovery (no security questions); `notify_security_event` (`priority = "urgent"`) across all credential/recovery events |
| **SP 800-63B-4 §5.2, §5.3** | ≥64-bit session secrets, `HttpOnly`/`Secure` cookies, session rotation, AAL1/AAL2 overall & idle timeouts, session monitoring | 48-char random token (~285 bits), SHA-256 DB storage, `__Host-` `HttpOnly` `SameSite=Lax` cookie, rotation on elevation/unlock, 30d AAL1 / 12h AAL2 max TTL, enforced ≤60m idle lock on privileged staff (`security.rs`, Web `AutoLock.tsx`, Android/iOS `AuthRepository`), `active_sessions_count` visibility |
| **SP 800-63C-4** | Federated OIDC Authorization Code + PKCE, CSRF `state`, `nonce`, verified `sub` binding | Google OAuth uses PKCE (`S256`), single-use DB `state`, `HttpOnly` `nonce`, `email_verified == true`, and immutable `sub` matching (`google_oauth.rs`, `routes/auth/google.rs`) |
| **SP 800-52 Rev. 2 & SP 800-131A Rev. 2** | TLS 1.2/1.3 transport & approved algorithms (AES-256-GCM, SHA-256, ECDSA P-256, Argon2id) | `min_tls_version(TLS_1_2)` + `use_rustls_tls` on all outbound `reqwest` clients; `protocols tls1.2 tls1.3` in `deploy/*.Caddyfile`; `ring` AES-256-GCM / ECDSA P-256 / SHA-256 (`crypto.rs`, `biometrics.rs`, `auth.rs`) |

### Accepted Risks & Known Technical Gaps

1. **Ignored Rust Advisories (`backend/.cargo/audit.toml`):** `RUSTSEC-2023-0071` (`rsa` pulled via `webauthn-rs -> webauthn-rs-core -> crypto-glue -> rsa`; passkeys here prefer ECDSA ES256/P-256 and expose no RSA decryption oracle) and `RUSTSEC-2026-0459` (`libsqlite3-sys` pulled via `sqlx-macros-core -> sqlx-sqlite` in `Cargo.lock` only; never linked into the PostgreSQL-only binary) are ignored in `backend/.cargo/audit.toml`; re-evaluate regularly.
2. **Inline Styles in CSP:** `style-src 'unsafe-inline'` is required by Leaflet marker positioning; script execution remains locked to `'self'`.
3. **In-Memory Rate Limiter:** Per-IP rate buckets live in memory and reset on container restart (per-account auth lockouts are persisted in PostgreSQL).
4. **Encryption at Rest & Secret Storage:** TOTP secrets and `app_secrets` (Telegram token, VAPID keys, webhook secrets) are AES-256-GCM envelope-encrypted in PostgreSQL via `SECRETS_ENCRYPTION_KEY` (validated at startup on non-local HTTPS servers). `scripts/backup.sh` enforces `age`/`gpg` archive encryption by default (`REQUIRE_ENCRYPTION=true`), backup codes use per-user salted SHA-256 hashes, and live PostgreSQL volumes rely on host disk encryption. Host disk encryption and `SECRETS_ENCRYPTION_KEY` rotation runbooks remain mandatory in production.
5. **Multi-Account Admin Collusion:** Self-finance restrictions block single-account escalation (`id == u.id`), but an admin with invite + member + role permissions could theoretically create a sockpuppet account. Mitigate organizationally via multiple active admins and periodic review of `user.update`, `role.update`, and `recovery.approve` audit logs.
6. **Cloudflare-to-Origin TLS (`deploy/graceride.Caddyfile`):** Configured to load a Cloudflare Origin CA certificate (`/etc/caddy/certs/graceride-origin.{pem,key}`, overridable via `ORIGIN_CERT`/`ORIGIN_KEY`). Before production launch with real member data, provision that certificate on the host Caddy, switch Cloudflare SSL/TLS to **Full (strict)**, and optionally enable Authenticated Origin Pulls (`client_auth` block in `deploy/graceride.Caddyfile`).

### Security Pre-Launch Checklist & Vulnerability Reporting

- [ ] Host volume encryption enabled and off-site encrypted backup (`REQUIRE_ENCRYPTION=true`) + `scripts/restore_drill.sh` drill completed
- [ ] Cloudflare Origin CA certificate installed and SSL/TLS set to **Full (strict)**, verified with the [AIC TLS deployment check](#aic-tls-deployment-check)
- [ ] At least two distinct administrators enrolled with hardware/phone passkeys
- [ ] Full backend, frontend, E2E, and dependency audit suites green ([Section 6](#6-testing--verification))

**Reporting a Vulnerability:** Follow [`../SECURITY.md`](../SECURITY.md) and email the PJ State CMC IT contact configured in `.env.production` (`ACME_EMAIL`). Do not open public GitHub issues for security vulnerabilities.

---

## 8. Compliance, PDPA & Malaysian Law

> [!CAUTION]
> **Draft Legal & Compliance Review (prepared from codebase and public Malaysian legal sources — NOT legal advice).** Before production launch, PJ State CMC must have this review and the in-app Terms & Privacy Notice (`TERMS_VERSION = 4`) reviewed by Malaysian legal counsel and formally approved by church leadership.

### Compliance Summary & Action Owners

| Area | Current Implementation | Next Step & Owner |
|---|---|---|
| **PDPA s.7 Notice (English, Chinese & Bahasa Malaysia)** | Terms v4 (`frontend/src/locales/terms.{en,zh,ms}.ts`) on `/terms` | **Church:** Insert a named DPO/office contact email/phone |
| **Sensitive Data Consent (PDPA s.40)** | Explicit "Sensitive information" section in Terms v4; opt-in records `terms_accepted_at`, `terms_version`, and `terms.accept` audit log; `rides.assistance` is optional | **Counsel:** Confirm whether one combined opt-in tick suffices or a separate sensitive-data checkbox is needed |
| **Re-Consent on Material Changes** | `TERMS_VERSION = 4` (`routes/auth/invites_recovery.rs`, default updated in `0004_terms_version_4.sql`) prompts existing v1–v3 members via `TermsGate` and is enforced server-side (`403 TERMS_REQUIRED` on protected routes; `/api/auth/me`, `/api/auth/terms`, `/api/me/export`, and logout remain accessible) | **Developer:** Increment `TERMS_VERSION`, update `terms.{en,zh,ms}.ts` + new migration updating column default on future policy changes |
| **NIST Digital Identity & Transport Standards** | Terms v4 `security` section documents NIST SP 800-63-4 & SP 800-52 Rev. 2 alignment (15-char passphrases, Argon2id, AAL2 MFA/session caps, security notifications, TLS 1.2/1.3) | **Maintainers:** Periodically review breached-password blocklist and NIST/OWASP updates |
| **Visitors (No Account)** | Host invite sheet prompts host to obtain guest's consent first (`bringConsent`); `/visit/:token` displays `privacyNote` | **Counsel:** Confirm host-intermediated consent (or require a recorded host confirmation checkbox) |
| **Minors (<18)** | Terms instruct a parent/guardian to consent on behalf of minors; app does not verify age | **Church:** Collect guardian consent on ministry registration forms where youth/children ride |
| **Data Subject Rights (Access, Correction, Portability, Erasure)** | Self-service profile correction (`/me`) and JSON data portability/access export (`GET /api/me/export` → `graceride-my-data.json`, secrets redacted, 3/h limit, `pdpa.export` audit, accessible even when `TERMS_REQUIRED` is pending); account erasure uses manual admin disabling + configurable anonymisation | **Church / Ops:** Maintain SOP for manual erasure requests within the 21-day statutory response window |
| **Data Retention (PDPA s.10)** | Automated purge for GPS (trip end), chats (180 d), notifications (90 d read / 1 yr unread), audit logs (730 d), backups (30 d), plus configurable `inactive_account_retention_days` (anonymises old disabled accounts without pending reimbursements) and `ride_history_retention_days` (scrubs pickup address/destination/notes/rider phone on old terminal rides) in `/admin/settings` (`0` = off by default; `90..=3650` d) | **Church:** Set and enable final retention periods in `/admin/settings` (e.g. ~7 yrs financial records, shorter for inactive profiles) |
| **DPO & Breach Notification** | 5-step breach runbook documented below; mandatory DPO & breach rules in force since 1 June 2025 (subject to JPDP guidelines/thresholds) | **Church:** Appoint a church officer (not the developer) as DPO / responsible privacy contact |
| **Cross-Border Transfers (PDPA s.129)** | Addresses/coordinates (never names/phones) sent to UK/EU OpenStreetMap services; disclosed in Terms v4 | **Church / Ops:** Accept GDPR-jurisdiction adequacy disclosure, or self-host Nominatim & OSRM in Malaysia |
| **Third-Party Map Servers** | Nominatim geocodes cached; Photon proxied; OSRM defaults to public demo server | **Ops:** **Self-host OSRM before launch** and set `GEOCODER_USER_AGENT` contact |
| **Volunteer Transport & Insurance** | Zero-fare model stated in Terms v4; church-rate reimbursements & cost-sharing only | **Counsel & Church:** Confirm Land Public Transport Act 2010 position; verify driver licence, road tax, and motor insurance cover |
| **Software & Brand Licensing** | Proprietary [`LICENSE`](../LICENSE) + [Third-Party Notices](#third-party-notices) below | **Developer & Church:** Sign written licence + PDPA data-processor agreement (if developer hosts); obtain written church permission for PJ State CMC logo arc |

### Personal & Sensitive Data Inventory

| Data Category | Storage | PDPA Classification |
|---|---|---|
| Name, email, phone, profile photo | `users`, `files` | Personal data |
| Church membership & fellowship group | `users`, `group_members`, `event_signups` | **Sensitive personal data (religious belief)** |
| Mobility / health assistance (`wheelchair`, `oxygen`, `stroller`, etc.) | `rides.assistance` | **Sensitive personal data (physical health)** |
| Home/pickup addresses & ride schedules | `rides`, `saved_places`, `recurring_ride_schedules`, `geocode_cache` (30 d) | Personal data (high physical safety sensitivity for elderly members) |
| Active trip GPS coordinates | Memory & `rides` (deleted on trip completion) | Personal data (high safety sensitivity) |
| Payee name/phone/account, DuitNow QR & receipt uploads | `settlements`, `reimbursements`, `payout_batches`, `files` | Financial personal data |
| Trip chats, notifications, help threads, sign-in IPs & audit logs | `ride_messages`, `ride_message_reactions`, `ride_chat_reads`, `notifications`, `help_*`, `audit_log` | Operational personal data |
| Visitor & elder proxy details | `visitor_passes`, `caregiver_passes`, `proxy_riders`, proxy `rides` | Personal data of non-members / represented riders |

### Personal Data Breach Runbook

1. **Contain immediately:** Disable compromised accounts in `/admin/members` (or run `DELETE FROM sessions;` in PostgreSQL to sign out all users), rotate `.env` / `/opt/grace-ride/secrets.env` credentials, and patch the vulnerability.
2. **Assess within 24 hours:** Determine affected tables, record counts, and risk of significant harm (addresses, live location, financial details, and elderly health/assistance data carry high risk).
3. **Notify JPDP (Personal Data Protection Commissioner):** Submit notification as soon as practicable within the statutory window (72 hours under the JPDP breach notification framework—verify current JPDP form and portal).
4. **Notify affected members:** Where significant harm is likely, notify affected individuals without undue delay in plain Chinese and English with actionable protective steps.
5. **Preserve audit evidence:** Export relevant entries from `/admin/audit` and retain a permanent incident log of findings and decisions, even if notification thresholds were not triggered.

### Third-Party Map & Routing Service Policies

- **OSRM (`router.project-osrm.org`):** Community demo server capped at ~1 req/s with zero SLA. **Self-host an OSRM Malaysia extract (`OSRM_URL`) before launch** so Sunday transport planning never depends on a volunteer demo server.
- **Nominatim (`nominatim.openstreetmap.org`):** Max 1 req/s, mandatory identifying `GEOCODER_USER_AGENT` with contact details, result caching enabled (`geocode_cache`), and never used for keystroke autocomplete.
- **Photon (`photon.komoot.io`):** Fair-use server-proxied autocomplete (`≥3` chars, debounced); client IPs are never exposed.
- **OpenStreetMap Standard Tiles:** Displays mandatory `"© OpenStreetMap contributors"` ODbL attribution link in `LiveMap.tsx`. Switch to a self-hosted or commercial tile server (and update `security.rs` CSP `img-src`) if traffic outgrows community tile fair-use limits.

### Transport Law, Insurance & Liability Notes

- **Land Public Transport Act 2010:** Carrying passengers for "hire or reward" without an e-hailing/public-service licence is unlawful. Counsel must confirm that church-set flat area-to-area mileage reimbursements and event expense sharing do not constitute hire or reward.
- **Motor Insurance & Driver Vetting:** Private motor policies often exclude reward-based carriage; drivers should confirm volunteer carpooling coverage with their insurer, transport staff should verify valid driving licences and road tax manually upon driver approval, and the church should consider group volunteer personal-accident/liability cover (Malaysian law generally bars excluding liability for death or personal injury caused by negligence).
- **Electronic Consent:** Opt-in timestamps and `terms_version` records satisfy electronic agreement formation under the Electronic Commerce Act 2006.

### Legal & Technical Standards References

- Personal Data Protection Act 2010 (Act 709) & Personal Data Protection (Amendment) Act 2024 (Act A1727) — phased commencement on 1 January 2025, 1 April 2025 (cross-border transfers, data processor security duties, enhanced penalties), and 1 June 2025 (mandatory DPO, data breach notification, data portability).
- NIST Special Publication 800-63-4 (SP 800-63A-4, SP 800-63B-4, SP 800-63C-4 — *Digital Identity Guidelines*, Rev. 4, July/August 2025), NIST SP 800-52 Rev. 2 (*Guidelines for the Selection, Configuration, and Use of Transport Layer Security (TLS) Implementations*), NIST SP 800-131A Rev. 2 (*Transitioning the Use of Cryptographic Algorithms and Key Lengths*), and NIST Cybersecurity Framework (CSF) 2.0.
- OpenStreetMap [Copyright & ODbL](https://www.openstreetmap.org/copyright), [Nominatim Usage Policy](https://operations.osmfoundation.org/policies/nominatim/), and [OSRM Demo Policy](https://github.com/Project-OSRM/osrm-backend/wiki/Demo-server).

---

## 9. Copyright, Third-Party Notices & Brand Kit

### Proprietary Software Copyright

Grace Ride (恩典同行), including its source code, UI design, documentation, and brand assets in `docs/brand/`, is proprietary software (`Copyright (c) 2026 siewong007`, all rights reserved; see [`LICENSE`](../LICENSE)). PJ State CMC is granted a non-exclusive, non-transferable, royalty-free licence to host, operate, and modify the software solely for its own ministry. Both `frontend/package.json` (`"license": "UNLICENSED"`, `"private": true`) and `backend/Cargo.toml` (`publish = false`) prevent accidental public registry publication. Before launch, replace the GitHub handle in `LICENSE` with the developer's legal name and execute a short written licence and PDPA data-processing agreement between the developer and PJ State CMC.

### Third-Party Notices

#### Web Application Bundle (Distributed to Browsers)

`npm run build` automatically runs `frontend/scripts/third-party-licenses.mjs` (`prebuild`), generating `/third-party-licenses.txt` (the plain-text notice that travels with the bundle) and `/third-party-licenses.json` (the same data as `{ name, version, license, text }`) with full licence texts for all production npm packages. `/terms` links to the in-app `/licences` page, which reads the JSON and shows one folded row per package with a search box; the `.txt` stays available at its own URL for anyone who wants the raw notice.

Production dependency licence summary (`frontend/package-lock.json`, 77 resolved packages):

| Licence | Count | Notes |
|---|---|---|
| `MIT`, `ISC`, `BSD-2-Clause`, `Apache-2.0`, `MIT AND Zlib` | 72 | Permissive (60 MIT, 8 ISC, 2 Apache-2.0, 1 BSD-2-Clause, 1 MIT AND Zlib); notices bundled in `/third-party-licenses.txt`. |
| `MIT OR SEE LICENSE IN FEEL-FREE.md` (`rgbcolor`) | 1 | Used under `MIT`; notice bundled. |
| `MPL-2.0 OR Apache-2.0` (`dompurify` `3.5.1`) | 1 | Used under `Apache-2.0`; both shipped texts are included. |
| `OFL-1.1` (`@fontsource/jost`) | 1 | SIL Open Font License; may be bundled with the web app, never sold standalone. Noto Sans SC is used only as a system font fallback and is not bundled. |
| `Hippocratic-2.1` (`react-leaflet`, `@react-leaflet/core`) | 2 | **Non-OSI ethical source licence** (human-rights compliance, indemnity & arbitration clauses). Compatible with a church ministry app; if legal counsel prefers pure OSI terms, replace the thin `react-leaflet` wrapper with direct `leaflet` (`BSD-2-Clause`). |

#### Rust Backend Crates (Server-Only)

The Rust server runs on the church's infrastructure and is not distributed to end users. Across `backend/Cargo.lock`, all crates use permissive licences (`MIT`, `Apache-2.0`, `BSD`, `ISC`, `Zlib`, `Unicode`) except:
- `webauthn-rs` and sub-crates (`MPL-2.0` file-level copyleft — unmodified use creates no source-disclosure obligation; if modified and distributed externally, publish modified crate files).
- `r-efi` (`MIT OR Apache-2.0 OR LGPL-2.1+`, used under `MIT`, UEFI-only target not compiled on Linux).
- **Zero `GPL`, `AGPL`, or `SSPL` dependencies** are present in either stack.

**Whenever dependencies change**, regenerate and inspect third-party notices (writes both the `.txt` and the `.json` the `/licences` page reads):

```bash
cd frontend && node scripts/third-party-licenses.mjs
```

### Brand Asset Guide (`docs/brand/grace-ride-logo-kit/`)

The **Pilgrim Pin** mark pairs a pointed pilgrim cross (*cross fitchée*, evoking a map pin) inside the blue arc derived from the PJ State CMC church logo (obtain written church/denomination permission before public launch).

| Colour Role | Hex | Typography & Asset Rules |
|---|---|---|
| **Grace Red** (cross, `"Grace"`) | `#E8462F` | **English Wordmark:** `Jost` — `"Grace"` Bold (`700`), `"Ride"` Light (`300`). |
| **Ride Blue** (arc, `"Ride"`, UI `--primary`) | `#1F5DB4` | **Chinese Line (新市堂):** `Noto Sans SC` Medium (`500`) & Bold (`700`). |
| **Church Grey** (small text) | `#474A4F` | **Clear space:** Maintain margin ≥ width of the cross's horizontal bar. |
| **One-Colour Charcoal** | `#2B2E33` | **Minimum size:** Symbol ≥ `24 px`; below `64 px`, use the thicker-stroke `app-icon` artwork. |
| **Light Blue** (on blue surfaces) | `#CFE0F7` | **Dark / photo backgrounds:** Always use the white mark variant (`--logo-*` CSS tokens switch automatically in dark mode). |

**Asset Inventory (`docs/brand/grace-ride-logo-kit/`):**
- `svg/grace-ride-mark*.svg` & `png/grace-ride-mark*-1024.png` — standalone symbol (full-colour, white, one-colour; pure vector paths).
- `svg/grace-ride-app-icon*.svg` & `png/grace-ride-app-icon*-1024.png` — `1024 × 1024` square app icons (white and blue backgrounds; PWA icons in `frontend/public/` derive from these).
- `svg/grace-ride-logo-horizontal.svg` & `svg/grace-ride-logo-stacked.svg` — full lockups with live editable `Jost` / `Noto Sans SC` text.
- `animation/grace-ride-loading-mark.svg` & `animation/grace-ride-loading-screen.html` — animated boot splash symbol and interactive preview.
