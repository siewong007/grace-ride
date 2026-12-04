package org.pjstatecm.graceride

import android.content.Context
import android.graphics.Bitmap
import android.graphics.Canvas
import android.view.View
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.unit.Density
import androidx.lifecycle.ViewModelStore
import androidx.lifecycle.ViewModelStoreOwner
import androidx.lifecycle.viewmodel.compose.LocalViewModelStoreOwner
import androidx.navigation.compose.rememberNavController
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import java.io.File
import java.io.FileOutputStream
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.encodeToString
import okhttp3.mockwebserver.Dispatcher
import okhttp3.mockwebserver.MockResponse
import okhttp3.mockwebserver.MockWebServer
import okhttp3.mockwebserver.RecordedRequest
import org.junit.After
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.pjstatecm.graceride.data.api.apiJson
import org.pjstatecm.graceride.data.session.InMemoryStore
import org.pjstatecm.graceride.di.AppContainer
import org.pjstatecm.graceride.ui.GraceRideAppRoot
import org.pjstatecm.graceride.ui.screens.admin.AdminConsoleScreen
import org.pjstatecm.graceride.ui.screens.admin.AdminMembersScreen
import org.pjstatecm.graceride.ui.screens.admin.AdminSettingsScreen
import org.pjstatecm.graceride.ui.screens.costs.CostsScreen
import org.pjstatecm.graceride.ui.screens.drive.DriveHubScreen
import org.pjstatecm.graceride.ui.screens.events.EventsScreen
import org.pjstatecm.graceride.ui.screens.help.HelpScreen
import org.pjstatecm.graceride.ui.screens.login.LoginScreen
import org.pjstatecm.graceride.ui.screens.profile.GrokBotStudioScreen
import org.pjstatecm.graceride.ui.screens.profile.ProfileScreen
import org.pjstatecm.graceride.ui.screens.profile.SecuritySettingsScreen
import org.pjstatecm.graceride.ui.screens.reimbursements.ReimbursementsScreen
import org.pjstatecm.graceride.ui.screens.reports.ReportScreen
import org.pjstatecm.graceride.ui.screens.rides.RidesScreen
import org.pjstatecm.graceride.ui.screens.traffic.TrafficHubScreen
import org.pjstatecm.graceride.ui.theme.GraceRideTheme

@RunWith(AndroidJUnit4::class)
class ScreenAuditCaptureAndroidTest {

    @get:Rule
    val compose = createComposeRule()

    private lateinit var server: MockWebServer
    private lateinit var container: AppContainer
    private var hostView: View? = null

    private val targetContext: Context
        get() = InstrumentationRegistry.getInstrumentation().targetContext

    private fun res(id: Int, vararg args: Any): String =
        if (args.isEmpty()) targetContext.getString(id) else targetContext.getString(id, *args)

    private fun outputDir(): File {
        val base = targetContext.getExternalFilesDir(null) ?: targetContext.filesDir
        return File(base, "audit_pngs").apply { mkdirs() }
    }

    @Before
    fun setup() {
        hostView = null
        server = MockWebServer()
        server.start()
        container = AppContainer(targetContext, InMemoryStore())
        container.setBaseUrl(server.url("/").toString())
        container.launchSplashShown = true
        container.secureStore.putString("notif_perm_asked", "1")
    }

    @After
    fun teardown() {
        runCatching { server.shutdown() }
    }

    private fun fullPermissions(): List<String> = listOf(
        "rides.view", "rides.create", "rides.update", "rides.delete",
        "drive.view", "drive.create", "drive.update", "drive.delete",
        "events.view", "events.create", "events.publish",
        "costs.view", "costs.update",
        "reimbursements.view", "reimbursements.create", "reimbursements.update",
        "help.view", "help.create",
        "report.view",
        "admin_dashboard.view",
        "admin_plan.view", "admin_plan.update",
        "admin_rides.view", "admin_rides.update",
        "admin_live.view", "admin_area_photos.view",
        "admin_fares.view", "admin_areas.view",
        "admin_members.view", "admin_members.update",
        "admin_invites.view", "admin_invites.create",
        "admin_recovery.view", "admin_recovery.update",
        "admin_announcements.view", "admin_roles.view",
        "admin_audit.view", "admin_settings.view", "admin_settings.update",
        "admin_groups.view", "admin_groups.create", "admin_groups.update",
    )

    private fun setupDispatcher(signedIn: Boolean) {
        val rolesJson = apiJson.encodeToString(listOf("superadmin", "admin", "driver", "traffic_head"))
        val permsJson = apiJson.encodeToString(fullPermissions())
        val meJson = """
            {
              "id": 1,
              "name": "Audit Tester",
              "email": "audit@graceride.org",
              "phone": "012-3456789",
              "avatar_color": "blue",
              "avatar_icon": "grokbot:squircle:blue:smile",
              "roles": $rolesJson,
              "role_names": {},
              "permissions": $permsJson,
              "status": "active",
              "lang": "en",
              "terms_accepted": true,
              "mfa_ok": true,
              "passkey_count": 1
            }
        """.trimIndent()
        val rideJson = """{"id":40,"status":"confirmed","pickup_at":"2026-12-20 09:00:00","area":{"id":1,"name":"PJ Section 14"},"destination":"Grace Hall","seats":2,"passenger":{"id":1,"name":"Audit Tester"},"driver":{"id":2,"name":"Daniel Tan"},"viewer":{"is_passenger":true,"is_driver":false,"is_staff":true}}"""
        val eventJson = """[{"id":50,"title":"Youth Worship","starts_at":"2026-12-20 09:00:00","location":"Main Sanctuary","status":"published","going":18,"capacity":50,"spots_left":32}]"""
        val shareJson = """[{"id":30,"settlement_id":3,"title":"Fuel Nov","event_title":"Youth Worship","amount_cents":1250,"status":"unpaid","payee_name":"Finance Team","payee_phone":"012-9998888"}]"""
        val reimbJson = """{"items":[{"id":71,"user":{"id":1,"name":"Audit Tester"},"kind":"grab","amount_cents":1850,"description":"Grab Toll Receipt","status":"pending","created_at":"2026-12-10 09:30:00"},{"id":72,"user":{"id":1,"name":"Audit Tester"},"kind":"mileage","amount_cents":6400,"description":"Youth Camp Roundtrip","status":"paid","high_amount":true,"batch_id":4,"paid_at":"2026-12-11 14:00:00","created_at":"2026-12-09 09:30:00"}],"total":2,"page":1,"page_size":20,"total_pages":1}"""
        val guideJson = """[{"id":1,"slug":"pickup-gate","title_en":"Pickup Gate Guide","title_zh":"接送点指南","summary_en":"Where to meet your driver safely","summary_zh":"安全会合说明","published":true,"audience":"member","step_count":3}]"""
        val reportJson = """{"user":{"id":1,"name":"Audit Tester"},"month":"2026-12","range":"monthly","type":"all","period_start":"2026-12-01","period_end":"2027-01-01","period_end_inclusive":"2026-12-31","rides_driven":6,"rides_received":4,"distance_km":120,"reimbursement_cents":4500,"events_attended":3,"costs_paid_cents":1500,"badges":[]}"""
        val usersJson = """{"items":[{"id":10,"name":"Pending Lee","email":"lee@example.org","phone":"012-1112222","roles":[],"status":"pending","created_at":"2026-12-01 08:00:00","passkeys":0,"groups":""},{"id":11,"name":"Grace Lim","email":"grace@example.org","phone":"012-3334444","roles":["driver"],"status":"active","created_at":"2026-11-15 08:00:00","passkeys":1,"groups":"Youth"}],"total":2,"page":1,"page_size":50,"total_pages":1}"""

        server.dispatcher = object : Dispatcher() {
            override fun dispatch(request: RecordedRequest): MockResponse {
                val path = request.path?.substringBefore('?').orEmpty()
                return when {
                    path == "/api/auth/me" && !signedIn -> MockResponse().setResponseCode(401).setBody("""{"error":"UNAUTHENTICATED"}""")
                    path == "/api/auth/me" -> MockResponse().setBody(meJson)
                    path == "/api/auth/passkeys" -> MockResponse().setBody("""[{"id":11,"label":"Pixel Passkey","created_at":"2026-11-01 09:00:00"}]""")
                    path == "/api/auth/biometrics" -> MockResponse().setBody("[]")
                    path == "/api/notifications/preferences" ->
                        MockResponse().setBody("""{"push_opt_in":true,"whatsapp_opt_in":false,"readiness_prompt_mins":45,"driver_remind_mins":60,"muted_categories":[],"quiet_hours_start":"","quiet_hours_end":"","hide_lock_details":false}""")
                    path == "/api/notifications" -> MockResponse().setBody("""{"items":[],"next_before":null,"unread":2}""")
                    path == "/api/announcements" ->
                        MockResponse().setBody("""[{"id":1,"title":"Christmas Rehearsal","body":"Arrive 15 min early","pinned":true,"by":"Admin","created_at":"2026-12-01 10:00:00"}]""")
                    path == "/api/areas" -> MockResponse().setBody("""[{"id":1,"name":"PJ Section 14","active":true}]""")
                    path == "/api/driver/profile" ->
                        MockResponse().setBody("""{"carpool_enabled":true,"spare_seats":3,"gate_wait_mins":5,"area_ids":[1],"vehicle":{"id":10,"model":"Perodua Alza","color":"Silver","plate":"WAA 1234","seats":7,"is_active":true},"vehicles":[{"id":10,"model":"Perodua Alza","color":"Silver","plate":"WAA 1234","seats":7,"is_active":true}],"active_vehicle_id":10}""")
                    path == "/api/driver/route" -> MockResponse().setBody("""{"route":null}""")
                    path == "/api/driver/requests" -> MockResponse().setBody("[$rideJson]")
                    path == "/api/driver/schedule" -> MockResponse().setBody("[]")
                    path == "/api/events" -> MockResponse().setBody(eventJson)
                    path == "/api/rides" -> MockResponse().setBody("[$rideJson]")
                    path == "/api/me/shares" -> MockResponse().setBody(shareJson)
                    path == "/api/reimbursements" -> MockResponse().setBody(reimbJson)
                    path == "/api/help" -> MockResponse().setBody("[]")
                    path == "/api/help/counts" -> MockResponse().setBody("""{"open":1,"answered":0,"closed":2}""")
                    path == "/api/help/guides" -> MockResponse().setBody(guideJson)
                    path == "/api/reports/monthly" -> MockResponse().setBody(reportJson)
                    path == "/api/admin/dashboard" -> MockResponse().setBody("""{"members":24,"pending_members":1,"pending_recovery":0,"open_invites":2,"no_driver":0,"pending_plan_drafts":0,"pending_ride_drafts":0}""")
                    path == "/api/admin/traffic/plans" -> MockResponse().setBody("""[{"id":5,"title":"Sunday Dispatch","starts_at":"2026-12-20 09:00:00","location":"Main Hall","ride_count":4,"unassigned_count":1,"pending_confirm_count":1,"visitor_count":0,"draft_count":0,"pending_draft_count":0,"returned_draft_count":0}]""")
                    path == "/api/admin/rides" -> MockResponse().setBody("""{"items":[],"total":0,"page":1,"page_size":50,"total_pages":1}""")
                    path == "/api/admin/ride-drafts" || path == "/api/admin/drivers" || path == "/api/driver/drivers" -> MockResponse().setBody("[]")
                    path == "/api/admin/live" -> MockResponse().setBody("""{"drivers":[]}""")
                    path == "/api/admin/users" -> MockResponse().setBody(usersJson)
                    path == "/api/admin/roles" -> MockResponse().setBody("""{"roles":[{"key":"driver","name":"","implicit":false,"assignable":true,"permissions":["drive.view"]}]}""")
                    path == "/api/groups" -> MockResponse().setBody("""[{"id":1,"name":"All","is_all":true,"is_visitor":false},{"id":2,"name":"Youth","is_all":false,"is_visitor":false,"member_count":12}]""")
                    path == "/api/admin/settings/system" ->
                        MockResponse().setBody("""{"audit_retention_days":365,"chat_retention_days":90,"max_live_drivers":10,"session_timeout_mins":15,"seasonal_theme":"normal"}""")
                    path == "/api/admin/settings/alerts" ->
                        MockResponse().setBody("""{"telegram_bot_configured":true,"telegram_bot_username":"GraceRideBot","alert_webhook_configured":false,"alert_webhook_secret_configured":false,"mobile_push_webhook_configured":false,"vapid_public_key":"BTestKey123","vapid_private_configured":true,"push_subscriptions_count":8,"mobile_push_subscriptions_count":4}""")
                    else -> MockResponse().setBody("[]")
                }
            }
        }
        if (signedIn) {
            runBlocking { container.auth.refresh() }
        }
    }

    private data class CaptureSlot(
        val key: Int,
        val fileName: String,
        val darkTheme: Boolean = false,
        val fontScale: Float = 1f,
        val waitFor: String? = null,
        val content: @Composable () -> Unit,
    )

    @Composable
    private fun FreshSlot(slotKey: Int, content: @Composable () -> Unit) {
        key(slotKey) {
            val owner = remember {
                object : ViewModelStoreOwner {
                    override val viewModelStore = ViewModelStore()
                }
            }
            DisposableEffect(owner) {
                onDispose { owner.viewModelStore.clear() }
            }
            CompositionLocalProvider(LocalViewModelStoreOwner provides owner) {
                content()
            }
        }
    }

    private fun saveCapture(fileName: String) {
        compose.waitForIdle()
        val bitmap = compose.runOnUiThread {
            val v = checkNotNull(hostView) { "Compose host view not attached" }
            val target = if (v.width > 0 && v.height > 0) v else v.rootView
            val w = target.width.coerceAtLeast(1)
            val h = target.height.coerceAtLeast(1)
            val bmp = Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888)
            target.draw(Canvas(bmp))
            bmp
        }
        val distinct = HashSet<Int>()
        for (sy in 0 until 16) {
            val y = (sy * bitmap.height) / 16
            for (sx in 0 until 16) {
                val x = (sx * bitmap.width) / 16
                distinct.add(bitmap.getPixel(x, y))
            }
        }
        assertTrue("Blank/uniform capture $fileName (${distinct.size} colors)", distinct.size >= 3)
        val file = File(outputDir(), fileName)
        FileOutputStream(file).use { out ->
            bitmap.compress(Bitmap.CompressFormat.PNG, 100, out)
        }
        bitmap.recycle()
        assertTrue("Empty capture $fileName", file.length() > 0L)
    }

    @Test
    fun captureAllAuditScreens() {
        val currentSlot = mutableStateOf<CaptureSlot?>(null)

        compose.setContent {
            hostView = LocalView.current
            val slot = currentSlot.value
            if (slot != null) {
                val baseDensity = LocalDensity.current
                val scaledDensity = Density(baseDensity.density, baseDensity.fontScale * slot.fontScale)
                CompositionLocalProvider(LocalDensity provides scaledDensity) {
                    GraceRideTheme(darkTheme = slot.darkTheme) {
                        FreshSlot(slot.key) {
                            slot.content()
                        }
                    }
                }
            }
        }

        fun runSlot(
            idx: Int,
            fileName: String,
            darkTheme: Boolean = false,
            fontScale: Float = 1f,
            waitFor: String? = null,
            animated: Boolean = false,
            content: @Composable () -> Unit,
        ) {
            if (animated) {
                compose.mainClock.autoAdvance = false
                try {
                    currentSlot.value = CaptureSlot(idx, fileName, darkTheme, fontScale, waitFor, content)
                    repeat(10) { compose.mainClock.advanceTimeBy(16L) }
                    if (waitFor != null) {
                        var found = false
                        repeat(60) {
                            if (compose.onAllNodesWithText(waitFor, substring = true).fetchSemanticsNodes().isNotEmpty()) {
                                found = true
                                return@repeat
                            }
                            compose.mainClock.advanceTimeBy(50L)
                        }
                        assertTrue("Timed out waiting for '$waitFor' on $fileName", found)
                    }
                    saveCapture(fileName)
                } finally {
                    compose.mainClock.autoAdvance = true
                }
            } else {
                currentSlot.value = CaptureSlot(idx, fileName, darkTheme, fontScale, waitFor, content)
                compose.waitForIdle()
                if (waitFor != null) {
                    compose.waitUntil(8_000L) {
                        compose.onAllNodesWithText(waitFor, substring = true).fetchSemanticsNodes().isNotEmpty()
                    }
                }
                saveCapture(fileName)
            }
        }

        // 1-2: Unauthenticated Login (Light & Dark)
        setupDispatcher(signedIn = false)
        val loginCta = res(R.string.login_passkey)
        runSlot(1, "01_login_light.png", darkTheme = false, waitFor = loginCta) {
            LoginScreen(container = container)
        }
        runSlot(2, "02_login_dark.png", darkTheme = true, waitFor = loginCta) {
            LoginScreen(container = container)
        }

        // 3-19: Signed-in Admin + Member + Driver views
        setupDispatcher(signedIn = true)

        runSlot(
            3, "03_home_light_compact.png",
            darkTheme = false,
            waitFor = "Audit Tester",
        ) {
            GraceRideAppRoot(container = container)
        }
        runSlot(
            4, "04_home_dark_compact.png",
            darkTheme = true,
            waitFor = "Audit Tester",
        ) {
            GraceRideAppRoot(container = container)
        }
        runSlot(
            6, "06_events_light_125x.png",
            darkTheme = false,
            fontScale = 1.25f,
            waitFor = "Youth Worship",
        ) {
            EventsScreen(container = container, nav = rememberNavController())
        }
        runSlot(7, "07_rides_light.png", darkTheme = false, waitFor = "Grace Hall") {
            RidesScreen(container = container, nav = rememberNavController())
        }
        runSlot(8, "08_drive_hub_dark.png", darkTheme = true, waitFor = res(R.string.drive_tab_requests)) {
            DriveHubScreen(container = container, nav = rememberNavController())
        }
        runSlot(9, "09_traffic_hub_light.png", darkTheme = false, waitFor = "Sunday Dispatch") {
            TrafficHubScreen(container = container, nav = rememberNavController())
        }
        runSlot(10, "10_costs_dark.png", darkTheme = true, waitFor = "Fuel Nov") {
            CostsScreen(container = container, nav = rememberNavController())
        }
        runSlot(
            11, "11_reimbursements_light_125x.png",
            darkTheme = false,
            fontScale = 1.25f,
            waitFor = "Grab Toll Receipt",
        ) {
            ReimbursementsScreen(container = container, nav = rememberNavController())
        }
        runSlot(12, "12_help_light.png", darkTheme = false, waitFor = "Pickup Gate Guide") {
            HelpScreen(container = container, nav = rememberNavController())
        }
        runSlot(13, "13_report_dark.png", darkTheme = true, waitFor = "120") {
            ReportScreen(container = container, nav = rememberNavController())
        }
        runSlot(14, "14_profile_light.png", darkTheme = false, waitFor = "Audit Tester") {
            ProfileScreen(container = container, nav = rememberNavController())
        }
        runSlot(15, "15_security_dark.png", darkTheme = true, waitFor = res(R.string.profile_biometric_title)) {
            SecuritySettingsScreen(container = container, nav = rememberNavController())
        }
        runSlot(
            16, "16_grokbot_studio_dark.png",
            darkTheme = true,
            waitFor = res(R.string.studio_title),
            animated = true,
        ) {
            GrokBotStudioScreen(
                container = container,
                nav = rememberNavController(),
                initialShape = "squircle",
                initialColor = "blue",
                initialFace = "smile",
            )
        }
        runSlot(17, "17_admin_console_light.png", darkTheme = false, waitFor = res(R.string.admin_console_title)) {
            AdminConsoleScreen(container = container, nav = rememberNavController())
        }
        runSlot(18, "18_admin_members_light.png", darkTheme = false, waitFor = "Pending Lee") {
            AdminMembersScreen(container = container, nav = rememberNavController())
        }
        runSlot(19, "19_admin_settings_dark.png", darkTheme = true, waitFor = res(R.string.settings_title)) {
            AdminSettingsScreen(container = container, nav = rememberNavController())
        }
    }

    @Test
    fun captureFoldableHome() {
        setupDispatcher(signedIn = true)
        compose.setContent {
            hostView = LocalView.current
            GraceRideTheme(darkTheme = false) {
                GraceRideAppRoot(container = container)
            }
        }
        compose.waitUntil(8_000L) {
            compose.onAllNodesWithText("Audit Tester", substring = true).fetchSemanticsNodes().isNotEmpty()
        }
        saveCapture("05_home_light_foldable.png")
    }
}
