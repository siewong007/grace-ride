package org.pjstatecm.graceride

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.pjstatecm.graceride.data.api.Area
import org.pjstatecm.graceride.data.session.InMemoryStore
import org.pjstatecm.graceride.di.AppContainer
import org.pjstatecm.graceride.domain.KlTime
import org.pjstatecm.graceride.domain.Money
import org.pjstatecm.graceride.domain.RideStatus
import org.pjstatecm.graceride.domain.RideStatusKind
import org.pjstatecm.graceride.domain.inferAreaId
import org.pjstatecm.graceride.platform.CheckinParseResult
import org.pjstatecm.graceride.platform.parseCheckinInput
import org.pjstatecm.graceride.platform.parseMemberPassInput
import org.pjstatecm.graceride.ui.Routes
import org.pjstatecm.graceride.ui.theme.ThemeMode
import java.time.LocalDate
import java.util.Locale

class MoneyTest {
    @Test fun zero() = assertEquals("RM 0.00", Money.rm(0))
    @Test fun senOnly() = assertEquals("RM 0.05", Money.rm(5))
    @Test fun ringgitAndSen() = assertEquals("RM 12.34", Money.rm(1234))
    @Test fun thousandsGrouped() = assertEquals("RM 1,000.00", Money.rm(100000))
    @Test fun negative() = assertEquals("-RM 3.50", Money.rm(-350))
    @Test fun largeAmount() = assertEquals("RM 12,345.67", Money.rm(1234567))
}

class KlTimeTest {
    @Test fun parsesFullStamp() {
        val dt = KlTime.parse("2026-11-21 09:30:00")
        assertEquals(2026, dt?.year)
        assertEquals(9, dt?.hour)
        assertEquals(30, dt?.minute)
    }

    @Test fun parsesMinutePrecision() {
        val dt = KlTime.parse("2026-11-21 09:30")
        assertEquals(30, dt?.minute)
    }

    @Test fun parsesDateOnly() {
        val dt = KlTime.parse("2026-11-21")
        assertEquals(0, dt?.hour)
    }

    @Test fun parsesIsoTSeparator() {
        val dt = KlTime.parse("2026-11-22T07:00")
        assertEquals(7, dt?.hour)
        assertEquals("Sun, 22 Nov · 07:00", KlTime.display("2026-11-22T07:00"))
    }

    @Test fun rejectsGarbage() {
        assertEquals(null, KlTime.parse("not a date"))
        assertEquals(null, KlTime.parse(""))
    }

    @Test fun apiStampFormat() {
        assertEquals("2026-11-21 09:05", KlTime.apiStamp(LocalDate.of(2026, 11, 21), 9, 5))
    }

    @Test fun displayFallsBackToRawText() {
        assertEquals("whenever", KlTime.display("whenever"))
    }

    @Test fun displayReflectsLocaleChangesWithoutStaleFormatter() {
        val prev = Locale.getDefault()
        try {
            Locale.setDefault(Locale.US)
            val en = KlTime.display("2026-11-22 07:00:00")
            assertEquals("Sun, 22 Nov · 07:00", en)

            Locale.setDefault(Locale.SIMPLIFIED_CHINESE)
            val zh = KlTime.display("2026-11-22 07:00:00")
            assertNotEquals(en, zh)
            assertEquals("07:00", KlTime.time("2026-11-22 07:00:00"))
            assertEquals("2026-11-22", KlTime.date("2026-11-22 07:00:00"))
        } finally {
            Locale.setDefault(prev)
        }
    }

    @Test fun klTimeParsesOffsetsAndFormatsChineseLocale() {
        val fromOffset = KlTime.parse("2026-11-22T09:30:00+08:00")
        assertEquals(9, fromOffset?.hour)
        assertEquals(30, fromOffset?.minute)

        val fromUtc = KlTime.parse("2026-11-22T01:30:00Z")
        assertEquals(9, fromUtc?.hour)
        assertEquals(30, fromUtc?.minute)

        val prev = Locale.getDefault()
        try {
            Locale.setDefault(Locale.SIMPLIFIED_CHINESE)
            val disp = KlTime.display("2026-11-22 09:30:00")
            assertTrue("Expected Chinese date in '$disp'", disp.contains("11月22日"))
            assertEquals("11月22日", KlTime.dayMonthShort("2026-11-22 09:30:00"))
        } finally {
            Locale.setDefault(prev)
        }
    }
}

class AreaMatchAndRoutesTest {
    private val areas = listOf(
        Area(id = 1, name = "PJ", active = true),
        Area(id = 2, name = "PJ State", active = true),
        Area(id = 3, name = "八达灵再也", active = true),
        Area(id = 4, name = "Inactive Area", active = false),
    )

    @Test fun inferAreaRespectsAsciiWordBoundariesAndLongestMatch() {
        assertNull(inferAreaId("12 Jalan PJ2", areas))
        assertEquals(1L, inferAreaId("PJ2 block B, PJ", areas))
        assertEquals(2L, inferAreaId("Jalan Yong Shook Lin, PJ State", areas))
        assertNull(inferAreaId("Inactive Area", areas))
        assertEquals(3L, inferAreaId("雪兰莪八达灵再也新市镇", areas))
    }

    @Test fun routesIdentifyPublicPathsAndSanitizeTraversal() {
        assertTrue(Routes.isPublicPath("/invite/abc"))
        assertTrue(Routes.isPublicPath("/visit/xyz"))
        assertTrue(Routes.isPublicPath("/care/tok"))
        assertTrue(Routes.isPublicPath("/reset-passkey#tok"))
        assertFalse(Routes.isPublicPath("/rides/10"))
        assertFalse(Routes.isPublicPath("/admin"))
        assertNull(Routes.sanitizeCleanPath("//evil.example/invite/abc"))
        assertNull(Routes.sanitizeCleanPath("/api/auth/me"))
        assertNull(Routes.sanitizeCleanPath("/rides/../admin"))
    }
}

class RideStatusAndPlatformTest {
    @Test fun activeAndPendingStatuses() {
        assertEquals(RideStatusKind.ACTIVE, RideStatus.kind("confirmed"))
        assertEquals(RideStatusKind.ACTIVE, RideStatus.kind("in_progress"))
        listOf("pending_driver", "pending_passenger", "pending_approval", "pending_driver_confirm").forEach {
            assertEquals(RideStatusKind.PENDING, RideStatus.kind(it))
        }
        assertEquals(RideStatusKind.DONE, RideStatus.kind("completed"))
        assertEquals(RideStatusKind.CANCELLED, RideStatus.kind("cancelled"))
    }

    @Test fun themeModePersistsAndValidates() {
        assertEquals(ThemeMode.SYSTEM, ThemeMode.fromKey(null))
        assertEquals(ThemeMode.LIGHT, ThemeMode.fromKey("light"))
        assertEquals(ThemeMode.DARK, ThemeMode.fromKey("dark"))
        val store = InMemoryStore()
        val container = AppContainer(null, store)
        container.setThemeMode("dark")
        assertEquals("dark", container.themeMode.value)
        container.setThemeMode("unknown")
        assertEquals("system", container.themeMode.value)
    }

    @Test fun qrCheckinAndMemberPassParsersValidateEventScope() {
        assertEquals(CheckinParseResult.Code("ABC123"), parseCheckinInput("ABC123", 42L))
        assertEquals(
            CheckinParseResult.Code("ABC123"),
            parseCheckinInput("https://graceride.app/events/42/checkin?code=ABC123#qr", 42L),
        )
        assertEquals(
            CheckinParseResult.WrongEvent,
            parseCheckinInput("/events/99/checkin?code=ABC123", 42L),
        )
        assertEquals(CheckinParseResult.Code("XYZ"), parseMemberPassInput("GRPASS:42:XYZ", 42L))
        assertEquals(CheckinParseResult.WrongEvent, parseMemberPassInput("GRPASS:99:XYZ", 42L))
        assertEquals(CheckinParseResult.Invalid, parseMemberPassInput("   ", 42L))
    }
}
