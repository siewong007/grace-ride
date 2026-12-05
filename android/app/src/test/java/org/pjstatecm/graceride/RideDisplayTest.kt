package org.pjstatecm.graceride

import org.junit.Assert.assertEquals
import org.junit.Test
import org.pjstatecm.graceride.data.api.Ride
import org.pjstatecm.graceride.data.api.RideArea
import org.pjstatecm.graceride.data.api.RideEvent
import org.pjstatecm.graceride.data.api.RidePassenger
import org.pjstatecm.graceride.data.api.RideProxy
import org.pjstatecm.graceride.domain.RideDisplay

class RideDisplayTest {

    private fun baseRide(
        leg: String = "outbound",
        areaName: String = "蒲种",
        pickupAddress: String? = "18 Jalan 14/28, Petaling Jaya",
        destination: String = "Grace Church Hall",
        eventTitle: String? = "Youth Fellowship",
        isProxy: Boolean = false,
        proxy: RideProxy? = null,
        passengerName: String = "陈法拉",
    ) = Ride(
        id = 101L,
        status = "requested",
        leg = leg,
        pickupAt = "2026-12-05 19:00:00",
        area = RideArea(id = 1L, name = areaName),
        pickupAddress = pickupAddress,
        destination = destination,
        event = eventTitle?.let { RideEvent(id = 9L, title = it) },
        isProxy = isProxy,
        proxy = proxy,
        passenger = RidePassenger(id = 2L, name = passengerName),
    )

    @Test fun outboundFormatsAreaAndDestination() {
        val ride = baseRide()
        assertEquals("蒲种 → Grace Church Hall", RideDisplay.routeHeadline(ride))
        assertEquals("蒲种 — 18 Jalan 14/28, Petaling Jaya", RideDisplay.pickupLabel(ride))
        assertEquals("Grace Church Hall", RideDisplay.destinationLabel(ride))
    }

    @Test fun returnUsesVenuePickupAndIncludesHomeAreaInDestination() {
        val ride = baseRide(
            leg = "return",
            areaName = "蒲种",
            pickupAddress = "Grace Church Hall",
            destination = "18 Jalan 14/28, Petaling Jaya",
        )
        assertEquals("Grace Church Hall → 18 Jalan 14/28, Petaling Jaya", RideDisplay.routeHeadline(ride))
        assertEquals("Grace Church Hall", RideDisplay.pickupLabel(ride))
        assertEquals("蒲种 — 18 Jalan 14/28, Petaling Jaya", RideDisplay.destinationLabel(ride))
    }

    @Test fun returnFallsBackToEventTitleWhenPickupAddressRedacted() {
        val ride = baseRide(
            leg = "return",
            areaName = "SS2",
            pickupAddress = null,
            destination = "SS2 Home",
            eventTitle = "Sunday Service",
        )
        assertEquals("Sunday Service → SS2 Home", RideDisplay.routeHeadline(ride))
        assertEquals("Sunday Service", RideDisplay.pickupLabel(ride))
        assertEquals("SS2 Home", RideDisplay.destinationLabel(ride))
    }

    @Test fun returnAvoidsIdenticalOriginAndDestinationWhenAreaDiffers() {
        val ride = baseRide(
            leg = "return",
            areaName = "Cheras",
            pickupAddress = "Grace Church",
            destination = "Grace Church",
        )
        assertEquals("Grace Church → Cheras", RideDisplay.routeHeadline(ride))
    }

    @Test fun proxyRiderDeduplicatesNestedBookerNames() {
        val nested = baseRide(
            isProxy = true,
            passengerName = "Visitor One (由 Scenario Elder 代订)",
            proxy = RideProxy(riderName = "Visitor One", bookerName = "Scenario Elder"),
        )
        assertEquals("Visitor One (Scenario Elder)", RideDisplay.riderDisplay(nested))
        assertEquals("Visitor One", RideDisplay.riderShortDisplay(nested))

        val alreadyIncluded = baseRide(
            isProxy = true,
            proxy = RideProxy(riderName = "Grandma Tan (Booked by Grace)", bookerName = "Grace"),
        )
        assertEquals("Grandma Tan (Booked by Grace)", RideDisplay.riderDisplay(alreadyIncluded))

        val sameBooker = baseRide(
            isProxy = true,
            proxy = RideProxy(riderName = "Grace", bookerName = "grace"),
        )
        assertEquals("Grace", RideDisplay.riderDisplay(sameBooker))
    }
}
