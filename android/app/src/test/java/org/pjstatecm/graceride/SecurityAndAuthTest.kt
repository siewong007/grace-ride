package org.pjstatecm.graceride

import android.content.ContextWrapper
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.test.UnconfinedTestDispatcher
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.setMain
import okhttp3.Cookie
import okhttp3.HttpUrl.Companion.toHttpUrl
import okhttp3.mockwebserver.MockResponse
import okhttp3.mockwebserver.MockWebServer
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.pjstatecm.graceride.data.api.apiJson
import org.pjstatecm.graceride.data.repo.AuthState
import org.pjstatecm.graceride.data.session.AesGcmCodec
import org.pjstatecm.graceride.data.session.InMemoryStore
import org.pjstatecm.graceride.data.session.PersistentCookieJar
import org.pjstatecm.graceride.di.AppContainer
import org.pjstatecm.graceride.notifications.NotificationHelper
import org.pjstatecm.graceride.platform.BiometricAvailability
import org.pjstatecm.graceride.platform.BiometricCryptoDriver
import org.pjstatecm.graceride.platform.BiometricSignResult
import org.pjstatecm.graceride.ui.components.isValidTurnstileSiteKey
import org.pjstatecm.graceride.ui.isSafeExternalWebUrl
import org.pjstatecm.graceride.ui.screens.login.LoginViewModel
import java.security.GeneralSecurityException
import java.security.KeyFactory
import java.security.KeyPair
import java.security.KeyPairGenerator
import java.security.Signature
import java.security.spec.ECGenParameterSpec
import java.security.spec.X509EncodedKeySpec
import java.util.Base64
import javax.crypto.KeyGenerator

@OptIn(ExperimentalCoroutinesApi::class)
class SecurityAndAuthTest {

    private lateinit var server: MockWebServer
    private lateinit var store: InMemoryStore
    private lateinit var container: AppContainer
    private val extraContainers = mutableListOf<AppContainer>()

    @Before fun setup() {
        Dispatchers.setMain(UnconfinedTestDispatcher())
        server = MockWebServer()
        server.start()
        store = InMemoryStore()
        container = AppContainer(null, store, defaultBaseUrl = server.url("/").toString())
    }

    @After fun teardown() {
        extraContainers.forEach { it.shutdownForTest() }
        extraContainers.clear()
        container.shutdownForTest(server)
        Dispatchers.resetMain()
    }

    @Test fun authRepositoryRestoresCachedMeOnOfflineColdStartWhenCookiesPresent() = runBlocking {
        server.enqueue(
            MockResponse()
                .addHeader("Set-Cookie", "gr_session=tok123; Path=/; Max-Age=3600; HttpOnly")
                .setBody(Fixtures.ME_MEMBER)
        )
        container.auth.refresh()
        assertTrue(container.auth.state.value is AuthState.SignedIn)
        assertTrue(container.cookieJar.hasCookies())
        assertNotNull(store.getString("cached_me_v1"))

        val offlineContainer = AppContainer(null, store, defaultBaseUrl = server.url("/").toString()).also { extraContainers += it }
        server.shutdown()

        offlineContainer.auth.refresh()
        val restored = offlineContainer.auth.state.value as? AuthState.SignedIn
        assertNotNull("Expected cached SignedIn state during offline cold start", restored)
        assertEquals("Test Member", restored!!.me.name)
    }

    @Test fun authRepositoryUnauthorizedAndLogoutClearAllLocalArtifacts() = runBlocking {
        server.enqueue(
            MockResponse()
                .addHeader("Set-Cookie", "gr_session=tok123; Path=/; Max-Age=3600; HttpOnly")
                .setBody(Fixtures.ME_MEMBER)
        )
        container.auth.refresh()
        store.putString("notif_hide_lock_details", "1")

        var clearedCount = 0
        container.onSessionCleared = { clearedCount++ }

        assertTrue(container.cookieJar.hasCookies())

        server.enqueue(MockResponse().setResponseCode(401).setBody("""{"error":"expired"}"""))
        container.auth.refresh()

        assertEquals(AuthState.SignedOut, container.auth.state.value)
        assertFalse(container.cookieJar.hasCookies())
        assertNull(store.getString("cached_me_v1"))
        assertNull(store.getString("notif_hide_lock_details"))
        assertEquals(1, clearedCount)

        server.enqueue(
            MockResponse()
                .addHeader("Set-Cookie", "gr_session=tok456; Path=/; Max-Age=3600; HttpOnly")
                .setBody(Fixtures.ME_MEMBER)
        )
        container.auth.refresh()
        store.putString("notif_hide_lock_details", "1")
        server.enqueue(MockResponse().setResponseCode(500).setBody("""{"error":"down"}"""))
        container.auth.logout()

        assertEquals(AuthState.SignedOut, container.auth.state.value)
        assertFalse(container.cookieJar.hasCookies())
        assertNull(store.getString("cached_me_v1"))
        assertNull(store.getString("notif_hide_lock_details"))
        assertEquals(2, clearedCount)
    }

    @Test fun loginViewModelValidatesEmailAndServerUrl() {
        store.putString("last_email", "saved@example.org")
        val vm = LoginViewModel(container, devAvailable = false)
        assertEquals("saved@example.org", vm.state.value.email)

        vm.applyServer("not-a-valid-url")
        assertEquals(R.string.login_invalid_server, vm.state.value.errorRes)

        val dummyCtx = ContextWrapper(null)
        vm.setEmail("   ")
        vm.signInWithPasskey(dummyCtx)
        assertEquals(R.string.login_email_required, vm.state.value.errorRes)

        vm.setEmail("missing-at-symbol")
        vm.signInWithPasskey(dummyCtx)
        assertEquals(R.string.login_email_required, vm.state.value.errorRes)
    }

    @Test fun externalWebUrlAndTurnstileSiteKeyValidatorsEnforceAllowlists() {
        assertTrue(isSafeExternalWebUrl("https://graceride.saliminn.my/licenses", allowDebugHttp = false))
        assertTrue(isSafeExternalWebUrl("tg://resolve?domain=graceride_bot", allowDebugHttp = false))
        assertFalse(isSafeExternalWebUrl("http://graceride.saliminn.my/login", allowDebugHttp = false))
        assertFalse(isSafeExternalWebUrl("javascript:alert(1)", allowDebugHttp = true))
        assertFalse(isSafeExternalWebUrl("https://user:pass@evil.example/", allowDebugHttp = true))
        assertTrue(isValidTurnstileSiteKey("0x4AAAAAAAbcDef_-123"))
        assertFalse(isValidTurnstileSiteKey("bad';alert(1);//"))
    }

    @Test fun aesGcmCodecEncryptsWithRandomIvAndBindsKeyAad() {
        val kg = KeyGenerator.getInstance("AES")
        kg.init(256)
        val key = kg.generateKey()

        val c1 = AesGcmCodec.encrypt(key, "gr_cookies_v1", "secret-session-cookie")
        val c2 = AesGcmCodec.encrypt(key, "gr_cookies_v1", "secret-session-cookie")
        assertTrue(c1.startsWith("v2:"))
        assertTrue(c1 != c2)
        assertEquals("secret-session-cookie", AesGcmCodec.decrypt(key, "gr_cookies_v1", c1))

        val wrongKeyRejected = runCatching {
            AesGcmCodec.decrypt(key, "other_key", c1)
        }.exceptionOrNull()
        assertTrue(wrongKeyRejected is GeneralSecurityException)

        val tampered = c1.dropLast(2) + if (c1.endsWith("==")) "AA" else "=="
        val tamperedRejected = runCatching {
            AesGcmCodec.decrypt(key, "gr_cookies_v1", tampered)
        }.exceptionOrNull()
        assertTrue(tamperedRejected is GeneralSecurityException)
    }

    @Test fun persistentCookieJarEnforcesHostAndSecurePrefixes() {
        val httpsUrl = "https://graceride.saliminn.my/api/auth/me".toHttpUrl()
        val httpUrl = "http://graceride.saliminn.my/api/auth/me".toHttpUrl()
        val jar = PersistentCookieJar(InMemoryStore())

        val badHostPath = Cookie.parse(httpsUrl, "__Host-gr_session=bad1; Path=/api; Secure; HttpOnly")!!
        val badHostDomain = Cookie.parse(httpsUrl, "__Host-gr_session=bad2; Domain=graceride.saliminn.my; Path=/; Secure; HttpOnly")!!
        val badSecure = Cookie.parse(httpUrl, "__Secure-tok=bad3; Path=/; HttpOnly")!!
        val goodHost = Cookie.parse(httpsUrl, "__Host-gr_session=good1; Path=/; Secure; HttpOnly")!!
        jar.saveFromResponse(httpUrl, listOf(badSecure))
        jar.saveFromResponse(httpsUrl, listOf(badHostPath, badHostDomain, goodHost))

        assertEquals(listOf("good1"), jar.loadForRequest(httpsUrl).map { it.value })
        assertTrue(jar.loadForRequest(httpUrl).isEmpty())
    }

    @Test fun biometricEnrollmentDirectLoginAppGateAndInvalidationFlow() = runBlocking {
        val driver = FakeBiometricCryptoDriver()
        val bioContainer = AppContainer(null, store, driver, defaultBaseUrl = server.url("/").toString()).also { extraContainers += it }
        val ctx = ContextWrapper(null)
        assertEquals(BiometricAvailability.AVAILABLE, bioContainer.biometric.availability(ctx))

        server.enqueue(
            MockResponse()
                .addHeader("Set-Cookie", "gr_session=tok-init; Path=/; Max-Age=3600; HttpOnly")
                .setBody("""{"ok":true}""")
        )
        server.enqueue(MockResponse().setBody(Fixtures.ME_MEMBER))
        bioContainer.auth.devLogin("member@example.org")
        assertEquals(1L, bioContainer.biometric.pendingOptInUserId.value)
        bioContainer.biometric.dismissOptIn(1L)

        server.enqueue(MockResponse().setBody("""{"challenge_id":"reg-cid-1","challenge":"reg-chal-1"}"""))
        server.enqueue(MockResponse().setBody("""{"ok":true,"id":42,"credential_id":"bio-cred-0123456789abcdef","label":"Pixel Test"}"""))
        server.enqueue(MockResponse().setBody(Fixtures.ME_MEMBER))
        val enrollRes = bioContainer.auth.enrollBiometric(ctx, "Enable", "Verify", "Cancel", "Pixel Test")
        assertTrue(enrollRes is BiometricSignResult.Success)
        server.takeRequest()
        server.takeRequest()
        server.takeRequest()
        val regFinishReq = server.takeRequest()
        val regBody = apiJson.parseToJsonElement(regFinishReq.body.readUtf8()) as kotlinx.serialization.json.JsonObject
        val sentPub = (regBody["public_key"] as kotlinx.serialization.json.JsonPrimitive).content
        val sentSig = (regBody["signature"] as kotlinx.serialization.json.JsonPrimitive).content
        assertTrue(verifyEcSignature(sentPub, "graceride-biometric-v1:register:reg-chal-1", sentSig))
        server.takeRequest()

        server.enqueue(MockResponse().setBody("""{"ok":true}"""))
        bioContainer.auth.logout()
        assertEquals(AuthState.SignedOut, bioContainer.auth.state.value)
        assertFalse(bioContainer.cookieJar.hasCookies())
        assertFalse(bioContainer.biometric.appUnlocked.value)
        server.takeRequest()

        server.enqueue(MockResponse().setBody("""{"challenge_id":"log-cid-1","challenge":"log-chal-1"}"""))
        server.enqueue(
            MockResponse()
                .addHeader("Set-Cookie", "gr_session=tok-bio; Path=/; Max-Age=3600; HttpOnly")
                .setBody("""{"ok":true}""")
        )
        server.enqueue(MockResponse().setBody(Fixtures.ME_MEMBER))
        val loginRes = bioContainer.auth.loginWithBiometric(ctx, null, "Sign in", "Verify", "Cancel")
        assertTrue(loginRes is BiometricSignResult.Success)
        assertTrue(bioContainer.auth.state.value is AuthState.SignedIn)
        assertTrue(bioContainer.biometric.appUnlocked.value)
        server.takeRequest()
        server.takeRequest()
        server.takeRequest()

        val coldContainer = AppContainer(null, store, driver, defaultBaseUrl = server.url("/").toString()).also { extraContainers += it }
        server.enqueue(MockResponse().setBody(Fixtures.ME_MEMBER))
        coldContainer.auth.refresh()
        assertTrue(coldContainer.biometric.requiresAppGate(1L))
        coldContainer.biometric.markAppUnlocked()
        assertFalse(coldContainer.biometric.requiresAppGate(1L))

        driver.nextSignInvalidated = true
        server.enqueue(MockResponse().setBody("""{"challenge_id":"log-cid-2","challenge":"log-chal-2"}"""))
        val invRes = coldContainer.auth.loginWithBiometric(ctx, null, "Sign in", "Verify", "Cancel")
        assertEquals(BiometricSignResult.KeyInvalidated, invRes)
        assertNull(coldContainer.biometric.enrollment.value)
        assertTrue(coldContainer.biometric.keyInvalidatedNotice.value)
        assertTrue(driver.deleted)
    }

    @Test fun notificationHelperRoutesChannelsByPriorityAndType() {
        assertEquals(NotificationHelper.CHANNEL_RIDES_URGENT, NotificationHelper.channelFor("cost", "other", "urgent"))
        assertEquals(NotificationHelper.CHANNEL_CHAT, NotificationHelper.channelFor("ride", "trip_chat", "normal"))
        assertEquals(NotificationHelper.CHANNEL_RIDES_UPDATES, NotificationHelper.channelFor("ride", "assigned", "normal"))
        assertEquals(NotificationHelper.CHANNEL_COMMUNITY, NotificationHelper.channelFor("announcement", "news", "low"))
    }

    private fun verifyEcSignature(pubB64Url: String, message: String, sigB64Url: String): Boolean {
        val pubBytes = Base64.getUrlDecoder().decode(pubB64Url)
        val pubKey = KeyFactory.getInstance("EC").generatePublic(X509EncodedKeySpec(pubBytes))
        val sigBytes = Base64.getUrlDecoder().decode(sigB64Url)
        return Signature.getInstance("SHA256withECDSA").run {
            initVerify(pubKey)
            update(message.toByteArray(Charsets.UTF_8))
            verify(sigBytes)
        }
    }

    private class FakeBiometricCryptoDriver : BiometricCryptoDriver {
        var keyPair: KeyPair? = null
        var nextSignInvalidated: Boolean = false
        var deleted: Boolean = false

        override fun availability(context: android.content.Context?): BiometricAvailability = BiometricAvailability.AVAILABLE

        override suspend fun generateAndSign(
            context: android.content.Context,
            payload: ByteArray,
            title: String,
            subtitle: String,
            cancelText: String,
            attestationChallenge: ByteArray?,
        ): BiometricSignResult {
            val kpg = KeyPairGenerator.getInstance("EC")
            kpg.initialize(ECGenParameterSpec("secp256r1"))
            val kp = kpg.generateKeyPair()
            keyPair = kp
            deleted = false
            val sig = Signature.getInstance("SHA256withECDSA").apply {
                initSign(kp.private)
                update(payload)
            }.sign()
            return BiometricSignResult.Success(
                signatureB64Url = Base64.getUrlEncoder().withoutPadding().encodeToString(sig),
                publicKeyB64Url = Base64.getUrlEncoder().withoutPadding().encodeToString(kp.public.encoded),
            )
        }

        override suspend fun signWithEnrolledKey(
            context: android.content.Context,
            payload: ByteArray,
            title: String,
            subtitle: String,
            cancelText: String,
        ): BiometricSignResult {
            if (nextSignInvalidated) {
                nextSignInvalidated = false
                deleteKey()
                return BiometricSignResult.KeyInvalidated
            }
            val kp = keyPair ?: return BiometricSignResult.KeyInvalidated
            val sig = Signature.getInstance("SHA256withECDSA").apply {
                initSign(kp.private)
                update(payload)
            }.sign()
            return BiometricSignResult.Success(
                signatureB64Url = Base64.getUrlEncoder().withoutPadding().encodeToString(sig),
                publicKeyB64Url = Base64.getUrlEncoder().withoutPadding().encodeToString(kp.public.encoded),
            )
        }

        override suspend fun verifyLocalUnlock(
            context: android.content.Context,
            title: String,
            subtitle: String,
            cancelText: String,
        ): BiometricSignResult = signWithEnrolledKey(context, ByteArray(32), title, subtitle, cancelText)

        override fun deleteKey() {
            keyPair = null
            deleted = true
        }
    }
}
