package org.pjstatecm.graceride.data.repo

import org.pjstatecm.graceride.data.api.ApiProvider
import org.pjstatecm.graceride.data.api.ApiService
import org.pjstatecm.graceride.data.api.AuthEventBus
import org.pjstatecm.graceride.data.api.MobilePushTokenDel
import org.pjstatecm.graceride.data.api.MobilePushTokenReq
import org.pjstatecm.graceride.data.api.NotificationActionResp
import org.pjstatecm.graceride.data.api.NotificationPageDto
import org.pjstatecm.graceride.data.api.NotificationPrefsDto
import org.pjstatecm.graceride.data.api.ReadAllReq
import org.pjstatecm.graceride.data.api.ReadPathReq
import org.pjstatecm.graceride.data.api.ReadPathResp
import org.pjstatecm.graceride.data.api.apiCall

class CommunityRepository(private val apiProvider: ApiProvider, private val bus: AuthEventBus) {
    private val api: ApiService get() = apiProvider.get()

    suspend fun notificationsPage(
        before: Long? = null,
        limit: Int = 30,
        unreadOnly: Boolean? = null,
        category: String? = null,
        passive: Boolean = false,
    ): NotificationPageDto = apiCall(bus) {
        api.notificationsPage(
            before = before,
            limit = limit,
            unreadOnly = unreadOnly,
            category = category?.takeIf { it.isNotBlank() },
            passivePoll = if (passive) "1" else null,
        )
    }

    suspend fun readAll(category: String? = null): NotificationActionResp =
        apiCall(bus) { api.readAllNotifications(ReadAllReq(category = category?.takeIf { it.isNotBlank() })) }

    suspend fun readOne(id: Long): NotificationActionResp = apiCall(bus) { api.readNotification(id) }

    suspend fun notificationPrefs(passive: Boolean = false): NotificationPrefsDto =
        apiCall(bus) { api.notificationPrefs(passivePoll = if (passive) "1" else null) }

    suspend fun registerMobileToken(req: MobilePushTokenReq) =
        apiCall(bus) { api.registerMobileToken(req) }

    suspend fun unregisterMobileToken(token: String) =
        apiCall(bus) { api.unregisterMobileToken(MobilePushTokenDel(token)) }

    suspend fun readPath(path: String): ReadPathResp =
        apiCall(bus) { api.readPath(ReadPathReq(path)) }
}
