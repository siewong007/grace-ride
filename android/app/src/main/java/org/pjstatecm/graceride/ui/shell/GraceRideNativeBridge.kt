package org.pjstatecm.graceride.ui.shell

import android.app.Activity
import android.content.ActivityNotFoundException
import android.content.Context
import android.content.Intent
import android.os.Handler
import android.os.Looper
import android.webkit.JavascriptInterface
import androidx.core.net.toUri
import kotlinx.coroutines.launch
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import org.pjstatecm.graceride.BuildConfig
import org.pjstatecm.graceride.applyAppLocale
import org.pjstatecm.graceride.data.repo.AuthState
import org.pjstatecm.graceride.di.AppContainer
import org.pjstatecm.graceride.notifications.BackgroundNotificationWorker
import org.pjstatecm.graceride.notifications.PushTokenRegistrar
import org.pjstatecm.graceride.platform.BiometricAvailability
import org.pjstatecm.graceride.service.LiveTripLocationService
import org.pjstatecm.graceride.ui.isSafeExternalWebUrl
import org.pjstatecm.graceride.ui.openInWebApp
import org.pjstatecm.graceride.ui.shareTextIntent

/**
 * Origin-checked JS bridge exposed as `window.GraceRideNative` inside [GraceRideWebShell].
 * Every method verifies [WebSessionCookieBridge.isAllowedShellOrigin] on the current page URL
 * before delegating to native OS services so untrusted third-party frames or links cannot
 * invoke location, session, or intent APIs.
 */
class GraceRideNativeBridge(
    private val context: Context,
    private val container: AppContainer,
    private val currentUrlProvider: () -> String?,
    private val onRequestLocationPermission: ((Boolean) -> Unit) -> Unit = {},
    private val onOpenQrScanner: (String) -> Unit = {},
    private val onSetFlagSecure: (Boolean) -> Unit = {},
) {
    private val mainHandler: Handler? by lazy {
        runCatching { Handler(Looper.getMainLooper()) }.getOrNull()
    }

    internal fun isTrustedCaller(): Boolean =
        WebSessionCookieBridge.isAllowedShellOrigin(
            targetUrl = currentUrlProvider(),
            baseUrl = container.baseUrl,
            allowDebugHttp = BuildConfig.DEBUG,
        )

    private inline fun runOnMain(crossinline block: () -> Unit) {
        val handler = mainHandler
        if (handler == null || Looper.myLooper() == handler.looper) {
            block()
        } else {
            handler.post { block() }
        }
    }

    @JavascriptInterface
    fun getNativeInfo(): String {
        if (!isTrustedCaller()) return "{}"
        val biometricAvailable = container.biometric.availability(context) == BiometricAvailability.AVAILABLE
        val obj = buildJsonObject {
            put("platform", "android")
            put("versionName", BuildConfig.VERSION_NAME)
            put("versionCode", BuildConfig.VERSION_CODE)
            put("biometricAvailable", biometricAvailable)
            put("liveLocationActive", LiveTripLocationService.isSharing.value)
        }
        return obj.toString()
    }

    @JavascriptInterface
    fun startLiveLocation(rideId: Long, tripId: Long): Boolean {
        if (!isTrustedCaller()) return false
        if (container.auth.state.value !is AuthState.SignedIn) return false
        if (rideId <= 0L && tripId <= 0L) return false
        if (LiveTripLocationService.hasLocationPermission(context)) {
            runOnMain { LiveTripLocationService.start(context, rideId, tripId) }
            return true
        }
        runOnMain {
            onRequestLocationPermission { granted ->
                if (granted) {
                    LiveTripLocationService.start(context, rideId, tripId)
                }
            }
        }
        return false
    }

    @JavascriptInterface
    fun stopLiveLocation(notifyServer: Boolean): Boolean {
        if (!isTrustedCaller()) return false
        runOnMain { LiveTripLocationService.stop(context, notifyServer = notifyServer) }
        return true
    }

    @JavascriptInterface
    fun isLiveLocationSharing(): Boolean {
        if (!isTrustedCaller()) return false
        return LiveTripLocationService.isSharing.value
    }

    @JavascriptInterface
    fun syncSession(): Boolean {
        if (!isTrustedCaller()) return false
        container.appScope.launch {
            WebSessionCookieBridge.syncWebViewToJar(container.baseUrl, container.cookieJar)
            runCatching { container.auth.refresh(throwOnError = false) }
            runCatching {
                PushTokenRegistrar.syncIfAuthenticated(
                    context = context,
                    community = container.community,
                    store = container.secureStore,
                    authState = container.auth.state.value,
                )
            }
        }
        return true
    }

    @JavascriptInterface
    fun notifyLoggedOut(): Boolean {
        if (!isTrustedCaller()) return false
        runOnMain { WebSessionCookieBridge.clearWebViewSession() }
        container.appScope.launch {
            runCatching { container.auth.onUnauthorized() }
        }
        return true
    }

    @JavascriptInterface
    fun notifySessionLocked(): Boolean {
        if (!isTrustedCaller()) return false
        container.appScope.launch {
            runCatching { container.auth.onLocked() }
        }
        return true
    }

    @JavascriptInterface
    fun setLanguage(lang: String): Boolean {
        if (!isTrustedCaller()) return false
        val normalized = lang.trim().lowercase()
        if (normalized != "en" && normalized != "zh") return false
        container.lang = normalized
        runOnMain { applyAppLocale(context, normalized) }
        return true
    }

    @JavascriptInterface
    fun setThemeMode(mode: String): Boolean {
        if (!isTrustedCaller()) return false
        container.setThemeMode(mode.trim().lowercase())
        return true
    }

    @JavascriptInterface
    fun openExternalUrl(url: String): Boolean {
        if (!isTrustedCaller()) return false
        return openExternalUri(url)
    }

    internal fun openExternalUri(url: String): Boolean {
        val clean = url.trim()
        if (clean.isEmpty() || clean.any { it.isISOControl() || it.isWhitespace() }) return false
        val scheme = runCatching { clean.toUri().scheme?.lowercase() }.getOrNull() ?: return false
        if (scheme == "https" || scheme == "http" || scheme == "tg") {
            if (!isSafeExternalWebUrl(clean, BuildConfig.DEBUG)) return false
            runOnMain { openInWebApp(context, clean) }
            return true
        }
        if (scheme !in ALLOWED_EXTERNAL_APP_SCHEMES) return false
        runOnMain {
            val intent = Intent(Intent.ACTION_VIEW, clean.toUri()).apply {
                if (context !is Activity) addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            }
            try {
                context.startActivity(intent)
            } catch (_: ActivityNotFoundException) {
            } catch (_: SecurityException) {
            }
        }
        return true
    }

    @JavascriptInterface
    fun shareText(title: String, text: String): Boolean {
        if (!isTrustedCaller()) return false
        val cleanText = text.take(4000).trim()
        if (cleanText.isEmpty()) return false
        val cleanTitle = title.take(120).trim().ifEmpty { null }
        runOnMain { shareTextIntent(context, cleanText, cleanTitle, cleanTitle) }
        return true
    }

    @JavascriptInterface
    fun openQrScanner(callbackId: String): Boolean {
        if (!isTrustedCaller()) return false
        val cleanId = callbackId.trim()
        if (!CALLBACK_ID_RE.matches(cleanId)) return false
        runOnMain { onOpenQrScanner(cleanId) }
        return true
    }

    @JavascriptInterface
    fun refreshWidget(): Boolean {
        if (!isTrustedCaller()) return false
        if (container.auth.state.value !is AuthState.SignedIn) return false
        container.appScope.launch {
            runCatching { BackgroundNotificationWorker.refreshWidgetNow(context, container) }
        }
        return true
    }

    @JavascriptInterface
    fun setFlagSecure(enabled: Boolean): Boolean {
        if (!isTrustedCaller()) return false
        runOnMain { onSetFlagSecure(enabled) }
        return true
    }

    companion object {
        const val BRIDGE_NAME = "GraceRideNative"
        private val CALLBACK_ID_RE = Regex("^[A-Za-z0-9_-]{1,64}$")
        private val ALLOWED_EXTERNAL_APP_SCHEMES = setOf(
            "waze",
            "google.navigation",
            "geo",
            "mailto",
            "tel",
        )
    }
}
