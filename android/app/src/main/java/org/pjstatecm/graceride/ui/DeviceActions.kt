package org.pjstatecm.graceride.ui

import android.app.Activity
import android.content.ActivityNotFoundException
import android.content.Context
import android.content.Intent
import android.os.Build
import android.view.HapticFeedbackConstants
import android.view.View
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.window.DialogProperties
import androidx.compose.ui.window.SecureFlagPolicy

/** Launch the system share sheet for plain [text] (e.g. invite links). */
fun shareTextIntent(
    context: Context,
    text: String,
    subject: String? = null,
    chooserTitle: String? = null,
) {
    if (text.isBlank()) return
    val send = Intent(Intent.ACTION_SEND).apply {
        type = "text/plain"
        putExtra(Intent.EXTRA_TEXT, text)
        if (!subject.isNullOrBlank()) {
            putExtra(Intent.EXTRA_SUBJECT, subject)
        }
    }
    val chooser = Intent.createChooser(send, chooserTitle).apply {
        if (context !is Activity) {
            addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        }
    }
    try {
        context.startActivity(chooser)
    } catch (_: ActivityNotFoundException) {
    } catch (_: SecurityException) {
    }
}

private tailrec fun Context.findWindowActivity(): Activity? = when (this) {
    is Activity -> this
    is android.content.ContextWrapper -> baseContext?.findWindowActivity()
    else -> null
}

private object SecureWindowRegistry {
    private val counts = java.util.WeakHashMap<android.view.Window, Int>()

    @Synchronized
    fun acquire(window: android.view.Window) {
        val next = (counts[window] ?: 0) + 1
        counts[window] = next
        if (next == 1) {
            window.addFlags(android.view.WindowManager.LayoutParams.FLAG_SECURE)
        }
    }

    @Synchronized
    fun release(window: android.view.Window) {
        val prev = counts[window] ?: return
        val next = (prev - 1).coerceAtLeast(0)
        if (next == 0) {
            counts.remove(window)
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                window.clearFlags(android.view.WindowManager.LayoutParams.FLAG_SECURE)
            }
        } else {
            counts[window] = next
        }
    }
}

/**
 * Ref-counted `FLAG_SECURE` window guard for native screens accepting unlock or sign-in secrets.
 */
@Composable
fun SecureScreenEffect() {
    val context = LocalContext.current
    DisposableEffect(context) {
        val window = context.findWindowActivity()?.window
        if (window != null) {
            SecureWindowRegistry.acquire(window)
        }
        onDispose {
            if (window != null) {
                SecureWindowRegistry.release(window)
            }
        }
    }
}

/** [DialogProperties] enforcing `FLAG_SECURE` on dialog windows (including on API 33+). */
fun secureDialogProperties(
    dismissOnBackPress: Boolean = true,
    dismissOnClickOutside: Boolean = true,
    usePlatformDefaultWidth: Boolean = true,
    decorFitsSystemWindows: Boolean = true,
): DialogProperties = DialogProperties(
    dismissOnBackPress = dismissOnBackPress,
    dismissOnClickOutside = dismissOnClickOutside,
    securePolicy = SecureFlagPolicy.SecureOn,
    usePlatformDefaultWidth = usePlatformDefaultWidth,
    decorFitsSystemWindows = decorFitsSystemWindows,
)

/** Tactile feedback helpers for native auth gate interactions. */
object UiHaptics {
    fun tick(view: View) {
        view.performHapticFeedback(HapticFeedbackConstants.CLOCK_TICK)
    }

    fun confirm(view: View) {
        val code = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            HapticFeedbackConstants.CONFIRM
        } else {
            HapticFeedbackConstants.VIRTUAL_KEY
        }
        view.performHapticFeedback(code)
    }
}
