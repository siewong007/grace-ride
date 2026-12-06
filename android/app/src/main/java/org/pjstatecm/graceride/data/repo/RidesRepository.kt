package org.pjstatecm.graceride.data.repo

import org.pjstatecm.graceride.data.api.ApiProvider
import org.pjstatecm.graceride.data.api.ApiService
import org.pjstatecm.graceride.data.api.AuthEventBus
import org.pjstatecm.graceride.data.api.DriverLocationReq
import org.pjstatecm.graceride.data.api.DriverRouteResp
import org.pjstatecm.graceride.data.api.LocationShareResp
import org.pjstatecm.graceride.data.api.PostMessageReq
import org.pjstatecm.graceride.data.api.PostMessageRes
import org.pjstatecm.graceride.data.api.ReadinessReq
import org.pjstatecm.graceride.data.api.Ride
import org.pjstatecm.graceride.data.api.apiCall

class RidesRepository(private val apiProvider: ApiProvider, private val bus: AuthEventBus) {
    private val api: ApiService get() = apiProvider.get()

    suspend fun upcoming(passive: Boolean = false): List<Ride> =
        apiCall(bus) { api.myRides("upcoming", passivePoll = if (passive) "1" else null) }

    suspend fun detail(id: Long): Ride = apiCall(bus) { api.ride(id) }

    suspend fun readiness(id: Long, status: String, notes: String? = null) =
        apiCall(bus) { api.readiness(id, ReadinessReq(status, notes)) }

    suspend fun arrivedGate(id: Long) = apiCall(bus) { api.arrivedGate(id) }

    suspend fun driverRoute(): DriverRouteResp = apiCall(bus) { api.driverRoute() }

    suspend fun postDriverLocation(lat: Double, lng: Double, heading: Double? = null): LocationShareResp =
        apiCall(bus) { api.postDriverLocation(DriverLocationReq(lat, lng, heading)) }

    suspend fun stopDriverLocation() = apiCall(bus) { api.stopDriverLocation() }

    suspend fun postMessage(id: Long, body: String): PostMessageRes =
        apiCall(bus) { api.postRideMessage(id, PostMessageReq(body)) }
}
