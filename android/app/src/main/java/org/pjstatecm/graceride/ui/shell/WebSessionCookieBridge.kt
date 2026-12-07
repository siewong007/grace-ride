package org.pjstatecm.graceride.ui.shell

import android.os.Handler
import android.os.Looper
import android.webkit.CookieManager
import android.webkit.WebStorage
import kotlinx.coroutines.suspendCancellableCoroutine
import kotlinx.coroutines.withTimeoutOrNull
import okhttp3.Cookie
import okhttp3.HttpUrl.Companion.toHttpUrlOrNull
import org.pjstatecm.graceride.BuildConfig
import org.pjstatecm.graceride.data.session.PersistentCookieJar
import java.net.URI
import kotlin.coroutines.resume

/**
 * Origin verification and bidirectional cookie synchronization between OkHttp's encrypted
 * [PersistentCookieJar] and Android's [CookieManager] for the hardened WebView shell.
 */
object WebSessionCookieBridge {

    private fun effectivePort(uri: URI): Int {
        if (uri.port > 0) return uri.port
        return when (uri.scheme?.lowercase()) {
            "https" -> 443
            "http" -> 80
            else -> -1
        }
    }

    /**
     * Strict same-origin guard for WebView navigation and `@JavascriptInterface` invocations:
     * rejects non-HTTPS schemes in release, control/whitespace characters, embedded credentials
     * (`userInfo`), relative URLs, and mismatched scheme/host/port.
     */
    fun isAllowedShellOrigin(
        targetUrl: String?,
        baseUrl: String,
        allowDebugHttp: Boolean = BuildConfig.DEBUG,
    ): Boolean {
        val rawTarget = targetUrl?.trim()?.takeIf { it.isNotEmpty() } ?: return false
        if (rawTarget.any { it.isISOControl() || it.isWhitespace() }) return false
        val rawBase = baseUrl.trim().takeIf { it.isNotEmpty() } ?: return false
        val targetUri = runCatching { URI(rawTarget) }.getOrNull() ?: return false
        val baseUri = runCatching { URI(rawBase) }.getOrNull() ?: return false

        if (!targetUri.rawUserInfo.isNullOrEmpty() || !baseUri.rawUserInfo.isNullOrEmpty()) return false
        val targetScheme = targetUri.scheme?.lowercase() ?: return false
        val baseScheme = baseUri.scheme?.lowercase() ?: return false
        val targetHost = targetUri.host?.trim()?.lowercase()?.takeIf { it.isNotEmpty() } ?: return false
        val baseHost = baseUri.host?.trim()?.lowercase()?.takeIf { it.isNotEmpty() } ?: return false

        val schemeAllowed = if (allowDebugHttp) {
            baseScheme == "https" || baseScheme == "http"
        } else {
            baseScheme == "https"
        }
        if (!schemeAllowed) return false
        if (targetScheme != baseScheme || targetHost != baseHost) return false
        val targetPort = effectivePort(targetUri)
        val basePort = effectivePort(baseUri)
        return targetPort > 0 && targetPort == basePort
    }

    fun originUrl(baseUrl: String): String? {
        val uri = runCatching { URI(baseUrl.trim()) }.getOrNull() ?: return null
        val scheme = uri.scheme?.lowercase() ?: return null
        val host = uri.host?.trim()?.lowercase()?.takeIf { it.isNotEmpty() } ?: return null
        val port = uri.port
        return if (port > 0 && !((scheme == "https" && port == 443) || (scheme == "http" && port == 80))) {
            "$scheme://$host:$port"
        } else {
            "$scheme://$host"
        }
    }

    private fun sanitizeToken(raw: String): String =
        raw.filter { ch -> ch != '\r' && ch != '\n' && ch != ';' && !ch.isISOControl() }

    /** Builds a sanitized `Set-Cookie` header string for `CookieManager.setCookie`. */
    fun buildSetCookieHeader(cookie: Cookie, nowMs: Long = System.currentTimeMillis()): String {
        val name = sanitizeToken(cookie.name)
        val value = sanitizeToken(cookie.value)
        val path = sanitizeToken(cookie.path).ifBlank { "/" }
        val maxAgeSec = ((cookie.expiresAt - nowMs) / 1000L).coerceAtLeast(1L)
        return buildString {
            append(name).append('=').append(value)
            append("; Path=").append(path)
            if (!cookie.hostOnly) {
                append("; Domain=").append(sanitizeToken(cookie.domain))
            }
            if (cookie.secure) append("; Secure")
            if (cookie.httpOnly) append("; HttpOnly")
            append("; SameSite=Lax")
            append("; Max-Age=").append(maxAgeSec)
        }
    }

    /**
     * Parses `CookieManager.getCookie(url)` (`k1=v1; k2=v2`) into OkHttp [Cookie] instances
     * scoped to [baseUrl] so native OkHttp services (push/GPS/widget/SSE) stay authenticated.
     */
    fun parseWebViewCookies(
        rawCookieHeader: String?,
        baseUrl: String,
        ttlMs: Long = DEFAULT_WEBVIEW_COOKIE_TTL_MS,
        nowMs: Long = System.currentTimeMillis(),
    ): List<Cookie> {
        val raw = rawCookieHeader?.trim()?.takeIf { it.isNotEmpty() } ?: return emptyList()
        val httpUrl = baseUrl.toHttpUrlOrNull() ?: return emptyList()
        val host = httpUrl.host
        val isHttps = httpUrl.isHttps
        val expiresAt = nowMs + ttlMs.coerceAtLeast(60_000L)
        val out = ArrayList<Cookie>()
        for (pair in raw.split(';')) {
            val eq = pair.indexOf('=')
            if (eq <= 0) continue
            val name = pair.substring(0, eq).trim()
            if (name !in ALLOWED_MEMBER_COOKIE_NAMES) continue
            val value = pair.substring(eq + 1).trim()
            if (name.isEmpty() || name.any { it.isISOControl() || it.isWhitespace() }) continue
            if (value.any { it.isISOControl() || it == ';' }) continue
            val builder = Cookie.Builder()
                .name(name)
                .value(value)
                .path("/")
                .expiresAt(expiresAt)
                .hostOnlyDomain(host)
            if (isHttps && (name.startsWith("__Host-") || name.startsWith("__Secure-") || name == "gr_session")) {
                builder.secure()
            }
            if (name == "gr_session" || name == "__Host-gr_session") {
                builder.httpOnly()
            }
            out.add(builder.build())
        }
        return out
    }

    internal fun reconcileCookies(
        existing: List<Cookie>,
        parsed: List<Cookie>,
        host: String,
    ): List<Cookie> {
        val presentNames = parsed.mapTo(HashSet(parsed.size)) { it.name }
        val updates = ArrayList<Cookie>(parsed.size + existing.size)
        updates.addAll(parsed)
        for (old in existing) {
            if (old.name in ALLOWED_MEMBER_COOKIE_NAMES && old.name !in presentNames) {
                val expired = Cookie.Builder()
                    .name(old.name)
                    .value("")
                    .path(old.path.ifBlank { "/" })
                    .expiresAt(0L)
                    .apply {
                        if (old.hostOnly) hostOnlyDomain(old.domain.ifBlank { host })
                        else domain(old.domain.ifBlank { host })
                        if (old.secure) secure()
                        if (old.httpOnly) httpOnly()
                    }
                    .build()
                updates.add(expired)
            }
        }
        return updates
    }

    fun syncJarToWebView(baseUrl: String, cookieJar: PersistentCookieJar) {
        if (!isAllowedShellOrigin(baseUrl, baseUrl, BuildConfig.DEBUG)) return
        val origin = originUrl(baseUrl) ?: return
        val httpUrl = baseUrl.toHttpUrlOrNull() ?: return
        val cookies = cookieJar.loadForRequest(httpUrl)
        if (cookies.isEmpty()) return
        runCatching {
            val cm = CookieManager.getInstance()
            cm.setAcceptCookie(true)
            val nowMs = System.currentTimeMillis()
            for (c in cookies) {
                cm.setCookie(origin, buildSetCookieHeader(c, nowMs))
            }
            cm.flush()
        }
    }

    fun syncWebViewToJar(baseUrl: String, cookieJar: PersistentCookieJar): Boolean {
        if (!isAllowedShellOrigin(baseUrl, baseUrl, BuildConfig.DEBUG)) return false
        val origin = originUrl(baseUrl) ?: return false
        val httpUrl = baseUrl.toHttpUrlOrNull() ?: return false
        val cm = runCatching { CookieManager.getInstance() }.getOrNull() ?: return false
        val existing = cookieJar.loadForRequest(httpUrl)
        val raw = runCatching { cm.getCookie(origin) }.getOrNull()
        val parsed = parseWebViewCookies(raw, baseUrl)
        val existingMap = existing
            .filter { it.name in ALLOWED_MEMBER_COOKIE_NAMES }
            .associate { it.name to it.value }
        val parsedMap = parsed.associate { it.name to it.value }
        val updates = reconcileCookies(existing, parsed, httpUrl.host)
        if (updates.isNotEmpty()) {
            cookieJar.saveFromResponse(httpUrl, updates)
        }
        return parsedMap.isNotEmpty() && existingMap != parsedMap
    }

    suspend fun clearWebViewSessionSuspend() {
        runCatching {
            val cm = CookieManager.getInstance() ?: return@runCatching
            withTimeoutOrNull(2_000L) {
                suspendCancellableCoroutine { cont ->
                    cm.removeAllCookies {
                        if (cont.isActive) cont.resume(Unit)
                    }
                }
            }
            cm.flush()
        }
        val deleteStorage = {
            runCatching { WebStorage.getInstance()?.deleteAllData() }
        }
        val mainLooper = runCatching { Looper.getMainLooper() }.getOrNull()
        if (mainLooper != null && Looper.myLooper() != mainLooper) {
            runCatching { Handler(mainLooper).post { deleteStorage() } }
                .onFailure { deleteStorage() }
        } else {
            deleteStorage()
        }
    }

    fun clearWebViewSession() {
        runCatching {
            val cm = CookieManager.getInstance()
            cm.removeAllCookies(null)
            cm.flush()
        }
        val deleteStorage = {
            runCatching { WebStorage.getInstance().deleteAllData() }
        }
        val mainLooper = runCatching { Looper.getMainLooper() }.getOrNull()
        if (mainLooper != null && Looper.myLooper() != mainLooper) {
            runCatching { Handler(mainLooper).post { deleteStorage() } }
                .onFailure { deleteStorage() }
        } else {
            deleteStorage()
        }
    }

    internal val ALLOWED_MEMBER_COOKIE_NAMES = setOf(
        "gr_session",
        "__Host-gr_session",
        "gr_csrf",
        "__Host-gr_csrf",
    )
    private const val DEFAULT_WEBVIEW_COOKIE_TTL_MS = 14L * 24L * 60L * 60L * 1000L
}
