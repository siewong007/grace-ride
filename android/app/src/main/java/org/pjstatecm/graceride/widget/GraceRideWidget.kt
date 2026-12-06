package org.pjstatecm.graceride.widget

import android.appwidget.AppWidgetManager
import android.content.Context
import android.content.Intent
import androidx.core.content.edit
import androidx.compose.runtime.Composable
import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.glance.Button
import androidx.glance.ButtonDefaults
import androidx.glance.GlanceId
import androidx.glance.GlanceModifier
import androidx.glance.GlanceTheme
import androidx.glance.LocalSize
import androidx.glance.action.clickable
import androidx.glance.appwidget.GlanceAppWidget
import androidx.glance.appwidget.GlanceAppWidgetReceiver
import androidx.glance.appwidget.SizeMode
import androidx.glance.appwidget.action.actionSendBroadcast
import androidx.glance.appwidget.action.actionStartActivity
import androidx.glance.appwidget.cornerRadius
import androidx.glance.appwidget.provideContent
import androidx.glance.appwidget.updateAll
import androidx.glance.background
import androidx.glance.layout.Alignment
import androidx.glance.layout.Column
import androidx.glance.layout.Row
import androidx.glance.layout.Spacer
import androidx.glance.layout.fillMaxSize
import androidx.glance.layout.fillMaxWidth
import androidx.glance.layout.height
import androidx.glance.layout.padding
import androidx.glance.layout.width
import androidx.glance.text.FontWeight
import androidx.glance.text.Text
import androidx.glance.text.TextStyle
import kotlinx.coroutines.CancellationException
import kotlinx.serialization.Serializable
import org.pjstatecm.graceride.GraceRideApp
import org.pjstatecm.graceride.MainActivity
import org.pjstatecm.graceride.R
import org.pjstatecm.graceride.data.api.EventItem
import org.pjstatecm.graceride.data.api.Ride
import org.pjstatecm.graceride.data.api.apiJson
import org.pjstatecm.graceride.data.session.EncryptedPrefsStore
import org.pjstatecm.graceride.data.session.SecureStore
import org.pjstatecm.graceride.domain.KlTime
import org.pjstatecm.graceride.domain.RideStatus
import org.pjstatecm.graceride.notifications.NotificationHelper
import org.pjstatecm.graceride.notifications.ReadinessActionReceiver
import java.util.Locale

@Serializable
data class WidgetSummary(
    val signedIn: Boolean = false,
    val isRide: Boolean = false,
    val rideId: Long? = null,
    val eventId: Long? = null,
    val scheduledAt: String = "",
    val badge: String = "",
    val title: String = "",
    val subtitle: String = "",
    val showReadyButton: Boolean = false,
    val readiness: String? = null,
)

object WidgetSnapshotStore {
    private const val LEGACY_PREFS_NAME = "gr_widget_snapshot"
    private const val LEGACY_KEY_SUMMARY = "summary_v1"
    internal const val SECURE_KEY_SUMMARY = "widget_summary_v1"

    @Volatile
    private var fallbackStore: SecureStore? = null

    private fun resolvedStore(context: Context, store: SecureStore? = null): SecureStore {
        if (store != null) return store
        val appCtx = context.applicationContext
        (appCtx as? GraceRideApp)?.container?.secureStore?.let { return it }
        return fallbackStore ?: synchronized(this) {
            fallbackStore ?: EncryptedPrefsStore(appCtx).also { fallbackStore = it }
        }
    }

    private fun scrubLegacyPlaintext(context: Context) {
        runCatching {
            val prefs = context.getSharedPreferences(LEGACY_PREFS_NAME, Context.MODE_PRIVATE)
            if (prefs.contains(LEGACY_KEY_SUMMARY)) {
                prefs.edit(commit = true) { remove(LEGACY_KEY_SUMMARY) }
            }
        }
        runCatching { context.deleteSharedPreferences(LEGACY_PREFS_NAME) }
    }

    fun clearStore(store: SecureStore) {
        store.remove(SECURE_KEY_SUMMARY)
    }

    fun saveSummary(context: Context, summary: WidgetSummary, store: SecureStore? = null) {
        scrubLegacyPlaintext(context)
        val raw = apiJson.encodeToString(WidgetSummary.serializer(), summary)
        resolvedStore(context, store).putString(SECURE_KEY_SUMMARY, raw)
    }

    fun saveFromHome(
        context: Context,
        signedIn: Boolean,
        nextRide: Ride?,
        nextEvent: EventItem?,
        hideLockDetails: Boolean = false,
        store: SecureStore? = null,
        nextDrive: Ride? = null,
    ) {
        if (!signedIn) {
            clear(context, store)
            return
        }
        val lang = (context.applicationContext as? GraceRideApp)?.container?.lang
        val ctx = NotificationHelper.localizedContext(context, lang)
        val locale = when (lang) {
            "zh" -> Locale.SIMPLIFIED_CHINESE
            "en" -> Locale.ENGLISH
            else -> Locale.getDefault()
        }
        val chosenRide = nextRide ?: nextDrive
        val summary = when {
            chosenRide != null -> {
                val timeLabel = KlTime.display(chosenRide.pickupAt, locale)
                val isDriverOnly = nextRide == null
                val dest = if (hideLockDetails) {
                    ctx.getString(R.string.widget_next_ride)
                } else {
                    chosenRide.event?.title ?: chosenRide.destination.ifBlank { chosenRide.area.name }
                }
                WidgetSummary(
                    signedIn = true,
                    isRide = true,
                    rideId = chosenRide.id,
                    scheduledAt = chosenRide.pickupAt,
                    badge = ctx.getString(R.string.widget_next_ride),
                    title = dest,
                    subtitle = if (hideLockDetails) {
                        timeLabel
                    } else if (isDriverOnly) {
                        "$timeLabel · ${chosenRide.passenger.name} · ${chosenRide.statusLabel(ctx)}"
                    } else {
                        "$timeLabel · ${chosenRide.statusLabel(ctx)}"
                    },
                    showReadyButton = !hideLockDetails &&
                        !isDriverOnly &&
                        chosenRide.viewer.isPassenger &&
                        chosenRide.status == "confirmed" &&
                        chosenRide.readinessStatus != "ready",
                    readiness = chosenRide.readinessStatus,
                )
            }
            nextEvent != null -> {
                WidgetSummary(
                    signedIn = true,
                    isRide = false,
                    eventId = nextEvent.id,
                    scheduledAt = nextEvent.startsAt,
                    badge = ctx.getString(R.string.widget_next_event),
                    title = if (hideLockDetails) ctx.getString(R.string.widget_next_event) else nextEvent.title,
                    subtitle = if (hideLockDetails) {
                        KlTime.display(nextEvent.startsAt, locale)
                    } else {
                        "${KlTime.display(nextEvent.startsAt, locale)} · ${nextEvent.location}"
                    },
                )
            }
            else -> WidgetSummary(signedIn = true)
        }
        saveSummary(context, summary, store)
    }

    fun markReadyLocally(context: Context, rideId: Long, status: String, store: SecureStore? = null) {
        val cur = load(context, store)
        if (!cur.signedIn || cur.rideId != rideId) return
        val nextShowReady = if (status == "ready") false else cur.showReadyButton
        saveSummary(context, cur.copy(showReadyButton = nextShowReady, readiness = status), store)
    }

    fun freshForDisplay(summary: WidgetSummary): WidgetSummary {
        if (!summary.signedIn || summary.scheduledAt.isBlank()) return summary
        val dt = KlTime.parse(summary.scheduledAt) ?: return summary
        val now = KlTime.now()
        return when {
            summary.isRide && now.isAfter(dt.plusHours(6)) -> WidgetSummary(signedIn = true)
            summary.isRide && now.isAfter(dt.plusHours(3)) -> summary.copy(showReadyButton = false)
            !summary.isRide && now.isAfter(dt.plusHours(12)) -> WidgetSummary(signedIn = true)
            else -> summary
        }
    }

    fun load(context: Context, store: SecureStore? = null): WidgetSummary {
        scrubLegacyPlaintext(context)
        val raw = resolvedStore(context, store).getString(SECURE_KEY_SUMMARY)
            ?: return WidgetSummary(signedIn = false)
        return runCatching { apiJson.decodeFromString(WidgetSummary.serializer(), raw) }
            .getOrDefault(WidgetSummary(signedIn = false))
    }

    fun clear(context: Context, store: SecureStore? = null) {
        scrubLegacyPlaintext(context)
        resolvedStore(context, store).remove(SECURE_KEY_SUMMARY)
    }

    private fun Ride.statusLabel(ctx: Context): String =
        ctx.getString(RideStatus.labelRes(status))
}

class GraceRideWidget : GlanceAppWidget() {

    override val sizeMode: SizeMode = SizeMode.Responsive(
        setOf(
            DpSize(140.dp, 80.dp),
            DpSize(240.dp, 110.dp),
            DpSize(300.dp, 180.dp),
        ),
    )

    override suspend fun provideGlance(context: Context, id: GlanceId) {
        val rawSummary = WidgetSnapshotStore.freshForDisplay(WidgetSnapshotStore.load(context))
        val container = (context.applicationContext as? GraceRideApp)?.container
        val lang = container?.lang
        val ctx = NotificationHelper.localizedContext(context, lang)
        val hideLockDetails = runCatching {
            container?.secureStore?.getString("notif_hide_lock_details") == "1"
        }.getOrDefault(false)
        val summary = if (hideLockDetails && rawSummary.signedIn && rawSummary.title.isNotBlank()) {
            rawSummary.copy(
                badge = ctx.getString(if (rawSummary.isRide) R.string.widget_next_ride else R.string.widget_next_event),
                title = ctx.getString(if (rawSummary.isRide) R.string.widget_next_ride else R.string.widget_next_event),
                subtitle = "",
                showReadyButton = false,
            )
        } else {
            rawSummary
        }
        provideContent {
            GlanceTheme {
                WidgetContent(context, ctx, summary)
            }
        }
    }

    @Composable
    private fun WidgetContent(baseContext: Context, ctx: Context, summary: WidgetSummary) {
        val widgetSize = LocalSize.current
        val isCompact = widgetSize.height < 100.dp || widgetSize.width < 180.dp
        val openLink = when {
            !summary.signedIn -> null
            summary.rideId != null -> "/rides/${summary.rideId}"
            summary.eventId != null -> "/events/${summary.eventId}"
            else -> "/rides"
        }
        val launchIntent = Intent(baseContext, MainActivity::class.java).apply {
            flags = Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TOP
            if (openLink != null) {
                putExtra(NotificationHelper.EXTRA_NOTIF_LINK, openLink)
                putExtra(NotificationHelper.EXTRA_NOTIF_TOKEN, NotificationHelper.internalToken(baseContext))
            }
        }
        val colors = GlanceTheme.colors

        Column(
            modifier = GlanceModifier
                .fillMaxSize()
                .background(colors.surface)
                .cornerRadius(16.dp)
                .clickable(actionStartActivity(launchIntent))
                .padding(if (isCompact) 10.dp else 14.dp),
            verticalAlignment = Alignment.Vertical.CenterVertically,
        ) {
            if (!summary.signedIn) {
                Text(
                    text = ctx.getString(R.string.app_name),
                    style = TextStyle(color = colors.onSurface, fontSize = 15.sp, fontWeight = FontWeight.Bold),
                )
                Spacer(GlanceModifier.height(4.dp))
                Text(
                    text = ctx.getString(R.string.widget_signed_out),
                    style = TextStyle(color = colors.onSurfaceVariant, fontSize = 13.sp),
                )
            } else if (summary.title.isBlank()) {
                Text(
                    text = ctx.getString(R.string.widget_empty_title),
                    style = TextStyle(color = colors.onSurface, fontSize = 15.sp, fontWeight = FontWeight.Bold),
                )
                Spacer(GlanceModifier.height(4.dp))
                Text(
                    text = ctx.getString(R.string.widget_empty_sub),
                    style = TextStyle(color = colors.onSurfaceVariant, fontSize = 13.sp),
                )
            } else {
                if (!isCompact) {
                    Row(
                        modifier = GlanceModifier.fillMaxWidth(),
                        verticalAlignment = Alignment.Vertical.CenterVertically,
                    ) {
                        Text(
                            text = summary.badge.uppercase(),
                            style = TextStyle(color = colors.onPrimaryContainer, fontSize = 11.sp, fontWeight = FontWeight.Bold),
                            modifier = GlanceModifier
                                .background(colors.primaryContainer)
                                .cornerRadius(8.dp)
                                .padding(horizontal = 8.dp, vertical = 3.dp),
                        )
                        Spacer(GlanceModifier.width(8.dp))
                        Text(
                            text = ctx.getString(R.string.app_name),
                            style = TextStyle(color = colors.onSurfaceVariant, fontSize = 11.sp, fontWeight = FontWeight.Medium),
                        )
                    }
                    Spacer(GlanceModifier.height(6.dp))
                }
                Text(
                    text = summary.title,
                    style = TextStyle(
                        color = colors.onSurface,
                        fontSize = if (isCompact) 14.sp else 16.sp,
                        fontWeight = FontWeight.Bold,
                    ),
                    maxLines = 1,
                )
                if (summary.subtitle.isNotBlank()) {
                    Spacer(GlanceModifier.height(2.dp))
                    Text(
                        text = summary.subtitle,
                        style = TextStyle(color = colors.onSurfaceVariant, fontSize = if (isCompact) 12.sp else 13.sp),
                        maxLines = if (isCompact) 1 else 2,
                    )
                }
                if (!isCompact && summary.readiness == "ready") {
                    Spacer(GlanceModifier.height(8.dp))
                    Text(
                        text = ctx.getString(R.string.widget_ready_done),
                        style = TextStyle(color = colors.onSecondaryContainer, fontSize = 12.sp, fontWeight = FontWeight.Bold),
                        modifier = GlanceModifier
                            .background(colors.secondaryContainer)
                            .cornerRadius(10.dp)
                            .padding(horizontal = 12.dp, vertical = 6.dp),
                    )
                } else if (summary.showReadyButton && summary.rideId != null) {
                    Spacer(GlanceModifier.height(8.dp))
                    val readyIntent = ReadinessActionReceiver.createIntent(
                        context = baseContext,
                        rideId = summary.rideId,
                        status = "ready",
                        notifId = 0,
                    )
                    Button(
                        text = ctx.getString(R.string.widget_action_ready),
                        onClick = actionSendBroadcast(readyIntent),
                        colors = ButtonDefaults.buttonColors(
                            backgroundColor = colors.primary,
                            contentColor = colors.onPrimary,
                        ),
                        modifier = GlanceModifier.height(44.dp),
                    )
                }
            }
        }
    }
}

class GraceRideWidgetReceiver : GlanceAppWidgetReceiver() {
    override val glanceAppWidget: GlanceAppWidget = GraceRideWidget()

    override fun onUpdate(context: Context, appWidgetManager: AppWidgetManager, appWidgetIds: IntArray) {
        super.onUpdate(context, appWidgetManager, appWidgetIds)
    }
}

suspend fun refreshGraceRideWidget(context: Context) {
    try {
        GraceRideWidget().updateAll(context)
    } catch (ce: CancellationException) {
        throw ce
    } catch (_: Exception) {
    }
}
