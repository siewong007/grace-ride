# Grace Ride — Thin Native Android Shell

Kotlin · Hardened WebView Shell (`GraceRideWebShell`) over the React PWA + lean Jetpack Compose auth/biometric/passkey gates + 100% native OS background services.

- **Package:** `com.graceride` (Play `applicationId`; Kotlin source namespace `org.pjstatecm.graceride`; release `v0.1.8` / `versionCode 9`)
- **SDK:** `minSdk 28` · `targetSdk 36` · `compileSdk 37` (`release(37) { minorApiLevel = 1 }`) · Java `17`
- **Toolchain & Core Libraries:** AGP `9.5.3` · Gradle `9.9.3` · Kotlin `2.5.0` · Coroutines `1.11.0` · Compose BOM `2026.11.01` · Retrofit `3.0.0` · OkHttp `5.5.1` (`okhttp-sse`) · `kotlinx.serialization` `1.13.0` · AndroidX Biometric `1.1.0` · Credential Manager `1.5.0` · WorkManager `2.12.0` · Glance AppWidget `1.1.1` (`glance-material3`) · Play Services Code Scanner `16.1.0` · Firebase Messaging `26.0.2` · Core Splashscreen `1.2.0` · AndroidX Browser Custom Tabs `1.10.0`

---

## 1. Architecture (Tier 2-Full Thin Native Shell)

Wave 6 collapsed the duplicated ~87k LOC Android Compose re-implementation of all 40+ PWA screens into a single security-hardened authenticated WebView shell (`GraceRideWebShell`) paired with lean native OS entry gates and background services:

- **Native Auth & Security Gates (`ui/screens/login/` + `ui/GraceRideAppRoot.kt`):**
  - `LoginScreen` + `LoginViewModel`: cold-start sign-in renders immediately without a blocking fake splash delay (`"Sign in with passkey"` / `"使用通行密钥登录"`), supporting hardware-backed `BIOMETRIC_STRONG` AndroidKeyStore EC `secp256r1` 1-tap login, Credential Manager WebAuthn passkeys, Native Google OAuth PKCE via Custom Tabs (`graceride://auth/google`), password + TOTP fallback, Cloudflare Turnstile (`TurnstileDialog`), account recovery requests, and debug-only dev accounts / LAN server override.
  - `UnlockScreen` (`423 SESSION_LOCKED`), `BiometricGateScreen` (>= 2 min background idle / cold start gate), `PendingScreen` (`403 ACCOUNT_PENDING`), and 18-section PDPA `TermsScreen` (`403 TERMS_REQUIRED`).
- **Hardened Authenticated WebView Shell (`ui/shell/`):**
  - `GraceRideWebShell`: `allowFileAccess = false`, `allowContentAccess = false`, `javaScriptCanOpenWindowsAutomatically = false`, `safeBrowsingEnabled = true`, release `MIXED_CONTENT_NEVER_ALLOW`, strict same-origin navigation enforcement in `shouldOverrideUrlLoading`, bidirectional encrypted `PersistentCookieJar` ↔ `CookieManager` sync (`WebSessionCookieBridge`), hardware `BackHandler`, multipart file chooser (`onShowFileChooser`), authenticated same-origin downloads via OkHttp + `FileProvider` (`ExportShare`), verified HTTPS App Links (`https://graceride.saliminn.my/...`) and notification deep-link routing (`NotifLinkRouter`), and an offline retry card.
  - `GraceRideNativeBridge` (`window.GraceRideNative`, guarded on every call by `isAllowedShellOrigin` and optional on the web via `frontend/src/androidBridge.ts`): exposes background GPS start/stop, session/cookie sync, logout/lock state propagation, per-app language/theme sync, external Maps/Waze/Custom Tab handoff (`openInWebApp`), OS share sheet, Play Services QR scanning (`scanQrCode`), widget refresh, and dynamic `FLAG_SECURE` window protection.
- **Preserved 100% Native OS Services:**
  - `LiveTripLocationService`: `FOREGROUND_SERVICE_LOCATION` background driver GPS streaming (`POST /api/driver/location`), watchdog re-verification, and 80m auto-arrive-at-gate detection.
  - `GraceRideMessagingService` + `RealtimeStreamClient` (`/api/stream` SSE) + `BackgroundNotificationWorker` (15-min WorkManager fallback) + `NotificationHelper` (4 localized channels, lock-screen `hideLockDetails` redaction, `ChatReplyReceiver` inline Direct Reply, `ReadinessActionReceiver` notification & widget quick actions).
  - `GraceRideWidget` + `WidgetSnapshotStore` (Glance M3 home-screen widget; skips redundant background ride/event polls when no widgets are pinned).
  - `SecureStore` (`EncryptedPrefsStore` hardware `AndroidKeyStore` AES-256-GCM + AAD binding) + `BiometricAuthManager` + `PersistentCookieJar` (`__Host-`/`__Secure-` validation) + `NetworkMonitor` + `Domain` (`Format`, `AreaMatch`, `Readiness`, `RideStatus`).

---

## 2. Build, Verification & Signing

```bash
cd android
./gradlew :app:testDebugUnitTest
./gradlew -Pandroid.onlyEnableUnitTestForTheTestedBuildType=false :app:testReleaseUnitTest
./gradlew :app:lintDebug :app:assembleDebug :app:assembleRelease
./gradlew :app:compileDebugAndroidTestKotlin
```

- Verify cold-start sign-in and App Link routing on a connected device/emulator with signed release APK via `bash ../scripts/test_android_release.sh`.
- **Dev vs. Release API Target:** Debug builds point at `http://10.0.2.2:8080/` and enable `DEV_LOGIN_AVAILABLE`; release builds enforce `https://graceride.saliminn.my/` (override via `-Pgraceride.apiBaseUrl=…`) with R8 minification, resource shrinking, and `@JavascriptInterface` keep rules in `android/app/proguard-rules.pro`.
- **Signing:** Configured outside git via `android/keystore.properties` or `GR_STORE_*` environment variables.
