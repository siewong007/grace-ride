package org.pjstatecm.graceride.domain

import org.pjstatecm.graceride.data.api.Ride

/**
 * Pure presentation helpers for formatting ride routes, endpoints, and proxy
 * rider names consistently across member, driver, and staff surfaces.
 */
object RideDisplay {

    /** Returns the primary route summary (`origin → destination`) accounting for outbound vs return legs. */
    fun routeHeadline(ride: Ride): String {
        val area = ride.area.name.trim()
        val dest = ride.destination.trim()
        if (ride.leg == "return") {
            val origin = ride.pickupAddress?.trim()?.takeIf { it.isNotEmpty() }
                ?: ride.event?.title?.trim()?.takeIf { it.isNotEmpty() }
                ?: area
            val target = dest.ifEmpty { area }
            if (origin.equals(target, ignoreCase = true) &&
                area.isNotEmpty() &&
                !origin.equals(area, ignoreCase = true)
            ) {
                return "$origin → $area"
            }
            return if (origin.equals(target, ignoreCase = true)) origin else "$origin → $target"
        }
        return when {
            area.isEmpty() -> dest
            dest.isEmpty() -> area
            else -> "$area → $dest"
        }
    }

    /** Formats the pickup point for detail views without treating home area as the pickup for return legs. */
    fun pickupLabel(ride: Ride): String {
        val area = ride.area.name.trim()
        val addr = ride.pickupAddress?.trim().orEmpty()
        if (ride.leg == "return") {
            return addr.ifEmpty {
                ride.event?.title?.trim()?.takeIf { it.isNotEmpty() } ?: area
            }
        }
        return when {
            addr.isEmpty() -> area
            area.isEmpty() -> addr
            else -> "$area — $addr"
        }
    }

    /** Formats the destination point, prepending the rider's home area on return legs when missing. */
    fun destinationLabel(ride: Ride): String {
        val area = ride.area.name.trim()
        val dest = ride.destination.trim()
        if (ride.leg == "return" && area.isNotEmpty()) {
            return when {
                dest.isEmpty() -> area
                dest.contains(area, ignoreCase = true) -> dest
                else -> "$area — $dest"
            }
        }
        return dest.ifEmpty { area }
    }

    /** Formats the rider name with booker attribution for proxy bookings while deduplicating identical/nested names. */
    fun riderDisplay(ride: Ride): String {
        if (!ride.isProxy) return ride.passenger.name
        val rider = ride.proxy?.riderName?.trim()?.takeIf { it.isNotEmpty() }
            ?: return ride.passenger.name
        val booker = ride.proxy.bookerName.trim().takeIf {
            it.isNotEmpty() &&
                !it.equals(rider, ignoreCase = true) &&
                !rider.contains(it, ignoreCase = true)
        }
        return if (booker != null) "$rider ($booker)" else rider
    }

    /** Returns the rider's short display name without booker suffix (for timelines and compact claims). */
    fun riderShortDisplay(ride: Ride): String {
        if (!ride.isProxy) return ride.passenger.name
        return ride.proxy?.riderName?.trim()?.takeIf { it.isNotEmpty() } ?: ride.passenger.name
    }
}
