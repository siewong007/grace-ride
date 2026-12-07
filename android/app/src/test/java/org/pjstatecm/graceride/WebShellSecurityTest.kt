package org.pjstatecm.graceride

import android.content.ContextWrapper
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.test.UnconfinedTestDispatcher
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.setMain
import okhttp3.Cookie
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.pjstatecm.graceride.data.session.InMemoryStore
import org.pjstatecm.graceride.di.AppContainer
import org.pjstatecm.graceride.platform.CheckinParseResult
import org.pjstatecm.graceride.platform.parseCheckinInput
import org.pjstatecm.graceride.ui.Routes
import org.pjstatecm.graceride.ui.components.ALLOWED_TURNSTILE_ACTIONS
import org.pjstatecm.graceride.ui.isSafeExternalWebUrl
import org.pjstatecm.graceride.ui.shell.GraceRideNativeBridge
import org.pjstatecm.graceride.ui.shell.WebSessionCookieBridge

@OptIn(ExperimentalCoroutinesApi::class)
class WebShellSecurityTest {

    private lateinit var container: AppContainer

    @Before fun setup() {
        Dispatchers.setMain(UnconfinedTestDispatcher())
        container = AppContainer(
            context = null,
            storeOverride = InMemoryStore(),
            defaultBaseUrl = "https://graceride.saliminn.my/",
        )
    }

    @After fun teardown() {
        container.shutdownForTest()
        Dispatchers.resetMain()
    }

    @Test fun allowedShellOriginEnforcesExactSchemeHostPortAndHttpsInRelease() {
        val prodBase = "https://graceride.saliminn.my/"
        assertTrue(WebSessionCookieBridge.isAllowedShellOrigin("https://graceride.saliminn.my/rides/42", prodBase, allowDebugHttp = false))
        assertTrue(WebSessionCookieBridge.isAllowedShellOrigin("https://GRACERIDE.SALIMINN.MY:443/", prodBase, allowDebugHttp = false))

        assertFalse(WebSessionCookieBridge.isAllowedShellOrigin("http://graceride.saliminn.my/rides", prodBase, allowDebugHttp = false))
        assertFalse(WebSessionCookieBridge.isAllowedShellOrigin("https://evil.example/rides", prodBase, allowDebugHttp = false))
        assertFalse(WebSessionCookieBridge.isAllowedShellOrigin("https://sub.graceride.saliminn.my/rides", prodBase, allowDebugHttp = false))
        assertFalse(WebSessionCookieBridge.isAllowedShellOrigin("https://graceride.saliminn.my:8443/rides", prodBase, allowDebugHttp = false))
        assertFalse(WebSessionCookieBridge.isAllowedShellOrigin("https://user@graceride.saliminn.my/rides", prodBase, allowDebugHttp = false))
        assertFalse(WebSessionCookieBridge.isAllowedShellOrigin("javascript:alert(1)", prodBase, allowDebugHttp = false))
        assertFalse(WebSessionCookieBridge.isAllowedShellOrigin("file:///etc/hosts", prodBase, allowDebugHttp = false))
        assertFalse(WebSessionCookieBridge.isAllowedShellOrigin("https://graceride.saliminn.my/rides\r\nX:1", prodBase, allowDebugHttp = false))

        val debugBase = "http://10.0.2.2:8080/"
        assertFalse(WebSessionCookieBridge.isAllowedShellOrigin(debugBase, debugBase, allowDebugHttp = false))
        assertTrue(WebSessionCookieBridge.isAllowedShellOrigin("http://10.0.2.2:8080/home", debugBase, allowDebugHttp = true))
        assertFalse(WebSessionCookieBridge.isAllowedShellOrigin("http://10.0.2.2:9090/home", debugBase, allowDebugHttp = true))
    }

    @Test fun cookieBridgeSanitizesSetCookieHeadersAndParsesSessionCookies() {
        val dirty = Cookie.Builder()
            .name("gr_session")
            .value("tok123")
            .hostOnlyDomain("graceride.saliminn.my")
            .path("/")
            .secure()
            .httpOnly()
            .expiresAt(System.currentTimeMillis() + 60_000L)
            .build()
        val header = WebSessionCookieBridge.buildSetCookieHeader(dirty)
        assertTrue(header.startsWith("gr_session=tok123; Path=/"))
        assertTrue(header.contains("; Secure"))
        assertTrue(header.contains("; HttpOnly"))
        assertTrue(header.contains("; SameSite=Lax"))
        assertFalse(header.contains('\r'))
        assertFalse(header.contains('\n'))

        val parsed = WebSessionCookieBridge.parseWebViewCookies(
            rawCookieHeader = "__Host-gr_session=abc; lang=zh",
            baseUrl = "https://graceride.saliminn.my/",
        )
        assertEquals(1, parsed.size)
        val session = parsed.first { it.name == "__Host-gr_session" }
        assertTrue(session.secure)
        assertTrue(session.httpOnly)
        assertEquals("/", session.path)
        assertEquals("graceride.saliminn.my", session.domain)
    }

    @Test fun nativeBridgeRejectsAllCallsWhenCurrentPageIsUntrustedOrigin() {
        var currentUrl: String? = "https://evil.example/phish"
        var qrRequested: String? = null
        var flagSecureSeen: Boolean? = null
        val bridge = GraceRideNativeBridge(
            context = ContextWrapper(null),
            container = container,
            currentUrlProvider = { currentUrl },
            onOpenQrScanner = { qrRequested = it },
            onSetFlagSecure = { flagSecureSeen = it },
        )

        assertFalse(bridge.isTrustedCaller())
        assertEquals("{}", bridge.getNativeInfo())
        assertFalse(bridge.startLiveLocation(1L, 2L))
        assertFalse(bridge.stopLiveLocation(false))
        assertFalse(bridge.syncSession())
        assertFalse(bridge.notifyLoggedOut())
        assertFalse(bridge.notifySessionLocked())
        assertFalse(bridge.setLanguage("en"))
        assertFalse(bridge.setThemeMode("dark"))
        assertFalse(bridge.openExternalUrl("https://waze.com/ul?q=test"))
        assertFalse(bridge.shareText("Title", "Body"))
        assertFalse(bridge.openQrScanner("cb1"))
        assertFalse(bridge.setFlagSecure(true))
        assertEquals(null, qrRequested)
        assertEquals(null, flagSecureSeen)

        currentUrl = "https://graceride.saliminn.my/events/5"
        assertTrue(bridge.isTrustedCaller())
        // While auth state is Loading / SignedOut, privileged live location & widget refresh stay blocked.
        assertFalse(bridge.startLiveLocation(1L, 2L))
        assertFalse(bridge.refreshWidget())
        assertFalse(bridge.openQrScanner("bad;alert(1)"))
        assertTrue(bridge.openQrScanner("qr_cb_1"))
        assertEquals("qr_cb_1", qrRequested)
        assertTrue(bridge.setFlagSecure(true))
        assertEquals(true, flagSecureSeen)
    }

    @Test fun sanitizePathWithQueryPreservesQueryWhileBlockingTraversal() {
        assertEquals("/events?tab=upcoming", Routes.sanitizePathWithQuery("/events?tab=upcoming"))
        assertEquals("/invite/abc?code=123", Routes.sanitizePathWithQuery("/invite/abc?code=123"))
        assertNull(Routes.sanitizePathWithQuery("//evil.example/events?tab=upcoming"))
        assertNull(Routes.sanitizePathWithQuery("/events/../admin?tab=1"))
        assertNull(Routes.sanitizePathWithQuery("/events\r\n?tab=1"))
    }

    @Test fun parseWebViewCookiesAllowlistsMemberCookiesAndReconcilesDeletions() {
        val parsed = WebSessionCookieBridge.parseWebViewCookies(
            "gr_session=tok123; gr_visit=vis999; tracker=evil; __Host-gr_csrf=csrf1",
            "https://graceride.saliminn.my",
        )
        assertEquals(setOf("gr_session", "__Host-gr_csrf"), parsed.map { it.name }.toSet())

        val stale = Cookie.Builder()
            .name("gr_session")
            .value("tok123")
            .domain("graceride.saliminn.my")
            .path("/")
            .secure()
            .httpOnly()
            .hostOnlyDomain("graceride.saliminn.my")
            .expiresAt(System.currentTimeMillis() + 60_000L)
            .build()
        val reconciled = WebSessionCookieBridge.reconcileCookies(
            existing = listOf(stale),
            parsed = emptyList(),
            host = "graceride.saliminn.my",
        )
        assertEquals(1, reconciled.size)
        assertEquals("gr_session", reconciled[0].name)
        assertTrue(reconciled[0].expiresAt <= 0L)
    }

    @Test fun externalUrlValidatorHandlesMalformedUrisAndTelegramAndPasswordResetTurnstile() {
        assertFalse(isSafeExternalWebUrl("http://exa mple.com"))
        assertFalse(isSafeExternalWebUrl("https://[::1"))
        assertTrue(isSafeExternalWebUrl("tg://resolve?domain=graceride"))
        assertFalse(isSafeExternalWebUrl("tg://open?url=evil"))
        assertTrue("password_reset" in ALLOWED_TURNSTILE_ACTIONS)
        assertEquals(CheckinParseResult.Invalid, parseCheckinInput("x".repeat(2050), 1L))
    }
}
