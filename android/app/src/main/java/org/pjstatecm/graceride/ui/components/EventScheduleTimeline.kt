package org.pjstatecm.graceride.ui.components

import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.ChevronRight
import androidx.compose.material.icons.outlined.DirectionsCar
import androidx.compose.material.icons.outlined.Event
import androidx.compose.material.icons.outlined.HowToReg
import androidx.compose.material.icons.outlined.QrCode2
import androidx.compose.material.icons.outlined.Repeat
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import org.pjstatecm.graceride.domain.RideStatusKind
import org.pjstatecm.graceride.ui.UiHaptics
import org.pjstatecm.graceride.ui.theme.Spacing
import org.pjstatecm.graceride.ui.theme.tabular

enum class TimelineKind { SIGNUP, RIDE, RETURN, DRIVE, EVENT, CHECKIN }

enum class TimelineState { ACTIVE, UPCOMING, DONE }

data class TimelineBadge(
    val text: String,
    val kind: RideStatusKind,
)

data class TimelineNode(
    val id: String,
    val timeLabel: String,
    val title: String,
    val subtitle: String? = null,
    val kind: TimelineKind,
    val state: TimelineState,
    val badge: TimelineBadge? = null,
    val eventIcon: String? = null,
    val eventKind: String = "",
    val onClick: (() -> Unit)? = null,
)

data class DayOption(
    val key: String,
    val weekday: String,
    val dateLabel: String,
)

private fun iconFor(kind: TimelineKind) = when (kind) {
    TimelineKind.SIGNUP -> Icons.Outlined.HowToReg
    TimelineKind.CHECKIN -> Icons.Outlined.QrCode2
    TimelineKind.RETURN -> Icons.Outlined.Repeat
    TimelineKind.EVENT -> Icons.Outlined.Event
    TimelineKind.RIDE, TimelineKind.DRIVE -> Icons.Outlined.DirectionsCar
}

/** Vertical chronological rail uniting signup, rides, driving, and event milestones. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun ScheduleTimeline(
    items: List<TimelineNode>,
    modifier: Modifier = Modifier,
) {
    if (items.isEmpty()) return

    val view = LocalView.current
    val density = LocalDensity.current
    val timeColWidth = remember(density.fontScale) {
        if (density.fontScale >= 1.2f) 84.dp else 70.dp
    }
    val lineColor = MaterialTheme.colorScheme.outlineVariant

    Column(modifier = modifier.fillMaxWidth()) {
        items.forEachIndexed { index, node ->
            key(node.id) {
                val isLast = index == items.lastIndex
                val rowModifier = Modifier
                    .fillMaxWidth()
                    .clip(MaterialTheme.shapes.small)
                    .drawBehind {
                        if (!isLast) {
                            val lineX = timeColWidth.toPx() + 10.dp.toPx()
                            val startY = 30.dp.toPx()
                            if (size.height > startY) {
                                drawLine(
                                    color = lineColor,
                                    start = Offset(lineX, startY),
                                    end = Offset(lineX, size.height),
                                    strokeWidth = 2.dp.toPx(),
                                )
                            }
                        }
                    }
                    .let { base ->
                        if (node.onClick != null) {
                            base.defaultMinSize(minHeight = 48.dp).clickable {
                                UiHaptics.tick(view)
                                node.onClick.invoke()
                            }
                        } else {
                            base
                        }
                    }

                Row(modifier = rowModifier) {
                    Text(
                        text = node.timeLabel,
                        style = MaterialTheme.typography.labelMedium.tabular(),
                        fontWeight = FontWeight.Bold,
                        textAlign = TextAlign.End,
                        maxLines = 2,
                        overflow = TextOverflow.Ellipsis,
                        color = if (node.state == TimelineState.ACTIVE) {
                            MaterialTheme.colorScheme.onSurface
                        } else {
                            MaterialTheme.colorScheme.onSurfaceVariant
                        },
                        modifier = Modifier
                            .width(timeColWidth)
                            .padding(top = 12.dp, end = Spacing.xs),
                    )

                    Box(
                        contentAlignment = Alignment.TopCenter,
                        modifier = Modifier
                            .width(20.dp)
                            .padding(top = 14.dp),
                    ) {
                        when (node.state) {
                            TimelineState.ACTIVE -> {
                                if (animatorsEnabled()) {
                                    val halo = rememberInfiniteTransition(label = "timeline_active")
                                    val haloScale by halo.animateFloat(
                                        initialValue = 1.0f,
                                        targetValue = 1.9f,
                                        animationSpec = infiniteRepeatable(
                                            animation = tween(1800, easing = FastOutSlowInEasing),
                                            repeatMode = RepeatMode.Restart,
                                        ),
                                        label = "halo_scale",
                                    )
                                    val haloAlpha by halo.animateFloat(
                                        initialValue = 0.35f,
                                        targetValue = 0f,
                                        animationSpec = infiniteRepeatable(
                                            animation = tween(1800, easing = FastOutSlowInEasing),
                                            repeatMode = RepeatMode.Restart,
                                        ),
                                        label = "halo_alpha",
                                    )
                                    Box(modifier = Modifier.size(12.dp), contentAlignment = Alignment.Center) {
                                        Box(
                                            modifier = Modifier
                                                .matchParentSize()
                                                .graphicsLayer {
                                                    scaleX = haloScale
                                                    scaleY = haloScale
                                                    alpha = haloAlpha
                                                }
                                                .background(MaterialTheme.colorScheme.primary, CircleShape),
                                        )
                                        Box(
                                            modifier = Modifier
                                                .matchParentSize()
                                                .background(MaterialTheme.colorScheme.primary, CircleShape),
                                        )
                                    }
                                } else {
                                    Box(
                                        modifier = Modifier
                                            .size(12.dp)
                                            .background(MaterialTheme.colorScheme.primary, CircleShape),
                                    )
                                }
                            }
                            TimelineState.DONE -> Box(
                                modifier = Modifier
                                    .size(12.dp)
                                    .background(MaterialTheme.colorScheme.onSurfaceVariant.copy(alpha = 0.6f), CircleShape),
                            )
                            TimelineState.UPCOMING -> Box(
                                modifier = Modifier
                                    .size(12.dp)
                                    .background(MaterialTheme.colorScheme.surface, CircleShape)
                                    .border(2.dp, MaterialTheme.colorScheme.outlineVariant, CircleShape),
                            )
                        }
                    }

                    Column(
                        modifier = Modifier
                            .weight(1f)
                            .padding(
                                start = Spacing.xs,
                                end = Spacing.xs,
                                top = 10.dp,
                                bottom = if (isLast) Spacing.xs else Spacing.sm,
                            ),
                        verticalArrangement = Arrangement.spacedBy(2.dp),
                    ) {
                        FlowRow(
                            horizontalArrangement = Arrangement.spacedBy(Spacing.xs),
                            verticalArrangement = Arrangement.Center,
                        ) {
                            Text(
                                text = node.title,
                                style = MaterialTheme.typography.titleSmall,
                                color = if (node.onClick != null && node.state == TimelineState.ACTIVE) {
                                    MaterialTheme.colorScheme.primary
                                } else {
                                    MaterialTheme.colorScheme.onSurface
                                },
                            )
                            node.badge?.let { badge ->
                                StatusPill(text = badge.text, kind = badge.kind)
                            }
                        }
                        if (!node.subtitle.isNullOrBlank()) {
                            Text(
                                text = node.subtitle,
                                style = MaterialTheme.typography.bodySmall,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                                maxLines = 2,
                                overflow = TextOverflow.Ellipsis,
                            )
                        }
                    }

                    val iconBg = if (node.state == TimelineState.ACTIVE) {
                        MaterialTheme.colorScheme.primaryContainer
                    } else {
                        MaterialTheme.colorScheme.surfaceVariant
                    }
                    val iconFg = if (node.state == TimelineState.ACTIVE) {
                        MaterialTheme.colorScheme.primary
                    } else {
                        MaterialTheme.colorScheme.onSurfaceVariant
                    }
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(2.dp),
                        modifier = Modifier.padding(top = 8.dp),
                    ) {
                        Surface(
                            color = iconBg,
                            contentColor = iconFg,
                            shape = CircleShape,
                            modifier = Modifier.size(34.dp),
                        ) {
                            Box(contentAlignment = Alignment.Center) {
                                if (node.kind == TimelineKind.EVENT) {
                                    EventIcon(icon = node.eventIcon, kind = node.eventKind, size = 22.dp)
                                } else {
                                    Icon(
                                        imageVector = iconFor(node.kind),
                                        contentDescription = null,
                                        modifier = Modifier.size(16.dp),
                                    )
                                }
                            }
                        }
                        if (node.onClick != null) {
                            Icon(
                                imageVector = Icons.Outlined.ChevronRight,
                                contentDescription = null,
                                tint = MaterialTheme.colorScheme.onSurfaceVariant,
                                modifier = Modifier.size(16.dp),
                            )
                        }
                    }
                }
            }
        }
    }
}

/** Horizontal day switcher for multi-day event schedules without pill bloat. */
@Composable
fun DayStrip(
    days: List<DayOption>,
    selectedDay: String,
    onSelect: (String) -> Unit,
    allLabel: String,
    modifier: Modifier = Modifier,
) {
    val listState = rememberLazyListState()
    val view = LocalView.current
    LaunchedEffect(selectedDay, days) {
        val targetIdx = if (selectedDay == "all") {
            0
        } else {
            val idx = days.indexOfFirst { it.key == selectedDay }
            if (idx >= 0) idx + 1 else 0
        }
        runCatching { listState.animateScrollToItem(targetIdx) }
    }
    Column(modifier = modifier.fillMaxWidth()) {
        LazyRow(
            state = listState,
            horizontalArrangement = Arrangement.spacedBy(Spacing.sm),
            modifier = Modifier.fillMaxWidth(),
        ) {
            item(key = "all") {
                DayStripItem(
                    weekday = allLabel,
                    dateLabel = null,
                    selected = selectedDay == "all",
                    onClick = {
                        UiHaptics.tick(view)
                        onSelect("all")
                    },
                )
            }
            items(days, key = { it.key }) { day ->
                DayStripItem(
                    weekday = day.weekday,
                    dateLabel = day.dateLabel,
                    selected = selectedDay == day.key,
                    onClick = {
                        UiHaptics.tick(view)
                        onSelect(day.key)
                    },
                )
            }
        }
        HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
    }
}

@Composable
private fun DayStripItem(
    weekday: String,
    dateLabel: String?,
    selected: Boolean,
    onClick: () -> Unit,
) {
    val labelColor by animateColorAsState(
        targetValue = if (selected) MaterialTheme.colorScheme.onSurface else MaterialTheme.colorScheme.onSurfaceVariant,
        animationSpec = tween(180),
        label = "day_strip_label",
    )
    val barColor by animateColorAsState(
        targetValue = if (selected) MaterialTheme.colorScheme.primary else Color.Transparent,
        animationSpec = tween(180),
        label = "day_strip_bar",
    )
    Column(
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.Center,
        modifier = Modifier
            .widthIn(min = 48.dp)
            .defaultMinSize(minHeight = 48.dp)
            .selectable(
                selected = selected,
                role = Role.Tab,
                onClick = onClick,
            )
            .padding(horizontal = Spacing.xs),
    ) {
        Text(
            text = weekday,
            style = MaterialTheme.typography.labelLarge,
            fontWeight = FontWeight.Bold,
            color = labelColor,
            modifier = Modifier.padding(top = Spacing.xs),
        )
        if (!dateLabel.isNullOrBlank()) {
            Text(
                text = dateLabel,
                style = MaterialTheme.typography.labelMedium,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
        Spacer(Modifier.height(6.dp))
        Box(
            modifier = Modifier
                .width(36.dp)
                .height(2.dp)
                .background(barColor),
        )
    }
}
