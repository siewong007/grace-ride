package org.pjstatecm.graceride

import android.app.Application
import android.os.StrictMode
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import androidx.lifecycle.ProcessLifecycleOwner
import kotlinx.coroutines.launch
import org.pjstatecm.graceride.di.AppContainer
import org.pjstatecm.graceride.notifications.BackgroundNotificationWorker
import org.pjstatecm.graceride.notifications.NotificationHelper
import org.pjstatecm.graceride.ui.shell.WebSessionCookieBridge
import java.io.File

class GraceRideApp : Application() {
    lateinit var container: AppContainer
        private set

    override fun onCreate() {
        super.onCreate()
        if (BuildConfig.DEBUG) {
            StrictMode.setThreadPolicy(
                StrictMode.ThreadPolicy.Builder()
                    .detectNetwork()
                    .penaltyLog()
                    .build(),
            )
        }
        container = AppContainer(this)
        NotificationHelper.ensureChannels(this, container.lang)
        container.appScope.launch { container.warmUpStorage() }
        container.realtimeStream.start()
        ProcessLifecycleOwner.get().lifecycle.addObserver(
            LifecycleEventObserver { _, event ->
                when (event) {
                    Lifecycle.Event.ON_START -> container.biometric.onAppForegrounded()
                    Lifecycle.Event.ON_STOP -> container.biometric.onAppBackgrounded()
                    else -> {}
                }
            },
        )
        // Purge any legacy disk image cache from pre-shell installs.
        container.appScope.launch {
            runCatching { File(cacheDir, "image_cache").deleteRecursively() }.getOrNull()
        }
        container.onSessionCleared = {
            WebSessionCookieBridge.clearWebViewSession()
            container.appScope.launch {
                runCatching { File(cacheDir, "image_cache").deleteRecursively() }.getOrNull()
                runCatching { container.okHttp.cache?.evictAll() }.getOrNull()
            }
            runCatching { BackgroundNotificationWorker.cancel(this) }.getOrNull()
        }
        container.onSessionLocked = {
            container.appScope.launch {
                runCatching { File(cacheDir, "image_cache").deleteRecursively() }.getOrNull()
                runCatching { container.okHttp.cache?.evictAll() }.getOrNull()
            }
        }
    }
}
