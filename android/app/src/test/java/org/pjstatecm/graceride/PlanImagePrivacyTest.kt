package org.pjstatecm.graceride

import org.junit.Assert.assertEquals
import org.junit.Test
import org.pjstatecm.graceride.data.api.PlanDataDto
import org.pjstatecm.graceride.data.api.PlanDriverDto
import org.pjstatecm.graceride.data.api.PlanEventDto
import org.pjstatecm.graceride.data.api.PlanRideDto
import org.pjstatecm.graceride.data.api.PlanVehicleDto
import org.pjstatecm.graceride.data.api.PlanVisitorDto
import org.pjstatecm.graceride.data.api.RideArea
import org.pjstatecm.graceride.data.api.UserRefDto
import org.pjstatecm.graceride.domain.KlTime
import org.pjstatecm.graceride.domain.PlanLogic
import org.pjstatecm.graceride.ui.screens.traffic.PlanImageExporter

class PlanImagePrivacyTest {
    @Test
    fun boardShowsNumberedCarsAndUnicodeInitialsForAssignedAndUnassignedPeople() {
        val area = RideArea(1, "PJ")
        val member = PlanRideDto(
            id = 1, passenger = UserRefDto(11, " #élise\u00a0Öztürk  𠮷野 Fourth (Private Booker)"),
            seats = 2, area = area, pickupAddress = "private lane", assistance = "private help", notes = "private note",
        )
        val guest = PlanVisitorDto(
            id = 3, name = "王明（Private Booker）", phone = "private phone", pickupAddress = "private address",
            notes = "private note", area = area, driverId = 20, driverName = "private driver", leg = "return",
        )
        val plan = PlanDataDto(
            event = PlanEventDto(88, "Retreat", "2026-10-04 09:00:00", "private venue"),
            drivers = listOf(
                PlanDriverDto(10, "Standby Driver"),
                PlanDriverDto(20, "三田 Jo（Private Booker）", vehicle = PlanVehicleDto("private model", "private plate")),
            ),
            rides = listOf(
                member,
                member.copy(id = 2, passenger = UserRefDto(12, "(Booker Only)"), leg = "return", driverId = 20),
            ),
            visitors = listOf(guest, guest.copy(id = 4, name = "#2nd Mary", driverId = 9999, leg = "outbound")),
        )
        val visitors = PlanLogic.mergeEffectiveVisitors(plan.visitors, emptyList())
        val board = PlanImageExporter.shareablePlan(
            plan, mapOf(1L to 20L, 2L to null), visitors + visitors.first().copy(draftOp = "delete"),
            "Outbound", "Return", "Unassigned",
        ) { number -> "Car $number" }

        assertEquals("Retreat", board.title)
        assertEquals(KlTime.display("2026-10-04 09:00:00"), board.date)
        assertEquals(listOf("Car 2 · 三.J.", "Unassigned"), board.groups.map { it.header })
        assertEquals(listOf("[Outbound] É.Ö.𠮷. (2) · PJ", "[Return] 王. (1) · PJ"), board.groups[0].rows)
        assertEquals(listOf("[Return] – (2) · PJ", "[Outbound] 2.M. (1) · PJ"), board.groups[1].rows)
    }

    @Test
    fun returnWhiteboardFiltersToReturnLegAndRedactsPrivateFields() {
        val area = RideArea(1, "Cheras")
        val plan = PlanDataDto(
            event = PlanEventDto(88, "Retreat", "2026-10-04 09:00:00", "private venue"),
            drivers = listOf(
                PlanDriverDto(20, "Tan Mei Ling", vehicle = PlanVehicleDto("Vios", "WXX1234")),
            ),
            rides = listOf(
                PlanRideDto(
                    id = 1,
                    passenger = UserRefDto(11, "Alice Tan"),
                    seats = 1,
                    area = area,
                    pickupAddress = "No 9 Secret Road",
                    leg = "outbound",
                    driverId = 20,
                ),
                PlanRideDto(
                    id = 2,
                    passenger = UserRefDto(12, "Bob Lim (Booker)"),
                    seats = 2,
                    area = area,
                    pickupAddress = "No 88 Secret Lane",
                    leg = "return",
                    pairedRideId = 1,
                    driverId = 20,
                ),
            ),
            visitors = listOf(
                PlanVisitorDto(
                    id = 5,
                    name = "Guest Grace",
                    phone = "012-9998888",
                    pickupAddress = "Secret Home",
                    area = area,
                    seats = 1,
                    leg = "return",
                    driverId = 20,
                ),
            ),
        )
        val rows = PlanLogic.returnWhiteboardRows(plan, mapOf(2L to 20L)) { "Car $it" }
        val text = PlanLogic.formatWhiteboardText("Return Whiteboard", plan.event.title, rows, "Confirm", "Unassigned")
        assertEquals(2, rows.size)
        assertEquals("B.L.", rows[0].rider)
        assertEquals("Cheras", rows[0].zone)
        assertEquals("Car 1 · T.M.L.", rows[0].car)
        org.junit.Assert.assertFalse(text.contains("Secret"))
        org.junit.Assert.assertFalse(text.contains("012-9998888"))
        org.junit.Assert.assertFalse(text.contains("WXX1234"))
    }
}
