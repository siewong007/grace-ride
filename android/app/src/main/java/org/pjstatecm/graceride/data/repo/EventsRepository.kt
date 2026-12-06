package org.pjstatecm.graceride.data.repo

import org.pjstatecm.graceride.data.api.ApiProvider
import org.pjstatecm.graceride.data.api.ApiService
import org.pjstatecm.graceride.data.api.AuthEventBus
import org.pjstatecm.graceride.data.api.EventItem
import org.pjstatecm.graceride.data.api.apiCall

class EventsRepository(private val apiProvider: ApiProvider, private val bus: AuthEventBus) {
    private val api: ApiService get() = apiProvider.get()

    suspend fun upcoming(passive: Boolean = false): List<EventItem> =
        apiCall(bus) { api.events("upcoming", passivePoll = if (passive) "1" else null) }
}
