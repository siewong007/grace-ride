# Grace Ride iOS App (`恩典同行 · Grace Ride`)

> [!WARNING]
> **Status: PAUSED (2026-12-06)** — Active native iOS development is paused while Rust core/backend optimization, the Bun frontend migration, and Web/Android work proceed. All existing source code under `ios/` (`GraceRide`, `GraceRideKit`, `GraceRideFFI`, `GraceRideWidget`, `GraceRideUITests`) and backend Apple integration (`/.well-known/apple-app-site-association`, `IOS_APP_IDS`, APNs support) remain preserved in the repository, while automated CI builds and dependency updates are suspended:
> - `.github/workflows/ci.yml`: the `ios` job is gated off (`if: false`) so `ci-gate` skips it cleanly without running `macos-15` builds.
> - `.github/workflows/ios-testflight.yml`: paused (do not trigger manual `workflow_dispatch` uploads until the resume checklist below is completed).
> - `.github/dependabot.yml`: `/ios` (`bundler`) dependency updates are commented out.
>
> ### Resume Checklist
> 1. Restore `if: needs.changes.outputs.ios == 'true'` on the `ios` job in `.github/workflows/ci.yml` and uncomment the `/ios` `bundler` block in `.github/dependabot.yml`.
> 2. On macOS with Xcode 16+, run `make test-ios` (`crates/graceride-ffi` and `scripts/build_mobile_ffi.sh` have been removed from the workspace because there were 0 callers across Android and iOS; delete `ios/GraceRideFFI/` and remove the `GraceRideFFI` test reference when iOS resumes).
> 3. Reconcile any API contracts, auth/security rules, or migrations added during the pause across `GraceRideKit`, `GraceRide`, and `Localizable.xcstrings` before re-enabling `.github/workflows/ios-testflight.yml`.
> 4. Address the paused iOS invariant/parity items identified in the Wave 2 audit (left untouched during the pause):
>    - `OfflineActionQueue.swift` + `AuthRepository.swift`: add `userId` to `QueuedRideAction`, enforce 24h action staleness TTL on flush, and add `prevId != m.id` user-switch queue clearing in `AuthRepository.refresh()`.
>    - `AuthRepository.swift::isCachedIdleExpired`: add the `hasUnlockMethod` guard (`passkeyCount > 0 || totpEnabled || devMode`) matching Android and backend `eval_lock_fields`.
>    - `Routes.swift`: add `"admin_events"` and `"admin_bills"` to `adminMenuPerms`, and reconcile `.family`, `.reimbursements`, and `.settlementNew` route gates with Android/Web.
>    - `Format.swift::KlTime.parse`: fix lowercase `z`/`t`, minute-precision UTC `Z`, and compact `+0000` offsets (which currently cause an 8-hour shift).
> 5. Address the paused Wave 4 & Wave 5 iOS parity/cleanup items:
>    - Delete `ios/GraceRideFFI/` (unwired UniFFI SPM wrapper whose Rust crate was removed in Wave 5B).
>    - Prune ~240 unused keys in `Localizable.xcstrings` and simplify manual `CodingKeys` / `init(from decoder:)` boilerplate in `GraceRideKit/API/Dtos*.swift` to Foundation `.convertFromSnakeCase`.
>    - Verify `GraceRideKit` against `contracts/golden/*.json` (`perms_contract.json`, `kltime_vectors.json`, `fare_sheet_vectors.json`, `plan_logic_vectors.json`).
>    - Add Swift property-style fuzz / deterministic vector tests covering `KlTime.parse`, `Money.equalSplit`, `Money.parseCents`, `NotifLinkRouter.resolve`, and `OfflineActionQueue` replay ordering once item 4 fixes above are applied.
> 6. **Recommended Architectural Simplification (Tier 2-Full Thin Native iOS Shell):**
>    - Mirror Android's Wave 6 architecture to eliminate ~25k LOC of duplicated SwiftUI feature screens while preserving 100% native Apple OS value:
>      1. Keep a lean native SwiftUI pre-auth / biometric / Face ID & Touch ID (`ASAuthorizationController` passkey + Keychain `SecAccessControl` biometric gate + Unlock / Pending / Terms) entry layer.
>      2. Host all authenticated workflows inside a hardened same-origin `WKWebView` backed by `WKHTTPCookieStore` ↔ `PersistentCookieJar` bidirectional Keychain sync, strict `navigationDelegate` host/HTTPS checks, and universal link forwarding (`NSUserActivity` / `/invite/`, `/visit/`, `/care/`).
>      3. Expose an origin-checked `WKScriptMessageHandler` (`window.GraceRideNative` / `webkit.messageHandlers.graceRide`) wired to `CoreLocation` (`LiveTripLocationManager` background blue bar), APNs device registration + `UNNotificationContentExtension` / inline reply, `WidgetKit` (`GraceRideWidget` timeline reload), `EventKit`, and `QLPreviewController`/`UIActivityViewController` file share.

Native Swift / SwiftUI iOS 17+ companion client for **PJ State Chinese Methodist Church — Grace Ride** (`org.pjstatecm.graceride`), alongside the shared `GraceRideKit` Swift Package (`ios/GraceRideKit`) and WidgetKit + AppIntents extension (`ios/GraceRideWidget`).

---

## Requirements

- **macOS + Xcode 16+** (`SWIFT_VERSION = 6.0` with `SWIFT_STRICT_CONCURRENCY = complete` across `GraceRideKit`, `GraceRide`, and `GraceRideWidget`; iOS `17.0` minimum deployment target, with `#available(iOS 26.0, *)` Liquid Glass progressive enhancement)
- Zero external third-party Swift Package Manager or CocoaPods dependencies (pure Apple SDK frameworks: `SwiftUI`, `Observation`, `Foundation`, `Network`, `Security`, `AuthenticationServices`, `CoreLocation`, `MapKit`, `WebKit`, `SafariServices`, `EventKit`, `PhotosUI`, `AVFoundation`, `CoreImage`, `ImageIO`, `BackgroundTasks`, `UserNotifications`, `WidgetKit`, `AppIntents`)
- **Active Xcode developer directory**: If your Mac defaults `xcode-select` to Command Line Tools, prefix commands with:
  ```sh
  export DEVELOPER_DIR="/Applications/Xcode.app/Contents/Developer"
  ```

---

## Quick Commands

| Task | Command |
|---|---|
| Run `GraceRideKit` unit tests | `make test-ios` or `DEVELOPER_DIR="/Applications/Xcode.app/Contents/Developer" swift test --package-path ios/GraceRideKit` |
| Build iOS Simulator target & UI tests (unsigned) | `DEVELOPER_DIR="/Applications/Xcode.app/Contents/Developer" xcodebuild -project ios/GraceRide.xcodeproj -scheme GraceRide -destination 'generic/platform=iOS Simulator' CODE_SIGNING_ALLOWED=NO build-for-testing` |
| Build iOS Device target (unsigned) | `DEVELOPER_DIR="/Applications/Xcode.app/Contents/Developer" xcodebuild -project ios/GraceRide.xcodeproj -scheme GraceRide -destination 'generic/platform=iOS' CODE_SIGNING_ALLOWED=NO build` |
| TestFlight upload (Fastlane) | `cd ios && bundle install && IOS_CONFIRM=upload bundle exec fastlane ios beta` |
| Open in Xcode | `open ios/GraceRide.xcodeproj` |

`.github/workflows/ci.yml` retains the `ios` job definition for `macos-15` (`swift test --package-path ios/GraceRideKit` + unsigned iOS Simulator `xcodebuild build-for-testing`), currently gated with `if: false` while iOS development is paused. `.github/workflows/ios-testflight.yml` provides manual `workflow_dispatch` Archive & TestFlight upload via Fastlane (`ios/fastlane/`, also paused).

---

## Project Layout

```
ios/
├── GraceRide.xcodeproj/           # App, WidgetKit extension & GraceRideUITests project & shared scheme
├── GraceRideKit/                  # Zero-dependency local Swift Package (macOS 14+ testable + iOS 17+)
│   ├── Package.swift
│   ├── Sources/GraceRideKit/
│   │   ├── API/                   # Codable DTOs (`Dtos`, `DtosSecondary`, `DtosParity`), JSONValue, URLSession HTTP + multipart + SSE clients
│   │   ├── DI/                    # AppContainer (@MainActor @Observable), OfflineActionQueue auto-flush, theme/lang/baseURL management
│   │   ├── Domain/                # KlTime (Asia/Kuala_Lumpur), Money, AreaMatch, Routes, NotifLinkRouter,
│   │   │                          # Readiness, RideStatus, QrParsing, SeasonalTheme, WidgetSummary,
│   │   │                          # LocationServicePolicy, GrokBotSpec/GrokBotGeometry/GrokBotMotion, AvatarStyleHelper
│   │   ├── Realtime/              # NetworkMonitor (NWPathMonitor) + RealtimeStreamClient (/api/stream SSE)
│   │   ├── Repositories/          # Auth, Rides, Events, Shares, Community & ParityRepositories (Visit, CarePass, Family, Finance, Help, Reports, Recovery)
│   │   ├── Session/               # KeychainSecureStore / InMemorySecureStore, PersistentCookieJar (RFC 6265),
│   │   │                          # OfflineCache (per-user SHA-256), OfflineSnapshotStore, OfflineActionQueue
│   │   └── ViewModels/            # @MainActor @Observable ViewModels for every screen + Public/Family/Finance/Help/Reports
│   └── Tests/GraceRideKitTests/   # 12 unit test suites (46 tests, incl. OfflineActionQueueTests, GrokBotMotionTests, ParityFeaturesTests)
├── GraceRide/                     # Native SwiftUI iOS App target (org.pjstatecm.graceride)
│   ├── GraceRideApp.swift         # App lifecycle, APNs registration, interactive notifications & read-path tray clearing, BGAppRefreshTask, Quick Actions
│   ├── GraceRideAppRoot.swift     # Auth state gate, adaptive TabView/NavigationSplitView, Universal Links & Public token overlays
│   ├── DesignSystem/              # Color tokens (Light/Dark parity + SeasonalTheme), Typography (14pt floor), L10n, Haptics, WebP loader
│   ├── Platform/                  # PasskeyAuthManager (AuthenticationServices + Turnstile), GoogleAuthManager (ASWebAuthenticationSession),
│   │                              # LiveTripLocationManager, QrCodeTools (CoreImage + AVFoundation), ImageUploadPrep, DeviceActions
│   ├── Components/                # GraceRideBrandMark, GrokBotCanvasView (with 8 complex moves gated by Reduce Motion / Low Power Mode),
│   │                              # MascotCanvasView, AvatarView, BadgeAndEventIcons, EventScheduleTimelineView, StateViews
│   ├── Screens/                   # Auth (Login + Google + 18-section PDPA & NIST v4 Terms/Unlock/Pending), Public (Visit, CarePass),
│   │                              # Home, Rides, RideNew, RideDetail + Offline Queue Banner + LiveTrackCard + TripChatSheet, DriveHub,
│   │                              # Events + EventDetail + Check-In, Costs, Notifications, Finance (Reimbursements, Settlements),
│   │                              # Help/Guides/Tickets/Report/PasskeyResets, Profile + PDPA JSON Export + Family + Studio + Settings
│   └── Resources/                 # Assets.xcassets (1024px AppIcon + AccentColor), 77 bundled WebP icons,
│                                  # Localizable.xcstrings (899 EN/zh-Hans strings), Info.plist, PrivacyInfo.xcprivacy, Entitlements
├── GraceRideUITests/              # UI launch & primary surface XCTest target
├── GraceRideWidget/               # WidgetKit + AppIntents extension (org.pjstatecm.graceride.widget)
│   ├── GraceRideWidgetBundle.swift
│   ├── GraceRideWidget.swift      # systemSmall / systemMedium Next Trip widget via App Group group.org.pjstatecm.graceride
│   ├── MarkRideReadyIntent.swift  # Interactive "I'm Ready" AppIntent
│   ├── Info.plist
│   └── GraceRideWidget.entitlements
└── fastlane/                      # TestFlight release automation (Appfile, Fastfile, README.md) + Gemfile (Ruby 3.3)
```

---

## Architecture & Feature Parity

1. **Session, Cookies & Security**:
   - Sessions use the backend's `HttpOnly` cookie (`gr_session` / `__Host-gr_session`) persisted in iOS Keychain (`kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly`, never backed up to iCloud) via `PersistentCookieJar` with RFC 6265 path matching.
   - Widget snapshots (`WidgetSummary`) are stored exclusively in Keychain (scrubbing any legacy plaintext `UserDefaults` snapshots), and deep-link / notification / web-handoff routes are sanitized in `NotifLinkRouter` to prevent path traversal or unauthorized web views.
   - HTTP requests set `Accept-Language` dynamically and intentionally omit any `Origin` header for native clients.
   - Offline cold-start restores cached `Me` only when valid session cookies remain and auto-lock has not expired (enforcing the NIST SP 800-63B-4 AAL2 ≤60-minute idle-lock ceiling on privileged staff accounts). All caches, Keychain entries, and widget snapshots are wiped immediately on sign-out, lock, or global `401` / `403`, while server `403 TERMS_REQUIRED` (`ApiClient.swift`, `AppContainer.swift`, `RealtimeStreamClient.swift`) routes the user to `TermsScreen` until v4 re-consent is completed.
   - `PrivacyInfo.xcprivacy` declares `NSPrivacyAccessedAPICategoryUserDefaults` (`CA92.1`, `1C8F.1`).

2. **Authentication, Associated Domains & Backend Support (NIST SP 800-63-4)**:
   - Passkey sign-in, step-up re-auth, and registration use `AuthenticationServices` (`ASAuthorizationPlatformPublicKeyCredentialProvider`) with WebAuthn Base64URL payloads and optional Cloudflare Turnstile `WKWebView` verification. Native Google Sign-In & account linking use `ASWebAuthenticationSession` (`GoogleAuthManager.swift`, `prefersEphemeralWebBrowserSession = false` with `graceride://auth/google` callback + single-use `/api/auth/google/native/exchange` challenge verification). Email + password sign-in remains accessible behind the subtle redirect line on `AuthScreens.swift` (`LoginViewModel.swift`) with an accessible show/hide toggle and Keychain autofill.
   - Self-service PDPA JSON export (`GET /api/me/export` -> `graceride-my-data.json`) is surfaced in `ProfileAndSubScreens.swift` via `ShareSheet`.
   - The Rust backend serves `GET /.well-known/apple-app-site-association` configured via `IOS_APP_IDS` (`TEAMID.org.pjstatecm.graceride` entries) so both Universal Links (`applinks:`) and Passkey Associated Domains (`webcredentials:`) work seamlessly when deployed. Opening a production `/invite/:token` URL in Safari also probes `graceride://open/invite/<token>` to hand off to the installed iOS app while keeping the web fallback open.
   - TOTP / backup code unlock (`UnlockScreen`), PDPA & NIST v4 18-section consent (`TermsScreen`), and pending-approval hold (`PendingScreen`) match web/Android behaviour.

3. **Real-Time Updates, Push & Offline Queue**:
   - Foreground updates stream over `/api/stream` (SSE) with exponential backoff and automatic watermark sync.
   - `GraceRideAppDelegate` supports direct APNs HTTP/2 device registration (`provider: "apns"`, schema consolidated in `0001_init.sql`, backend `mobile_push.rs`), `BGAppRefreshTask` (`org.pjstatecm.graceride.sync`), lock-screen privacy (`hideLockDetails`), inline trip chat reply (`UNTextInputNotificationAction`), one-tap readiness notification actions, and cross-client tray synchronization (`POST /api/notifications/read-path` + `UNUserNotificationCenter` notification removal when opening a destination or receiving unread count `0`).
   - `OfflineActionQueue` buffers offline trip status transitions (`readiness`, `start`, `arrived_gate`, `pickup`, `complete`, `delay`) in Keychain per signed-in session generation, surfaces pending banners in `RideDetailAndChatScreens.swift`, and flushes automatically on reconnect.

4. **Strict Journey-Only Location Privacy**:
   - `LiveTripLocationManager` enforces `LocationServicePolicy`: background driver GPS updates (`allowsBackgroundLocationUpdates`, `showsBackgroundLocationIndicator = true`, ~10s / ≥25m throttle, 60s watchdog) run **strictly** during an active `live == true` route and stop immediately when the trip completes, cancels, locks, or signs out.

5. **Bilingual EN / 简体中文, Swift 6 Concurrency, iOS 26 Liquid Glass & Accessibility**:
   - All 899 UI strings live in `Localizable.xcstrings` (`en` and `zh-Hans`), resolved dynamically via `L10n` when toggling language without restarting the app, alongside Light/Dark/System `ThemeMode`, organization-wide **Seasonal Themes** (`SeasonalTheme.swift`, `Theme.swift`, `Colors.swift` — `normal`, `christmas`, `hari_raya`, `chinese_new_year`, `deepavali`, synced via `GET /api/theme` & SSE across Auth/Home/Events/Rides/Profile with a per-user `seasonalEffectsEnabled` opt-out toggle in Profile), `#available(iOS 26.0, *)` Liquid Glass helpers (`grGlassCard`, `grGlassCapsule`, `grTabBarMinimizeOnScroll`, gated behind `accessibilityReduceTransparency` with frosted fallback on iOS 17–18), 1024×1024 `AppIcon` Light/Dark/Tinted variants in `Assets.xcassets`, strict Swift 6 concurrency (`ManagedTask`, `LockedBox`, actor/MainActor isolation), `GrokBotMotion.swift` 8 complex moves gated by `accessibilityReduceMotion` and Low Power Mode, ≥44pt touch targets, and 14pt readable body/label hierarchy.
