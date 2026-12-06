<div align="center">
  <img src="docs/brand/grace-ride-logo-kit/svg/grace-ride-mark.svg" alt="Grace Ride" width="76" />

  # 恩典同行 · Grace Ride

  **Privacy-first volunteer carpooling, fellowship events, and activity cost-sharing for PJ State CMC.**

  [![Rust](https://img.shields.io/badge/Rust-Axum-000000?style=flat-square&logo=rust)](backend/)
  [![Frontend](https://img.shields.io/badge/React_19-TypeScript-1F5DB4?style=flat-square&logo=react)](frontend/)
  [![Android](https://img.shields.io/badge/Android-Compose-3DDC84?style=flat-square&logo=android)](android/)
  [![iOS](https://img.shields.io/badge/iOS-Paused-6B7280?style=flat-square&logo=apple)](docs/IOS.md)
  [![Database](https://img.shields.io/badge/PostgreSQL-18-336791?style=flat-square&logo=postgresql)](backend/migrations/)
  [![Auth](https://img.shields.io/badge/Auth-Passkeys_%26_2FA-2B7549?style=flat-square)](docs/TECHNICAL.md#7-security-model)
  [![License](https://img.shields.io/badge/License-Proprietary-474A4F?style=flat-square)](LICENSE)

  [**Quick Start**](#quick-start) · [**Highlights**](#highlights) · [**Stack**](#stack) · [**Security**](SECURITY.md) · [**Technical Manual**](docs/TECHNICAL.md)
</div>

---

## Highlights

- **Invite-Only, Passkey-First & NIST SP 800-63-4 Aligned** — Single-use member invites (with Web→Android/iOS native invite handoff), API-enforced Terms v4 consent (`en`/`zh`/`ms`, `403 TERMS_REQUIRED`) covering PDPA & NIST alignment, self-service PDPA JSON export (`GET /api/me/export`), configurable inactive-account anonymisation & ride-history retention, family lists (up to 8 people), WebAuthn passkeys, leader-issued one-time passkey resets (`/reset-passkey`), Google OAuth PKCE sign-in & verified password reset, TOTP + backup codes, 15-character Unicode NFC passphrases (no forced symbol rules/expiry, breached/context blocklist, Argon2id), urgent security change alerts, server-enforced idle lock (≤60 min AAL2 ceiling for staff), TLS 1.2/1.3 (NIST SP 800-52 Rev. 2), and 73 granular permissions across 29 pages and 14 built-in roles (plus custom roles) with a 5-tier leadership chain of command.
- **Elder-Friendly Rides** — Event-driven ride booking (with post-start event-day return-only shortcut) with area-masked pickup privacy and pickup area photos, outbound/return legs, proxy riders, saved places with GPS & drag-pin picker, active-trip GPS/ETA, offline today-rides snapshot + trip status action queue, and zero-login `/care/:token` Safe Arrival links (opening 24 h before pickup with transient reconnecting state).
- **Group Events & QR Check-In** — Draft/publish lifecycle, custom event icons, self-transport status, event-day focus banner, schedule timeline, recursive sub-group audiences, FIFO waitlists, self-service QR attendance (2 h pre-start to 12 h post-start), live ICS feeds, and one-time `/visit/:token` guest ride passes.
- **Traffic Workspace & Planning** — Unified `/admin/traffic` hub with 24-hour unmatched in-group ride alerts, drag-and-drop & mobile event ride planner, multi-version plan and single-ride change drafts with 10-min single-editor lease locks and lead approval, accessibility-aware auto-arrange with explainability drawer, ER-diagram plan image export, privacy-redacted printable Return Whiteboard, plan visitors, and atomic row-locked saves.
- **Transparent Ministry Finance** — Flat area-to-area mileage fares (with XLSX/CSV sheet import/export), post-event driver dispersal & visitor special reimbursements, integer-cent activity cost splitting with DuitNow QR & revision reconciliation, receipt-backed claims, and two-person monthly payout batches (showing payout instructions only to eligible payers).
- **Bilingual, Seasonal & Multi-Client** — Chinese and English UI (with Bahasa Malaysia PDPA notice), dark mode, adjustable text scale, admin-configurable seasonal themes (with per-user opt-out), CJK PDF exports, Grok Bot Studio & animated mascot avatars, 4-tier achievement badges, an installable PWA shell with pull-to-refresh, centralized notification preferences, auto-clearing read-on-resolve & durable outbox, a native Android app (`com.graceride`, Kotlin 2.4 / Jetpack Compose with phone/foldable adaptive UI, Drive Hub, Trip Chat, live foreground GPS, QR check-in, and Glance widget), and a native iOS app (`org.pjstatecm.graceride`, SwiftUI iOS 17+, `GraceRideKit` SPM, and WidgetKit + AppIntents).

## Quick Start

Requires **PostgreSQL 18** (or Docker via `make db-up`), **Rust** (stable), and **Bun 1.3+**.

```bash
# 1. Start PostgreSQL & the API (http://127.0.0.1:8080)
createdb grace_ride_dev        # or `make db-up` (docker-compose.dev.yml: boots dev + test DBs)
cp backend/.env.example backend/.env
cd backend && cargo run        # or `make dev-api`
```

```bash
# 2. Start the web app (http://localhost:5173)
cd frontend && bun install --frozen-lockfile && bun run dev
```

<details>
<summary><strong>Demo accounts</strong> (seeded automatically on <code>localhost</code> when <code>DEV_MODE=true</code>)</summary>

<br />

Password for all demo accounts: `GraceRide2026!` · Simulated TOTP secret: `MFRGGZDF73DGXYP3`

| Role | Account |
|---|---|
| Superadmin (`/admin/settings`) | `superadmin@example.org` |
| Admin / Leadership | `admin@example.org`, `president@example.org`, `vicepresident@example.org`, `secretary@example.org` |
| Transport / Finance | `transport@example.org`, `traffichead@example.org`, `cellleader@example.org`, `finance@example.org`, `auditor@example.org` |
| Drivers / Members | `driver@example.org`, `driver2@example.org`, `member@example.org`, `amina@example.org`, `sophie@example.org` |

</details>

## Stack

| Layer | Technology | Path |
|---|---|---|
| **API & Jobs** | Rust, Axum, SQLx, WebAuthn, Tokio, SSE | [`backend/`](backend/) |
| **Web App** | React 19, TypeScript, Vite, Leaflet, i18next | [`frontend/`](frontend/) |
| **Android App** | Kotlin 2.5, thin Jetpack Compose native shell + hardened WebView (`com.graceride`) | [`android/`](android/) |
| **iOS App** *(Paused)* | SwiftUI (iOS 17+), `GraceRideKit` SPM, WidgetKit + AppIntents — code preserved, active development & CI paused ([status](docs/IOS.md)) | [`ios/`](ios/) |
| **Database** | PostgreSQL 18 (frozen `0001_init.sql` baseline + additive `0002`–`0005` migrations, unified reference `seed.sql`) | [`backend/migrations/`](backend/migrations/) |
| **Ops & Deploy** | Docker, Caddy, OSRM, GitHub Actions, Fastlane Play rollout, encrypted backup/restore scripts | [`deploy/`](deploy/), [`scripts/`](scripts/) |

## Documentation

One authoritative file per document type:

- **[`docs/TECHNICAL.md`](docs/TECHNICAL.md)** — Authoritative engineering, architecture, configuration & compliance reference
- **[`docs/ANDROID.md`](docs/ANDROID.md)** — Native Android app architecture, capabilities, design system, signing & test guide
- **[`docs/IOS.md`](docs/IOS.md)** — Native iOS SwiftUI app architecture, pause status & resume checklist
- **[`docs/USER_MANUAL.md`](docs/USER_MANUAL.md)** — Church member & elder user guide (Chinese, elder-friendly)
- **[`docs/ADMIN_MANUAL.md`](docs/ADMIN_MANUAL.md)** — Administration, transport planning, reports & finance operations manual (Chinese)
- **[`SECURITY.md`](SECURITY.md)** — Vulnerability reporting policy and responsible disclosure runbook
- **[`CLAUDE.md`](CLAUDE.md)** — Developer & AI session conventions and repository structure
- **[`CHANGELOG.md`](CHANGELOG.md)** — Release and change history

Detailed sections in **[`docs/TECHNICAL.md`](docs/TECHNICAL.md)**:

- [Local Development & Tooling](docs/TECHNICAL.md#1-local-development--tooling) — setup, `docker-compose.dev.yml`, demo fixtures, and `Makefile` shortcuts
- [Features & Module Inventory](docs/TECHNICAL.md#2-features--module-inventory) — all 16 modules, routes, and explicit boundaries
- [User & Operational Workflows](docs/TECHNICAL.md#3-user--operational-workflows) — ride state machine, concurrency locks, and maintenance rules
- [System Architecture & Database](docs/TECHNICAL.md#4-system-architecture--database) — topology, 29-page / 73-permission catalog, frozen `0001_init.sql` baseline + additive `0002`–`0004` migrations, and unified `backend/seed.sql`
- [Configuration & Deployment](docs/TECHNICAL.md#5-configuration--deployment-runbook) — environment variables, Docker Compose, self-hosted OSRM, AIC VPS CI/CD, and encrypted backups
- [Testing & Verification](docs/TECHNICAL.md#6-testing--verification) — Cargo, Vitest, Android, and Playwright suites
- [Security Model](docs/TECHNICAL.md#7-security-model) — auth, RBAC invariants, pass isolation, privacy projections, and accepted risks
- [Compliance, PDPA & Malaysian Law](docs/TECHNICAL.md#8-compliance-pdpa--malaysian-law) — PDPA review, breach runbook, OSM/OSRM policies, and transport law
- [Copyright, Third-Party Notices & Brand Kit](docs/TECHNICAL.md#9-copyright-third-party-notices--brand-kit) — OSS licences and [`docs/brand/`](docs/brand/grace-ride-logo-kit/) guidelines

## License

Proprietary — Copyright © 2026 siewong007, licensed to PJ State CMC for ministry use. See [`LICENSE`](LICENSE) and [Third-Party Notices](docs/TECHNICAL.md#third-party-notices).
