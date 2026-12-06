package org.pjstatecm.graceride

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.test.UnconfinedTestDispatcher
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.setMain
import okhttp3.mockwebserver.MockResponse
import okhttp3.mockwebserver.MockWebServer
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.pjstatecm.graceride.data.api.NotificationItem
import org.pjstatecm.graceride.data.api.NotificationPageDto
import org.pjstatecm.graceride.data.api.NotificationPrefsDto
import org.pjstatecm.graceride.data.api.apiJson
import org.pjstatecm.graceride.data.repo.AuthState
import org.pjstatecm.graceride.data.session.InMemoryStore
import org.pjstatecm.graceride.di.AppContainer
import org.pjstatecm.graceride.domain.KlTime
import org.pjstatecm.graceride.notifications.NotificationHelper
import org.pjstatecm.graceride.notifications.RealtimeStreamClient
import org.pjstatecm.graceride.ui.NotifDestination
import org.pjstatecm.graceride.ui.NotifLinkRouter
import org.pjstatecm.graceride.ui.Routes
import java.util.Locale
import java.util.concurrent.TimeUnit

@OptIn(ExperimentalCoroutinesApi::class)
class NotificationsTest {

    private lateinit var server: MockWebServer
    private lateinit var container: AppContainer
    private val extraContainers = mutableListOf<AppContainer>()

    private fun trackContainer(c: AppContainer): AppContainer = c.also { extraContainers += it }

    @Before fun setup() {
        Dispatchers.setMain(UnconfinedTestDispatcher())
        server = MockWebServer()
        server.start()
        container = AppContainer(null, InMemoryStore(), defaultBaseUrl = server.url("/").toString())
    }

    @After fun teardown() {
        extraContainers.forEach { it.shutdownForTest() }
        extraContainers.clear()
        container.shutdownForTest(server)
        Dispatchers.resetMain()
    }

    private fun json(body: String) = MockResponse().setBody(body)

    @Test fun notifLinkRouterRoutesSafeInternalPathsToWebShellAndRejectsUntrusted() {
        assertEquals(NotifDestination.Web(Routes.HOME), NotifLinkRouter.resolve("/"))
        assertEquals(NotifDestination.Web("/rides/42?action=readiness"), NotifLinkRouter.resolve("/rides/42?action=readiness"))
        assertEquals(NotifDestination.Web(Routes.RIDES), NotifLinkRouter.resolve("/rides"))
        assertEquals(NotifDestination.Web("/events/9#top"), NotifLinkRouter.resolve("/events/9#top"))
        assertEquals(NotifDestination.Web(Routes.DRIVE_HUB), NotifLinkRouter.resolve("/drive"))
        assertEquals(NotifDestination.Web("/admin/events/9/plan?draft=4"), NotifLinkRouter.resolve("/admin/events/9/plan?draft=4"))
        assertEquals(NotifDestination.None, NotifLinkRouter.resolve("//evil.example/phish"))
        assertEquals(NotifDestination.None, NotifLinkRouter.resolve("/api/auth/logout"))
        assertEquals(NotifDestination.None, NotifLinkRouter.resolve("javascript:alert(1)"))
    }

    @Test fun notifLinkRouterExtractsTrustedIntentUrisOnly() {
        assertEquals(
            "/rides/42?action=readiness",
            NotifLinkRouter.extractPathFromIntentUri("https://graceride.saliminn.my/rides/42?action=readiness"),
        )
        assertEquals(
            "/drive",
            NotifLinkRouter.extractPathFromIntentUri("graceride://open/drive"),
        )
        assertEquals(null, NotifLinkRouter.extractPathFromIntentUri("https://evil.example/rides/42"))
        assertEquals(null, NotifLinkRouter.extractPathFromIntentUri("http://graceride.saliminn.my/rides/42"))
        assertEquals(null, NotifLinkRouter.extractPathFromIntentUri("javascript:alert(1)"))
    }

    @Test fun dtosDecodeNotificationPageAndPrefs() {
        val pageJson = """
            {
              "items": [
                {"id":10,"title":"Ride reminder","body":"Ready?","link":"/rides/7?action=readiness","read":false,"created_at":"2026-11-24 08:00:00","category":"ride","event_type":"ride_reminder","priority":"urgent","entity_type":"ride","entity_id":7}
              ],
              "next_before": 10,
              "unread": 3
            }
        """.trimIndent()
        val page = apiJson.decodeFromString<NotificationPageDto>(pageJson)
        assertEquals(1, page.items.size)
        assertEquals("ride", page.items[0].category)
        assertEquals("urgent", page.items[0].priority)
        assertEquals(10L, page.nextBefore)
        assertEquals(3, page.unread)

        val prefsJson = """
            {
              "push_opt_in": true,
              "muted_categories": ["cost"],
              "quiet_hours_start": "22:00",
              "quiet_hours_end": "07:00",
              "hide_lock_details": true
            }
        """.trimIndent()
        val prefs = apiJson.decodeFromString<NotificationPrefsDto>(prefsJson)
        assertTrue(prefs.pushOptIn)
        assertEquals(listOf("cost"), prefs.mutedCategories)
        assertEquals("22:00", prefs.quietHoursStart)
        assertEquals("07:00", prefs.quietHoursEnd)
        assertTrue(prefs.hideLockDetails)
    }

    @Test fun authUpdateUnreadUpdatesStateWithoutNetworkCall() = runBlocking {
        server.enqueue(json(Fixtures.ME_MEMBER))
        container.auth.refresh()
        val before = container.auth.me!!.unread
        container.auth.updateUnread(before + 5)
        val signedIn = container.auth.state.value as AuthState.SignedIn
        assertEquals(before + 5, signedIn.me.unread)
        assertEquals(1, server.requestCount)
    }

    @Test fun syncNotificationsSendsPassivePollHeaderWhenRequested() = runBlocking {
        val page = """{"items":[],"next_before":null,"unread":0}"""
        server.enqueue(json(page))
        RealtimeStreamClient.syncNotifications(
            community = container.community,
            auth = container.auth,
            store = InMemoryStore(),
            userId = 1L,
            surfaceNew = false,
            passive = true,
        )
        val req = server.takeRequest(5, TimeUnit.SECONDS)
        assertNotNull(req)
        assertEquals("1", req!!.getHeader("X-Passive-Poll"))

        server.enqueue(json(page))
        RealtimeStreamClient.syncNotifications(
            community = container.community,
            auth = container.auth,
            store = InMemoryStore(),
            userId = 1L,
            surfaceNew = false,
            passive = false,
        )
        val activeReq = server.takeRequest(5, TimeUnit.SECONDS)
        assertNotNull(activeReq)
        assertEquals(null, activeReq!!.getHeader("X-Passive-Poll"))
    }

    @Test fun notificationHelperCoversAllCategoriesAndroidCategoryPriorityAndChatParsing() {
        val allBackendCategories = listOf(
            "ride",
            "event",
            "cost",
            "help",
            "family",
            "admin",
            "announcement",
            "chat",
            "general",
        )
        allBackendCategories.forEach { cat ->
            assertNotNull("Missing label resource for category '$cat'", NotificationHelper.categoryLabelRes(cat))
        }
        assertEquals("live_trip_location", NotificationHelper.CHANNEL_LIVE_LOCATION)

        assertEquals(
            androidx.core.app.NotificationCompat.CATEGORY_MESSAGE,
            NotificationHelper.androidCategoryFor("chat", "trip_chat", "/rides/3"),
        )
        assertEquals(
            androidx.core.app.NotificationCompat.CATEGORY_REMINDER,
            NotificationHelper.androidCategoryFor("ride", "ride_reminder", "/rides/3?action=readiness"),
        )
        assertEquals(
            androidx.core.app.NotificationCompat.CATEGORY_EVENT,
            NotificationHelper.androidCategoryFor("event", "general", "/events/1"),
        )
        assertEquals(
            androidx.core.app.NotificationCompat.CATEGORY_STATUS,
            NotificationHelper.androidCategoryFor("cost", "general", "/costs"),
        )

        assertEquals(
            androidx.core.app.NotificationCompat.PRIORITY_HIGH,
            NotificationHelper.priorityFor(NotificationHelper.CHANNEL_RIDES_URGENT),
        )
        assertEquals(
            androidx.core.app.NotificationCompat.PRIORITY_LOW,
            NotificationHelper.priorityFor(NotificationHelper.CHANNEL_COMMUNITY),
        )
        assertEquals(
            androidx.core.app.NotificationCompat.PRIORITY_DEFAULT,
            NotificationHelper.priorityFor(NotificationHelper.CHANNEL_CHAT),
        )

        val chatItem = NotificationItem(
            id = 55L,
            title = "New trip chat message",
            body = "Brother Tan: I am waiting outside the main gate",
            link = "/rides/9",
            category = "chat",
            eventType = "trip_chat",
        )
        assertEquals(
            "Brother Tan" to "I am waiting outside the main gate",
            NotificationHelper.parseChatSenderAndText(chatItem, "Grace Ride"),
        )
        val plainItem = chatItem.copy(body = "See you soon")
        assertEquals(
            "New trip chat message" to "See you soon",
            NotificationHelper.parseChatSenderAndText(plainItem, "Grace Ride"),
        )
    }

    @Test fun klTimeNotificationDateIncludesCrossYearAndEpochMillis() {
        val epoch = KlTime.parseEpochMillis("2026-11-26 08:30:00")
        assertNotNull(epoch)
        assertEquals(
            "26 Nov",
            KlTime.notificationDate("2026-11-26 08:30:00", locale = Locale.ENGLISH, referenceYear = 2026),
        )
        assertEquals(
            "26 Nov 2025",
            KlTime.notificationDate("2025-11-26 08:30:00", locale = Locale.ENGLISH, referenceYear = 2026),
        )
        assertEquals(
            "11月26日",
            KlTime.notificationDate("2026-11-26 08:30:00", locale = Locale.SIMPLIFIED_CHINESE, referenceYear = 2026),
        )
        assertEquals(
            "2025年11月26日",
            KlTime.notificationDate("2025-11-26 08:30:00", locale = Locale.SIMPLIFIED_CHINESE, referenceYear = 2026),
        )
    }

    @Test fun appContainerTracksPendingLanguageSync() {
        val store = InMemoryStore()
        val langContainer = trackContainer(AppContainer(null, store))
        assertFalse(langContainer.isLangPendingSync())
        langContainer.markLangPendingSync(true)
        assertTrue(langContainer.isLangPendingSync())
        langContainer.markLangPendingSync(false)
        assertFalse(langContainer.isLangPendingSync())
    }

    @Test fun syncNotificationsSurfacesBurstAboveFiveItemsWithoutDropping() = runBlocking {
        val store = InMemoryStore()
        val syncContainer = trackContainer(AppContainer(null, store, defaultBaseUrl = server.url("/").toString()))

        server.enqueue(
            json("""{"items":[{"id":100,"title":"Old","body":"b","link":"/rides/1","read":true,"created_at":"2026-11-25 08:00:00","category":"ride"}],"next_before":null,"unread":0}"""),
        )
        RealtimeStreamClient.syncNotifications(
            community = syncContainer.community,
            auth = syncContainer.auth,
            store = store,
            userId = 1L,
            surfaceNew = false,
        )
        assertNotNull(server.takeRequest(5, TimeUnit.SECONDS))

        val burstItems = (107 downTo 101).joinToString(",") { id ->
            val min = (id - 100).toString().padStart(2, '0')
            """{"id":$id,"title":"Alert $id","body":"Body $id","link":"/rides/$id","read":false,"created_at":"2026-11-26 09:$min:00","category":"ride"}"""
        }
        server.enqueue(json("""{"items":[$burstItems],"next_before":null,"unread":7}"""))
        val res = RealtimeStreamClient.syncNotifications(
            community = syncContainer.community,
            auth = syncContainer.auth,
            store = store,
            userId = 1L,
            surfaceNew = true,
        )
        val pollReq = server.takeRequest(5, TimeUnit.SECONDS)
        assertNotNull(pollReq)
        assertTrue(pollReq!!.path!!.contains("limit=15"))
        assertEquals(7, res.surfaced.size)
        assertEquals((101L..107L).toList(), res.surfaced.map { it.id })
        assertEquals(107L, res.newWatermark)
    }
}
