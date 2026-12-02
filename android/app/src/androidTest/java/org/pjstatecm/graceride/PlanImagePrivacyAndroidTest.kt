package org.pjstatecm.graceride

import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertFalse
import org.junit.Test
import org.junit.runner.RunWith
import org.pjstatecm.graceride.data.api.PlanDataDto
import org.pjstatecm.graceride.data.api.PlanDriverDto
import org.pjstatecm.graceride.data.api.PlanEventDto
import org.pjstatecm.graceride.data.api.PlanRideDto
import org.pjstatecm.graceride.data.api.PlanVehicleDto
import org.pjstatecm.graceride.data.api.PlanVisitorDto
import org.pjstatecm.graceride.data.api.RideArea
import org.pjstatecm.graceride.data.api.UserRefDto
import org.pjstatecm.graceride.domain.PlanLogic
import org.pjstatecm.graceride.ui.screens.traffic.PlanImageExporter

@RunWith(AndroidJUnit4::class)
class PlanImagePrivacyAndroidTest {
    @Test
    fun sharedPngChangesWithZoneButIsIdenticalAcrossPrivateDetails() = runBlocking {
        val context = InstrumentationRegistry.getInstrumentation().targetContext

        suspend fun export(alternate: Boolean, zone: String): ByteArray {
            val secret = if (alternate) "Second synthetic detail" else "First synthetic detail"
            val area = RideArea(1, zone)
            val member = PlanRideDto(
                id = 1, passenger = UserRefDto(1, if (alternate) "Mae Lay（Proxy Two）" else "May Lee (Proxy One)"),
                area = area, pickupAddress = secret, assistance = secret, notes = secret,
            )
            val visitor = PlanVisitorDto(
                id = 3, name = if (alternate) "Vince Xu" else "Vera Xia", phone = secret, notes = secret,
                pickupAddress = secret, area = area, driverId = 4, driverName = secret,
            )
            val plan = PlanDataDto(
                event = PlanEventDto(-5001, "Sunday service", "2026-10-04 09:00:00", secret),
                drivers = listOf(PlanDriverDto(
                    4, if (alternate) "Dave Lam" else "Don Lim", vehicle = PlanVehicleDto(model = secret, plate = secret),
                )),
                rides = listOf(
                    member,
                    member.copy(id = 2, passenger = UserRefDto(2, if (alternate) "Bill Xi" else "Beth Xu"), leg = "return"),
                ),
                visitors = listOf(
                    visitor,
                    visitor.copy(id = 5, name = if (alternate) "Jay Tao" else "Jill Tan", driverId = null, leg = "return"),
                ),
            )
            val uri = PlanImageExporter.exportAndCreateShareUri(
                context, plan, mapOf(1L to 4L, 2L to null), PlanLogic.mergeEffectiveVisitors(plan.visitors, emptyList()),
                "Outbound", "Return", "Unassigned",
            )
            return context.contentResolver.openInputStream(uri)!!.use { it.readBytes() }
        }

        val first = export(false, "North")
        assertArrayEquals(byteArrayOf(-119, 80, 78, 71, 13, 10, 26, 10), first.copyOf(8))
        assertFalse("Zone changes should be visible in the PNG", first.contentEquals(export(false, "South")))
        assertArrayEquals("Private details changed the shared PNG", first, export(true, "North"))
    }
}
