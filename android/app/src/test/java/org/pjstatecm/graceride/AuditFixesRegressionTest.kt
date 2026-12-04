package org.pjstatecm.graceride

import java.nio.charset.StandardCharsets
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.pjstatecm.graceride.data.api.AdminUserDto
import org.pjstatecm.graceride.data.api.Area
import org.pjstatecm.graceride.data.api.DraftVisitorEntryDto
import org.pjstatecm.graceride.data.api.FinanceReimbReviewDto
import org.pjstatecm.graceride.data.api.GroupDto
import org.pjstatecm.graceride.data.api.Me
import org.pjstatecm.graceride.data.api.PlanDriverDto
import org.pjstatecm.graceride.data.api.PlanLastMatchDto
import org.pjstatecm.graceride.data.api.PlanRideDto
import org.pjstatecm.graceride.data.api.PlanVehicleDto
import org.pjstatecm.graceride.data.api.PlanVisitorDto
import org.pjstatecm.graceride.data.api.ReimbursementDto
import org.pjstatecm.graceride.data.api.RideArea
import org.pjstatecm.graceride.data.api.UserRefDto
import org.pjstatecm.graceride.data.api.apiJson
import org.pjstatecm.graceride.domain.FareSheetCodec
import org.pjstatecm.graceride.domain.FareSheetLayout
import org.pjstatecm.graceride.domain.GroupTree
import org.pjstatecm.graceride.domain.MemberAdminRules
import org.pjstatecm.graceride.domain.Money
import org.pjstatecm.graceride.domain.PlanLogic
import org.pjstatecm.graceride.domain.XlsxSheetCell

class AuditFixesRegressionTest {

    @Test
    fun moneyPlainDecimalAndParseCentsHandleEdgeCases() {
        assertEquals("0.00", Money.plainDecimal(0L))
        assertEquals("0.05", Money.plainDecimal(5L))
        assertEquals("1.00", Money.plainDecimal(100L))
        assertEquals("12.50", Money.plainDecimal(1250L))
        assertEquals("-0.50", Money.plainDecimal(-50L))
        assertEquals("-92233720368547758.08", Money.plainDecimal(Long.MIN_VALUE))

        assertEquals(1250L, Money.parseCents("12.50"))
        assertEquals(1500L, Money.parseCents("RM 15"))
        assertEquals(120005L, Money.parseCents("RM1,200.05"))
        assertNull(Money.parseCents("-5"))
        assertNull(Money.parseCents(""))

        assertEquals(1250L, Money.parseCentsStrict("12.50"))
        assertEquals(1500L, Money.parseCentsStrict("RM 15"))
        assertEquals(120005L, Money.parseCentsStrict("RM1,200.05"))
        assertNull(Money.parseCentsStrict("-5"))
        assertNull(Money.parseCentsStrict("1e2"))
        assertNull(Money.parseCentsStrict("12.345"))
        assertNull(Money.parseCentsStrict(""))
        assertNull(Money.parseCentsStrict("500.01", maxCents = 50000L))
    }

    @Test
    fun planLogicVehicleCompatibleMultilingualAndCaseInsensitive() {
        val area = RideArea(id = 1L, name = "PJ")
        val basicDriver = PlanDriverDto(
            id = 10L,
            name = "Basic",
            vehicle = PlanVehicleDto(wheelchairOk = false, lowStep = false, childSeat = false),
        )
        val fullDriver = PlanDriverDto(
            id = 11L,
            name = "Equipped",
            vehicle = PlanVehicleDto(wheelchairOk = true, lowStep = true, childSeat = true),
        )

        val wcRide = PlanRideDto(id = 1L, passenger = UserRefDto(1L, "A"), area = area, assistance = "Kerusi Roda")
        val lowRide = PlanRideDto(id = 2L, passenger = UserRefDto(2L, "B"), area = area, assistance = "低踏步 / 行动不便")
        val childRide = PlanRideDto(id = 3L, passenger = UserRefDto(3L, "C"), area = area, assistance = "Stroller / 儿童座椅")

        assertFalse(PlanLogic.vehicleCompatible(wcRide, basicDriver))
        assertTrue(PlanLogic.vehicleCompatible(wcRide, fullDriver))
        assertFalse(PlanLogic.vehicleCompatible(lowRide, basicDriver))
        assertTrue(PlanLogic.vehicleCompatible(lowRide, fullDriver))
        assertFalse(PlanLogic.vehicleCompatible(childRide, basicDriver))
        assertTrue(PlanLogic.vehicleCompatible(childRide, fullDriver))
    }

    @Test
    fun planLogicApplyLastTimePrioritizesHigherTimesAndCountsVisitorLoad() {
        val area = RideArea(id = 1L, name = "SS2")
        val driver = PlanDriverDto(id = 20L, name = "Daniel", cap = 3L, areaIds = listOf(1L))
        val driversById = mapOf(driver.id to driver)

        val lowRepeat = PlanRideDto(
            id = 1L,
            passenger = UserRefDto(101L, "Low"),
            seats = 2L,
            area = area,
            last = PlanLastMatchDto(driverId = 20L, driverName = "Daniel", times = 1L),
        )
        val highRepeat = PlanRideDto(
            id = 2L,
            passenger = UserRefDto(102L, "High"),
            seats = 2L,
            area = area,
            last = PlanLastMatchDto(driverId = 20L, driverName = "Daniel", times = 6L),
        )
        val visitor = PlanVisitorDto(
            id = 99L,
            name = "Visitor",
            seats = 1L,
            leg = "outbound",
            driverId = 20L,
            driverName = "Daniel",
        )
        val effectiveVisitors = PlanLogic.mergeEffectiveVisitors(listOf(visitor), emptyList(), driversById)

        val (result, placed) = PlanLogic.applyLastTime(
            rides = listOf(lowRepeat, highRepeat),
            assign = mapOf(1L to null, 2L to null),
            driversById = driversById,
            effectiveVisitors = effectiveVisitors,
        )

        assertEquals(1, placed)
        assertEquals(20L, result[2L])
        assertNull(result[1L])
    }

    @Test
    fun planLogicApplyMirrorReturnHonorsExplicitNullAndMatchesSamePassengerWhenUnpaired() {
        val area = RideArea(id = 1L, name = "Bangsar")
        val driver = PlanDriverDto(id = 30L, name = "Grace", cap = 4L, areaIds = listOf(1L))
        val driversById = mapOf(driver.id to driver)

        val pairedOutCleared = PlanRideDto(
            id = 1L,
            passenger = UserRefDto(201L, "Alice"),
            area = area,
            leg = "outbound",
            driverId = 30L, // Stale server assignment
        )
        val pairedRet = PlanRideDto(
            id = 2L,
            passenger = UserRefDto(201L, "Alice"),
            area = area,
            leg = "return",
            pairedRideId = 1L,
        )
        val unpairedOut = PlanRideDto(
            id = 3L,
            passenger = UserRefDto(202L, "Bob"),
            area = area,
            leg = "outbound",
            driverId = 30L,
        )
        val unpairedRet = PlanRideDto(
            id = 4L,
            passenger = UserRefDto(202L, "Bob"),
            area = area,
            leg = "return",
            pairedRideId = null,
        )

        val (result, matched) = PlanLogic.applyMatchReturnDrivers(
            rides = listOf(pairedOutCleared, pairedRet, unpairedOut, unpairedRet),
            assign = mapOf(1L to null, 2L to null, 3L to 30L, 4L to null),
            driversById = driversById,
        )

        assertEquals(1, matched)
        assertNull(result[2L]) // Explicit null override on ride 1 prevented mirror
        assertEquals(30L, result[4L]) // Matched Bob's outbound ride despite null pairedRideId
    }

    @Test
    fun planLogicMergeEffectiveVisitorsBackfillsDriverNameFromMap() {
        val driver = PlanDriverDto(id = 55L, name = "Sam", cap = 4L)
        val driversById = mapOf(55L to driver)
        val live = PlanVisitorDto(id = 1L, name = "LiveV", driverId = 55L, driverName = null)
        val added = DraftVisitorEntryDto(tempId = "t1", op = "add", name = "DraftV", driverId = 55L, driverName = null)

        val merged = PlanLogic.mergeEffectiveVisitors(listOf(live), listOf(added), driversById)
        assertEquals(2, merged.size)
        assertEquals("Sam", merged[0].driverName)
        assertEquals("Sam", merged[1].driverName)
    }

    @Test
    fun fareSheetCodecRejectsSciNotationDecodesUtf16AndAbsoluteFormula() {
        val areas = listOf(Area(1L, "PJ"), Area(2L, "Subang"))

        val csv = "From,To,Amount\nPJ,Subang,15.50\nSubang,PJ,1e2\n"
        val utf16LeBom = byteArrayOf(0xFF.toByte(), 0xFE.toByte()) + csv.toByteArray(StandardCharsets.UTF_16LE)
        val utf16BeBom = byteArrayOf(0xFE.toByte(), 0xFF.toByte()) + csv.toByteArray(StandardCharsets.UTF_16BE)

        for (bomBytes in listOf(utf16LeBom, utf16BeBom)) {
            val res = FareSheetCodec.readFareBytes(bomBytes, "fares.csv", areas, emptyList())
            assertEquals(1, res.sheets.size)
            val sheet = res.sheets.first().parsed
            assertEquals(1, sheet.rows.size)
            assertEquals(1550L, sheet.rows.first().amountCents)
            assertTrue(sheet.issues.any { it.row == 3 })
        }

        // Matrix with symmetric formula using $ absolute cell references
        val grid = listOf(
            listOf(XlsxSheetCell(0, 0, "From \\ To"), XlsxSheetCell(0, 1, "PJ"), XlsxSheetCell(0, 2, "Subang")),
            listOf(XlsxSheetCell(1, 0, "PJ"), XlsxSheetCell(1, 1, ""), XlsxSheetCell(1, 2, "12.00")),
            listOf(
                XlsxSheetCell(2, 0, "Subang"),
                XlsxSheetCell(2, 1, "12.00", formula = "=IF(\$C\$2=\"\",\"\",\$C\$2)"),
                XlsxSheetCell(2, 2, ""),
            ),
        )
        val matrix = FareSheetCodec.parseFareGrid(grid, areas, emptyList())
        assertEquals(FareSheetLayout.MATRIX, matrix.layout)
        assertEquals(1, matrix.rows.size)
        assertEquals(1200L, matrix.rows.first().amountCents)
    }

    @Test
    fun financeReimbReviewDtoPrefersNestedByStatusAndFallsBackToFlatFields() {
        val nested = apiJson.decodeFromString<FinanceReimbReviewDto>(
            """{"by_status":{"pending":{"count":3,"amount_cents":4500}},"pending_count":9,"pending_cents":9999}""",
        )
        assertEquals(3L, nested.pendingCount)
        assertEquals(4500L, nested.pendingCents)

        val flat = apiJson.decodeFromString<FinanceReimbReviewDto>(
            """{"pending_count":5,"pending_cents":2500,"approved_count":2,"approved_cents":1000}""",
        )
        assertEquals(5L, flat.pendingCount)
        assertEquals(2500L, flat.pendingCents)
        assertEquals(2L, flat.approvedCount)
        assertEquals(1000L, flat.approvedCents)
    }

    @Test
    fun reimbursementNeedsMakerCheckerBlockEnforcesSeparationOfDuties() {
        val officer = Me(id = 10L, name = "Officer", email = "o@test")
        val base = ReimbursementDto(id = 1L, user = UserRefDto(20L, "Claimant"), amountCents = 1000L)

        assertTrue(base.needsMakerCheckerBlock(null))
        assertTrue(base.copy(user = UserRefDto(10L, "Officer")).needsMakerCheckerBlock(officer))
        assertTrue(base.copy(requestedBy = UserRefDto(10L, "Officer")).needsMakerCheckerBlock(officer))
        assertTrue(base.copy(reviewerId = 10L).needsMakerCheckerBlock(officer))
        assertFalse(
            base.copy(requestedBy = UserRefDto(21L, "Other"), reviewerId = 22L).needsMakerCheckerBlock(officer),
        )
    }

    @Test
    fun memberAdminRulesAndGroupTreeHandleExplicitIdsAndDescendants() {
        val groups = listOf(
            GroupDto(id = 1L, name = "All", isAll = true),
            GroupDto(id = 2L, name = "Visitors", isVisitor = true),
            GroupDto(id = 10L, name = "Youth", parentId = null),
            GroupDto(id = 11L, name = "Youth Connect", parentId = 10L),
            GroupDto(id = 12L, name = "College", parentId = 11L),
            GroupDto(id = 20L, name = "Adults", parentId = null),
        )

        val explicitUser = AdminUserDto(
            id = 5L,
            name = "Eve",
            groups = "Adults",
            groupIds = listOf(1L, 2L, 11L, 12L),
        )
        assertEquals(setOf(11L, 12L), MemberAdminRules.parseInitialGroupIds(explicitUser, groups))

        val legacyUser = AdminUserDto(id = 6L, name = "Dan", groups = "Youth、College", groupIds = null)
        assertEquals(setOf(10L, 12L), MemberAdminRules.parseInitialGroupIds(legacyUser, groups))

        assertEquals(setOf(10L, 11L, 12L), GroupTree.withDescendants(groups, 10L))
    }
}
