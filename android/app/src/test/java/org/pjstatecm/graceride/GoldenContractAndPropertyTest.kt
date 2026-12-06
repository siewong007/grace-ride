package org.pjstatecm.graceride

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.intOrNull
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.pjstatecm.graceride.data.api.Area
import org.pjstatecm.graceride.domain.KlTime
import org.pjstatecm.graceride.domain.Money
import org.pjstatecm.graceride.domain.inferAreaId
import org.pjstatecm.graceride.platform.CheckinParseResult
import org.pjstatecm.graceride.platform.parseCheckinInput
import org.pjstatecm.graceride.ui.NotifDestination
import org.pjstatecm.graceride.ui.NotifLinkRouter
import org.pjstatecm.graceride.ui.Routes
import java.io.File
import kotlin.random.Random

class GoldenContractAndPropertyTest {

    private fun readGolden(name: String): String {
        val candidates = listOf(
            File("../contracts/golden/$name"),
            File("contracts/golden/$name"),
            File("../../contracts/golden/$name"),
        )
        val file = candidates.firstOrNull { it.exists() }
            ?: error("Missing golden contract $name from cwd=${File(".").absolutePath}")
        return file.readText()
    }

    @Test
    fun golden_kltime_vectors_match_server_and_web() {
        val root = Json.parseToJsonElement(readGolden("kltime_vectors.json")).jsonObject
        val cases = root["kltime_parse_cases"]!!.jsonArray
        for (el in cases) {
            val obj = el.jsonObject
            val input = obj["input"]!!.jsonPrimitive.content
            val dt = KlTime.parse(input)
            assertNotNull("Expected KlTime.parse to succeed for $input", dt)
            dt!!
            assertEquals("year for $input", obj["year"]!!.jsonPrimitive.intOrNull, dt.year)
            assertEquals("month for $input", obj["month"]!!.jsonPrimitive.intOrNull, dt.monthValue)
            assertEquals("day for $input", obj["day"]!!.jsonPrimitive.intOrNull, dt.dayOfMonth)
            assertEquals("hour for $input", obj["hour"]!!.jsonPrimitive.intOrNull, dt.hour)
            assertEquals("minute for $input", obj["minute"]!!.jsonPrimitive.intOrNull, dt.minute)
        }
    }

    @Test
    fun golden_fare_and_equal_split_vectors_match() {
        val root = Json.parseToJsonElement(readGolden("fare_sheet_vectors.json")).jsonObject
        val splits = root["equal_split_cases"]!!.jsonArray
        for (el in splits) {
            val obj = el.jsonObject
            val total = obj["total"]!!.jsonPrimitive.content.toLong()
            val n = obj["n"]!!.jsonPrimitive.content.toInt()
            val expected = obj["expected"]!!.jsonArray.map { it.jsonPrimitive.content.toLong() }
            assertEquals("equalSplit($total, $n)", expected, Money.equalSplit(total, n))
        }

        val amounts = root["amount_cases"]!!.jsonArray
        for (el in amounts) {
            val obj = el.jsonObject
            val raw = obj["raw"]!!.jsonPrimitive.content
            val kind = obj["kind"]!!.jsonPrimitive.content
            val cents = obj["cents"]?.jsonPrimitive?.content?.toLongOrNull()
            when (kind) {
                "ok" -> assertEquals("parseCentsStrict($raw)", cents, Money.parseCentsStrict(raw, 50_000L))
                "invalid" -> assertNull("expected invalid for $raw", Money.parseCentsStrict(raw, 50_000L))
            }
        }
    }

    @Test
    fun property_money_equal_split_conservation_and_fairness() {
        val rng = Random(0xA11D_0001)
        repeat(250) {
            val total = rng.nextLong(-500_000L, 500_000L)
            val n = rng.nextInt(0, 40)
            val parts = Money.equalSplit(total, n)
            if (n <= 0 || total < 0L) {
                assertTrue(parts.isEmpty())
            } else {
                assertEquals(n, parts.size)
                assertEquals(total, parts.sum())
                val spread = (parts.maxOrNull() ?: 0L) - (parts.minOrNull() ?: 0L)
                assertTrue("unfair spread=$spread", spread <= 1L)
                assertTrue(parts.all { it >= 0L })
            }
        }
    }

    @Test
    fun property_notif_router_and_routes_block_traversal_and_external_hosts() {
        val evil = listOf(
            "//evil.example/steal",
            "https://evil.example/rides/1",
            "http://graceride.saliminn.my/rides/1",
            "javascript:alert(1)",
            "/\\evil.example",
            "/rides/1\nLocation:https://evil",
            "/api/admin/settings",
        )
        for (u in evil) {
            assertNull("sanitizeCleanPath must reject $u", Routes.sanitizeCleanPath(u))
            assertEquals("resolve must return None for $u", NotifDestination.None, NotifLinkRouter.resolve(u))
            if (!u.startsWith("/")) {
                assertNull("extractPathFromIntentUri must reject $u", NotifLinkRouter.extractPathFromIntentUri(u))
            }
        }
    }

    @Test
    fun property_area_matching_and_checkin_parsing_invariants() {
        val areas = listOf(
            Area(id = 1L, name = "SS2", active = true),
            Area(id = 2L, name = "SS20", active = true),
            Area(id = 3L, name = "InactiveTown", active = false),
        )
        assertEquals(2L, inferAreaId("15 Jalan SS20/1", areas))
        assertEquals(1L, inferAreaId("15 Jalan SS2/1", areas))
        assertNull(inferAreaId("15 Jalan InactiveTown", areas))

        assertEquals(CheckinParseResult.WrongEvent, parseCheckinInput("https://graceride.saliminn.my/events/99/checkin?code=ABC", 12L))
        assertEquals(CheckinParseResult.Invalid, parseCheckinInput("GRPASS:12:SECRET", 12L))
    }
}
