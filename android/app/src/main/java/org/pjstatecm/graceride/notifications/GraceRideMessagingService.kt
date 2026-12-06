package org.pjstatecm.graceride.notifications

import com.google.firebase.messaging.FirebaseMessagingService
import com.google.firebase.messaging.RemoteMessage
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import org.pjstatecm.graceride.GraceRideApp
import org.pjstatecm.graceride.data.api.NotificationItem
import org.pjstatecm.graceride.data.repo.AuthState

class GraceRideMessagingService : FirebaseMessagingService() {

    override fun onNewToken(token: String) {
        super.onNewToken(token)
        val container = (applicationContext as? GraceRideApp)?.container ?: return
        if (container.auth.state.value !is AuthState.SignedIn) {
            container.appScope.launch(Dispatchers.IO) {
                PushTokenRegistrar.savePendingToken(container.secureStore, token, "fcm")
            }
            return
        }
        container.appScope.launch(Dispatchers.IO) {
            PushTokenRegistrar.onNewToken(
                token = token,
                provider = "fcm",
                community = container.community,
                store = container.secureStore,
            )
        }
    }

    override fun onMessageReceived(message: RemoteMessage) {
        super.onMessageReceived(message)
        val container = (applicationContext as? GraceRideApp)?.container ?: return
        val data = message.data
        val title = data["title"]?.takeIf { it.isNotBlank() }
            ?: message.notification?.title?.takeIf { it.isNotBlank() }
            ?: return
        val body = data["body"] ?: message.notification?.body ?: ""
        val link = data["link"]?.takeIf { it.isNotBlank() } ?: "/notifications"
        val category = data["category"]?.takeIf { it.isNotBlank() } ?: "general"
        val priority = data["priority"]?.takeIf { it.isNotBlank() } ?: "normal"
        val id = data["delivery_id"]?.toLongOrNull()
            ?: (System.currentTimeMillis() and 0x7FFFFFFFL)
        val item = NotificationItem(
            id = id,
            title = title,
            body = body,
            link = link,
            category = category,
            eventType = data["event_type"] ?: "",
            priority = priority,
            read = false,
            createdAt = "",
        )
        val me = (container.auth.state.value as? AuthState.SignedIn)?.me ?: return
        if (!me.termsAccepted) return
        container.biometric.ensureLoaded()
        val bioLocked = container.biometric.requiresAppGate(me.id)
        if (bioLocked) return
        val prefs = RealtimeStreamClient.readCachedPrefs(container.secureStore)
        if (!RealtimeStreamClient.shouldSurfaceNotification(item, prefs)) return
        val hideDetails = prefs?.hideLockDetails == true ||
            container.secureStore.getString("notif_hide_lock_details") == "1"
        NotificationHelper.showNotification(
            context = applicationContext,
            item = item,
            lang = container.lang,
            hideLockDetails = hideDetails,
        )
    }
}
