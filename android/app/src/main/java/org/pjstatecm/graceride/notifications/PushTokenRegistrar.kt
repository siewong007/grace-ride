package org.pjstatecm.graceride.notifications

import android.content.Context
import android.os.Build
import com.google.firebase.FirebaseApp
import com.google.firebase.messaging.FirebaseMessaging
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.suspendCancellableCoroutine
import kotlinx.coroutines.withContext
import org.pjstatecm.graceride.data.api.MobilePushTokenReq
import org.pjstatecm.graceride.data.repo.AuthState
import org.pjstatecm.graceride.data.repo.CommunityRepository
import org.pjstatecm.graceride.data.session.SecureStore
import kotlin.coroutines.resume

/**
 * Registers the Android device's FCM (or UnifiedPush distributor fallback) token with the
 * Grace Ride backend whenever `google-services.json` is configured or a UnifiedPush endpoint
 * is supplied, and exposes the stored token for logout cleanup.
 */
object PushTokenRegistrar {
    const val KEY_TOKEN = "mobile_push_token"
    const val KEY_PROVIDER = "mobile_push_provider"

    fun currentToken(store: SecureStore?): String? =
        store?.getString(KEY_TOKEN)?.trim()?.takeIf { it.isNotEmpty() }

    fun clearStoredToken(store: SecureStore?) {
        store?.remove(KEY_TOKEN)
        store?.remove(KEY_PROVIDER)
    }

    private fun deviceLabel(): String = listOfNotNull(
        Build.MANUFACTURER?.takeIf { it.isNotBlank() },
        Build.MODEL?.takeIf { it.isNotBlank() },
    ).joinToString(" ").ifBlank { "Android" }.take(60)

    fun isFirebaseConfigured(context: Context): Boolean = runCatching {
        val appCtx = context.applicationContext
        FirebaseApp.getApps(appCtx).isNotEmpty() || FirebaseApp.initializeApp(appCtx) != null
    }.getOrDefault(false)

    private suspend fun fetchFcmToken(): String? = suspendCancellableCoroutine { cont ->
        runCatching {
            FirebaseMessaging.getInstance().token
                .addOnSuccessListener { token ->
                    if (cont.isActive) cont.resume(token?.trim()?.takeIf { it.isNotEmpty() })
                }
                .addOnFailureListener {
                    if (cont.isActive) cont.resume(null)
                }
        }.onFailure {
            if (cont.isActive) cont.resume(null)
        }
    }

    fun savePendingToken(store: SecureStore?, token: String, provider: String = "fcm") {
        val clean = token.trim()
        if (clean.isEmpty() || store == null) return
        store.putString(KEY_TOKEN, clean)
        store.putString(KEY_PROVIDER, provider)
    }

    suspend fun syncIfAuthenticated(
        context: Context,
        community: CommunityRepository,
        store: SecureStore?,
        authState: AuthState,
    ) {
        if (authState !is AuthState.SignedIn) return
        val pendingToken = withContext(Dispatchers.IO) { currentToken(store) }
        val pendingProvider = withContext(Dispatchers.IO) {
            store?.getString(KEY_PROVIDER)?.trim()?.takeIf { it.isNotEmpty() } ?: "fcm"
        }
        val fcmToken = if (isFirebaseConfigured(context)) fetchFcmToken() else null
        val tokenToSync = fcmToken ?: pendingToken ?: return
        val providerToSync = if (fcmToken != null) "fcm" else pendingProvider
        onNewToken(token = tokenToSync, provider = providerToSync, community = community, store = store)
    }

    suspend fun registerUnifiedPushEndpoint(
        endpoint: String,
        community: CommunityRepository,
        store: SecureStore?,
    ) {
        val clean = endpoint.trim()
        if (clean.isEmpty()) return
        onNewToken(token = clean, provider = "unifiedpush", community = community, store = store)
    }

    suspend fun onNewToken(
        token: String,
        provider: String = "fcm",
        community: CommunityRepository,
        store: SecureStore?,
    ) {
        val clean = token.trim()
        if (clean.isEmpty()) return
        val prev = withContext(Dispatchers.IO) { store?.getString(KEY_TOKEN) }
        val prevProv = withContext(Dispatchers.IO) { store?.getString(KEY_PROVIDER) }
        withContext(Dispatchers.IO) {
            store?.putString(KEY_TOKEN, clean)
            store?.putString(KEY_PROVIDER, provider)
        }
        runCatching {
            if (prev != null && prev != clean && !prev.isBlank()) {
                runCatching { community.unregisterMobileToken(prev) }
            }
            community.registerMobileToken(
                MobilePushTokenReq(
                    platform = "android",
                    provider = provider,
                    token = clean,
                    device_label = deviceLabel(),
                ),
            )
        }
    }
}
