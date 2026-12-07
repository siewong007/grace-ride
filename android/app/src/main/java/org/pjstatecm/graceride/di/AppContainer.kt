package org.pjstatecm.graceride.di

import android.content.Context
import android.content.SharedPreferences
import androidx.core.content.edit
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import okhttp3.Cache
import okhttp3.HttpUrl.Companion.toHttpUrlOrNull
import okhttp3.Interceptor
import okhttp3.MediaType.Companion.toMediaType
import okhttp3.OkHttpClient
import org.pjstatecm.graceride.BuildConfig
import org.pjstatecm.graceride.data.api.ApiProvider
import org.pjstatecm.graceride.data.api.ApiService
import org.pjstatecm.graceride.data.api.AuthEvent
import org.pjstatecm.graceride.data.api.AuthEventBus
import org.pjstatecm.graceride.data.api.apiJson
import org.pjstatecm.graceride.data.repo.AuthRepository
import org.pjstatecm.graceride.data.repo.AuthState
import org.pjstatecm.graceride.data.repo.CommunityRepository
import org.pjstatecm.graceride.data.repo.EventsRepository
import org.pjstatecm.graceride.data.repo.RidesRepository
import org.pjstatecm.graceride.data.session.EncryptedPrefsStore
import org.pjstatecm.graceride.data.session.PersistentCookieJar
import org.pjstatecm.graceride.data.session.SecureStore
import org.pjstatecm.graceride.notifications.RealtimeStreamClient
import org.pjstatecm.graceride.platform.AndroidBiometricCryptoDriver
import org.pjstatecm.graceride.platform.BiometricAuthManager
import org.pjstatecm.graceride.platform.BiometricCryptoDriver
import org.pjstatecm.graceride.platform.NetworkMonitor
import retrofit2.Retrofit
import retrofit2.converter.kotlinx.serialization.asConverterFactory
import kotlinx.coroutines.launch
import java.io.File
import java.util.Locale
import java.util.concurrent.TimeUnit

/**
 * Manual dependency container for the thin native shell and OS background services.
 */
class AppContainer internal constructor(
    context: Context?,
    private val storeOverride: SecureStore? = null,
    biometricDriverOverride: BiometricCryptoDriver? = null,
    defaultBaseUrl: String = BuildConfig.API_BASE_URL,
) {

    internal val appContext: Context? = context?.applicationContext
    private val uiPrefs: SharedPreferences? =
        appContext?.getSharedPreferences("gr_ui_prefs", Context.MODE_PRIVATE)
    val appScope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    val secureStore: SecureStore = storeOverride ?: EncryptedPrefsStore(context!!.applicationContext)
    val biometric: BiometricAuthManager = BiometricAuthManager(
        store = secureStore,
        driver = biometricDriverOverride ?: AndroidBiometricCryptoDriver(),
    )
    val cookieJar = PersistentCookieJar(secureStore)
    val authEvents = AuthEventBus()

    @Volatile
    private var cachedLang: String =
        uiPrefs?.getString("lang", null)
            ?: storeOverride?.getString("lang")
            ?: if (Locale.getDefault().language == "zh") "zh" else "en"

    private val _langFlow = MutableStateFlow(cachedLang)
    val langFlow: StateFlow<String> = _langFlow.asStateFlow()

    /** UI + Accept-Language language: "zh" or "en". Defaults to the device locale. */
    var lang: String
        get() = cachedLang
        set(value) {
            cachedLang = value
            _langFlow.value = value
            if (uiPrefs != null) {
                uiPrefs.edit { putString("lang", value) }
            } else {
                secureStore.putString("lang", value)
            }
        }

    fun isLangPendingSync(): Boolean =
        uiPrefs?.getBoolean(KEY_LANG_PENDING_SYNC, false)
            ?: (secureStore.getString(KEY_LANG_PENDING_SYNC) == "1")

    fun markLangPendingSync(pending: Boolean) {
        if (uiPrefs != null) {
            uiPrefs.edit { putBoolean(KEY_LANG_PENDING_SYNC, pending) }
        } else {
            if (pending) secureStore.putString(KEY_LANG_PENDING_SYNC, "1")
            else secureStore.remove(KEY_LANG_PENDING_SYNC)
        }
    }

    private val _themeMode = MutableStateFlow(
        (uiPrefs?.getString("theme_mode", null) ?: storeOverride?.getString("theme_mode"))
            ?.takeIf { it in THEME_MODES }
            ?: "system",
    )
    val themeMode: StateFlow<String> = _themeMode.asStateFlow()

    fun setThemeMode(mode: String) {
        val normalized = mode.takeIf { it in THEME_MODES } ?: "system"
        if (uiPrefs != null) {
            uiPrefs.edit { putString("theme_mode", normalized) }
        } else {
            secureStore.putString("theme_mode", normalized)
        }
        _themeMode.value = normalized
    }

    private val _textScale = MutableStateFlow(
        (uiPrefs?.getString("text_scale", null) ?: storeOverride?.getString("text_scale"))
            ?.takeIf { it in TEXT_SCALE_MODES }
            ?: "normal",
    )
    val textScale: StateFlow<String> = _textScale.asStateFlow()

    fun setTextScale(mode: String) {
        val normalized = mode.takeIf { it in TEXT_SCALE_MODES } ?: "normal"
        if (uiPrefs != null) {
            uiPrefs.edit { putString("text_scale", normalized) }
        } else {
            secureStore.putString("text_scale", normalized)
        }
        _textScale.value = normalized
    }

    private val _autoArriveGate = MutableStateFlow(
        uiPrefs?.let { prefs ->
            if (prefs.contains("auto_arrive_gate")) prefs.getBoolean("auto_arrive_gate", true) else true
        } ?: (storeOverride?.getString("auto_arrive_gate") != "0"),
    )
    val autoArriveGate: StateFlow<Boolean> = _autoArriveGate.asStateFlow()

    fun setAutoArriveGate(enabled: Boolean) {
        if (uiPrefs != null) {
            uiPrefs.edit { putBoolean("auto_arrive_gate", enabled) }
        } else {
            secureStore.putString("auto_arrive_gate", if (enabled) "1" else "0")
        }
        _autoArriveGate.value = enabled
    }

    data class GoogleNativeCallback(
        val exchange: String?,
        val error: String?,
    )

    private val _pendingGoogleCallback = MutableStateFlow<GoogleNativeCallback?>(null)
    val pendingGoogleCallback: StateFlow<GoogleNativeCallback?> = _pendingGoogleCallback.asStateFlow()

    fun onGoogleCallback(exchange: String?, error: String?) {
        _pendingGoogleCallback.value = GoogleNativeCallback(
            exchange = exchange?.trim()?.takeIf { it.isNotEmpty() },
            error = error?.trim()?.takeIf { it.isNotEmpty() },
        )
    }

    fun consumeGoogleCallback(): GoogleNativeCallback? {
        val current = _pendingGoogleCallback.value
        _pendingGoogleCallback.value = null
        return current
    }

    /** Debug builds may point at a LAN dev server; release is fixed to HTTPS production. */
    @Volatile
    var baseUrl: String = (uiPrefs?.getString("base_url_override", null) ?: storeOverride?.getString("base_url_override"))
        ?.takeIf { BuildConfig.DEBUG }
        ?: defaultBaseUrl
        private set

    fun setBaseUrl(url: String, clearSessionIfChanged: Boolean = false) {
        require(BuildConfig.DEBUG) { "Server URL override is only available in debug builds" }
        val trimmed = url.trim()
        val parsed = trimmed.toHttpUrlOrNull()
        require(parsed != null && parsed.scheme in setOf("http", "https") && parsed.host.isNotBlank()) {
            "Invalid server URL"
        }
        val normalized = if (trimmed.endsWith("/")) trimmed else "$trimmed/"
        val changed = normalized != baseUrl
        baseUrl = normalized
        if (uiPrefs != null) {
            uiPrefs.edit { putString("base_url_override", normalized) }
        } else {
            secureStore.putString("base_url_override", normalized)
        }
        if (clearSessionIfChanged && changed) {
            val hasSession = auth.me != null ||
                cookieJar.hasCookies() ||
                secureStore.getString("cached_me_v1") != null
            if (hasSession) {
                auth.onUnauthorized()
                runCatching { okHttp.cache?.evictAll() }
            }
        }
        rebuildApi()
    }

    fun clearTransientMediaAndExports(minAgeMs: Long = 0L) {
        val cacheRoot = appContext?.cacheDir ?: return
        val cutoff = System.currentTimeMillis() - minAgeMs
        for (dirName in TRANSIENT_MEDIA_DIRS) {
            val dir = File(cacheRoot, dirName)
            if (!dir.exists()) continue
            if (minAgeMs <= 0L) {
                runCatching { dir.deleteRecursively() }
            } else {
                dir.listFiles()?.forEach { child ->
                    if (child.lastModified() <= cutoff) {
                        runCatching { child.deleteRecursively() }
                    }
                }
            }
        }
    }

    /** Warms up Keystore-backed storage and migrates legacy non-secret UI prefs off the main thread. */
    fun warmUpStorage() {
        (secureStore as? EncryptedPrefsStore)?.warmUp()
        biometric.ensureLoaded()
        clearTransientMediaAndExports(minAgeMs = 5L * 60L * 1000L)
        cookieJar.hasCookies()
        uiPrefs?.let { prefs ->
            if (!prefs.contains("lang")) {
                secureStore.getString("lang")?.let { saved ->
                    prefs.edit { putString("lang", saved) }
                    cachedLang = saved
                    _langFlow.value = saved
                    appContext?.let { ctx ->
                        org.pjstatecm.graceride.notifications.NotificationHelper.ensureChannels(ctx, saved)
                    }
                }
            }
            if (!prefs.contains("theme_mode")) {
                secureStore.getString("theme_mode")?.takeIf { it in THEME_MODES }?.let { saved ->
                    prefs.edit { putString("theme_mode", saved) }
                    _themeMode.value = saved
                }
            }
            if (BuildConfig.DEBUG && !prefs.contains("base_url_override")) {
                secureStore.getString("base_url_override")?.let { saved ->
                    val parsed = saved.trim().toHttpUrlOrNull()
                    if (parsed != null && parsed.scheme in setOf("http", "https") && parsed.host.isNotBlank()) {
                        val normalized = if (saved.trim().endsWith("/")) saved.trim() else "${saved.trim()}/"
                        prefs.edit { putString("base_url_override", normalized) }
                        if (normalized != baseUrl) {
                            baseUrl = normalized
                            rebuildApi()
                        }
                    }
                }
            }
        }
    }

    val okHttp: OkHttpClient = OkHttpClient.Builder()
        .cookieJar(cookieJar)
        .apply {
            appContext?.let { cache(Cache(File(it.cacheDir, "http_cache"), HTTP_CACHE_BYTES)) }
        }
        // No Origin header: the backend's origin guard admits non-browser clients.
        .addInterceptor(Interceptor { chain ->
            chain.proceed(
                chain.request().newBuilder()
                    .header("Accept-Language", cachedLang)
                    .build()
            )
        })
        .connectTimeout(20, TimeUnit.SECONDS)
        .readTimeout(40, TimeUnit.SECONDS)
        .writeTimeout(60, TimeUnit.SECONDS)
        .retryOnConnectionFailure(true)
        .build()

    val apiProvider: ApiProvider = ApiProvider(buildApi())

    val api: ApiService
        get() = apiProvider.get()

    val networkMonitor: NetworkMonitor = NetworkMonitor(appContext)
    private val sharedAuthState = MutableStateFlow<AuthState>(AuthState.Loading)

    private fun buildApi(): ApiService =
        Retrofit.Builder()
            .baseUrl(baseUrl)
            .client(okHttp)
            .addConverterFactory(apiJson.asConverterFactory("application/json".toMediaType()))
            .build()
            .create(ApiService::class.java)

    @Volatile
    var onSessionCleared: (() -> Unit)? = null
    @Volatile
    var onSessionLocked: (() -> Unit)? = null

    val rides: RidesRepository = RidesRepository(apiProvider, authEvents)
    val events: EventsRepository = EventsRepository(apiProvider, authEvents)
    val community: CommunityRepository = CommunityRepository(apiProvider, authEvents)
    val auth: AuthRepository = AuthRepository(
        apiProvider,
        authEvents,
        cookieJar,
        sharedAuthState,
        store = secureStore,
        onCleared = {
            clearSessionSideEffects(clearWidget = true)
            onSessionCleared?.invoke()
        },
        biometric = biometric,
        onLockedCallback = {
            clearSessionSideEffects(clearWidget = true)
            onSessionLocked?.invoke()
        },
        onUserSwitched = {
            clearSessionSideEffects(clearWidget = true)
            onSessionCleared?.invoke()
        },
    )

    private fun clearSessionSideEffects(clearWidget: Boolean) {
        appScope.launch {
            clearTransientMediaAndExports()
            appContext?.let { ctx ->
                runCatching { androidx.core.app.NotificationManagerCompat.from(ctx).cancelAll() }
                runCatching {
                    org.pjstatecm.graceride.service.LiveTripLocationService.stop(ctx, notifyServer = false)
                }
                runCatching {
                    androidx.core.content.pm.ShortcutManagerCompat.removeDynamicShortcuts(ctx, listOf("drive_hub"))
                }
                if (clearWidget) {
                    org.pjstatecm.graceride.widget.WidgetSnapshotStore.clear(ctx)
                    org.pjstatecm.graceride.widget.refreshGraceRideWidget(ctx)
                }
            }
        }
    }

    init {
        biometric.onRelocked = {
            clearSessionSideEffects(clearWidget = true)
            onSessionLocked?.invoke()
        }
        appScope.launch {
            authEvents.events.collect { event ->
                when (event) {
                    AuthEvent.Unauthorized -> {
                        val syncedNewCookies = org.pjstatecm.graceride.ui.shell.WebSessionCookieBridge
                            .syncWebViewToJar(baseUrl, cookieJar)
                        if (syncedNewCookies) {
                            runCatching { auth.refresh(throwOnError = false) }
                        } else {
                            appContext?.let {
                                runCatching {
                                    org.pjstatecm.graceride.service.LiveTripLocationService.stop(it, notifyServer = false)
                                }
                            }
                            auth.onUnauthorized()
                        }
                    }
                    AuthEvent.Locked -> {
                        appContext?.let {
                            runCatching {
                                org.pjstatecm.graceride.service.LiveTripLocationService.stop(it, notifyServer = false)
                            }
                        }
                        auth.onLocked()
                    }
                    AuthEvent.Pending -> auth.onPending()
                    AuthEvent.TermsRequired -> auth.onTermsRequired()
                }
            }
        }
    }

    val realtimeStream: RealtimeStreamClient = RealtimeStreamClient(
        okHttp = okHttp,
        baseUrlProvider = { baseUrl },
        auth = auth,
        community = community,
        appContext = appContext,
        authEvents = authEvents,
        langProvider = { cachedLang },
        hideLockDetailsProvider = { secureStore.getString("notif_hide_lock_details") == "1" },
        store = secureStore,
        biometric = biometric,
        networkMonitor = networkMonitor,
    )

    private fun rebuildApi() {
        realtimeStream.stop()
        apiProvider.swap(buildApi())
        if (appContext != null) {
            realtimeStream.start()
        }
    }

    fun webUrl(path: String): String = baseUrl.trimEnd('/') + "/" + path.trimStart('/')

    companion object {
        private val THEME_MODES = setOf("system", "light", "dark")
        private val TEXT_SCALE_MODES = setOf("normal", "large", "xl")
        private val TRANSIENT_MEDIA_DIRS = listOf("image_cache", "shared_exports", "shared_plans", "shared_avatars")
        private const val HTTP_CACHE_BYTES = 10L * 1024L * 1024L
        private const val KEY_LANG_PENDING_SYNC = "lang_pending_sync"
    }
}
