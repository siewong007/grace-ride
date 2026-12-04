package org.pjstatecm.graceride.ui.components


import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.spring
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.Check
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedCard
import androidx.compose.material3.SegmentedButton
import androidx.compose.material3.SegmentedButtonDefaults
import androidx.compose.material3.SingleChoiceSegmentedButtonRow
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import org.pjstatecm.graceride.R
import org.pjstatecm.graceride.ui.UiHaptics
import org.pjstatecm.graceride.ui.theme.Spacing

@Composable
fun grokShapeLabelRes(shape: String): Int = when (shape) {
    "pebble" -> R.string.studio_shape_pebble
    "squircle" -> R.string.studio_shape_squircle
    "capsule" -> R.string.studio_shape_capsule
    "triangle" -> R.string.studio_shape_triangle
    "hexagon" -> R.string.studio_shape_hexagon
    "cloud" -> R.string.studio_shape_cloud
    "droplet" -> R.string.studio_shape_droplet
    else -> R.string.studio_shape_circle
}

@Composable
fun grokFaceLabelRes(face: String): Int = when (face) {
    "attentive" -> R.string.studio_face_attentive
    "surprised" -> R.string.studio_face_surprised
    "excited" -> R.string.studio_face_excited
    "happy" -> R.string.studio_face_happy
    "laughing" -> R.string.studio_face_laughing
    "angry" -> R.string.studio_face_angry
    "sad" -> R.string.studio_face_sad
    "scared" -> R.string.studio_face_scared
    "suspicious" -> R.string.studio_face_suspicious
    "confused" -> R.string.studio_face_confused
    "curious" -> R.string.studio_face_curious
    "proud" -> R.string.studio_face_proud
    "shy" -> R.string.studio_face_shy
    "unimpressed" -> R.string.studio_face_unimpressed
    "sleepy" -> R.string.studio_face_sleepy
    else -> R.string.studio_face_neutral
}

@Composable
fun grokColorLabelRes(color: String): Int = when (color) {
    "ink" -> R.string.studio_color_ink
    "brown" -> R.string.studio_color_brown
    "red" -> R.string.studio_color_red
    "orange" -> R.string.studio_color_orange
    "amber" -> R.string.studio_color_amber
    "green" -> R.string.studio_color_green
    "turquoise" -> R.string.studio_color_turquoise
    "purple" -> R.string.studio_color_purple
    "pink" -> R.string.studio_color_pink
    "grey" -> R.string.studio_color_grey
    "cream" -> R.string.studio_color_cream
    else -> R.string.studio_color_blue
}

@Composable
fun grokMoveLabelRes(move: String): Int = when (move) {
    "thinking" -> R.string.studio_move_thinking
    "wink" -> R.string.studio_move_wink
    "wide_eyes" -> R.string.studio_move_wide_eyes
    "alert" -> R.string.studio_move_alert
    "notification" -> R.string.studio_move_notification
    "exclamation" -> R.string.studio_move_exclamation
    "sleep" -> R.string.studio_move_sleep
    "egg" -> R.string.studio_move_egg
    "hexagon" -> R.string.studio_move_hexagon
    "play" -> R.string.studio_move_play
    "orbit" -> R.string.studio_move_orbit
    "swirl" -> R.string.studio_move_swirl
    "burst" -> R.string.studio_move_burst
    "comet" -> R.string.studio_move_comet
    else -> R.string.studio_move_idle
}

@OptIn(androidx.compose.material3.ExperimentalMaterial3Api::class)
@Composable
fun GrokBotControlsPanel(
    spec: GrokBotSpec,
    onSpecChange: (GrokBotSpec) -> Unit,
    activeMove: String,
    onMoveChange: (String) -> Unit,
    tilePreviewSize: Dp = 44.dp,
    cols: Int = 4,
) {
    var tab by rememberSaveable { mutableIntStateOf(0) }
    val view = LocalView.current
    val swatchSizePx = with(LocalDensity.current) { 38.dp.toPx() }
    val shapeRows = remember(cols) { GrokBotSpec.SHAPES.chunked(cols) }
    val faceRows = remember(cols) { GrokBotSpec.FACES.chunked(cols) }
    val colorRows = remember { GrokBotSpec.COLORS.chunked(6) }
    val moveRows = remember(cols) { GrokBotSpec.MOVES.chunked(cols) }
    val colorSwatchBrushes = remember(swatchSizePx) {
        val center = Offset(swatchSizePx * 0.36f, swatchSizePx * 0.30f)
        val radius = swatchSizePx * 0.92f
        GrokBotSpec.COLORS.associateWith { co ->
            val pal = GrokBotGeometry.COLOR_PALETTES.getValue(co)
            Brush.radialGradient(
                0f to Color(pal.stopColors[0]),
                0.35f to Color(pal.stopColors[1]),
                0.75f to Color(pal.stopColors[2]),
                1f to Color(pal.stopColors[3]),
                center = center,
                radius = radius,
            )
        }
    }

    Column(verticalArrangement = Arrangement.spacedBy(Spacing.sm)) {
        SingleChoiceSegmentedButtonRow(Modifier.fillMaxWidth()) {
            SegmentedButton(
                selected = tab == 0,
                onClick = {
                    if (tab != 0) UiHaptics.tick(view)
                    tab = 0
                },
                shape = SegmentedButtonDefaults.itemShape(index = 0, count = 2),
            ) {
                Text(
                    stringResource(R.string.studio_look_tab),
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
            SegmentedButton(
                selected = tab == 1,
                onClick = {
                    if (tab != 1) UiHaptics.tick(view)
                    tab = 1
                },
                shape = SegmentedButtonDefaults.itemShape(index = 1, count = 2),
            ) {
                Text(
                    stringResource(R.string.studio_move_tab),
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }

        if (tab == 0) {
            // Shapes (8)
            SectionTitleRow(
                title = stringResource(R.string.studio_shape_label),
                current = stringResource(grokShapeLabelRes(spec.shape)),
            )
            shapeRows.forEach { rowItems ->
                Row(
                    Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(Spacing.xs),
                ) {
                    rowItems.forEach { sh ->
                        val selected = spec.shape == sh
                        GrokOptionTile(
                            selected = selected,
                            label = stringResource(grokShapeLabelRes(sh)),
                            onClick = {
                                UiHaptics.tick(view)
                                onSpecChange(spec.copy(shape = sh))
                            },
                            modifier = Modifier.weight(1f),
                        ) {
                            GrokBotCanvas(
                                spec = spec.copy(shape = sh),
                                variant = "tile",
                                modifier = Modifier.size(tilePreviewSize),
                            )
                        }
                    }
                    repeat(cols - rowItems.size) { Spacer(Modifier.weight(1f)) }
                }
            }

            // Faces (16)
            SectionTitleRow(
                title = stringResource(R.string.studio_face_label),
                current = stringResource(grokFaceLabelRes(spec.face)),
            )
            faceRows.forEach { rowItems ->
                Row(
                    Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(Spacing.xs),
                ) {
                    rowItems.forEach { fa ->
                        val selected = spec.face == fa
                        GrokOptionTile(
                            selected = selected,
                            label = stringResource(grokFaceLabelRes(fa)),
                            onClick = {
                                UiHaptics.tick(view)
                                onSpecChange(spec.copy(face = fa))
                            },
                            modifier = Modifier.weight(1f),
                        ) {
                            GrokBotCanvas(
                                spec = spec.copy(face = fa),
                                variant = "tile",
                                modifier = Modifier.size(tilePreviewSize),
                            )
                        }
                    }
                    repeat(cols - rowItems.size) { Spacer(Modifier.weight(1f)) }
                }
            }

            // Colours (12)
            SectionTitleRow(
                title = stringResource(R.string.studio_color_label),
                current = stringResource(grokColorLabelRes(spec.color)),
            )
            colorRows.forEach { rowColors ->
                Row(
                    Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                ) {
                    rowColors.forEach { co ->
                        val selected = spec.color == co
                        val lightInk = co == "cream" || co == "amber" || co == "grey"
                        val swatchBrush = colorSwatchBrushes.getValue(co)
                        val colorLabel = stringResource(grokColorLabelRes(co))
                        val scale by animateFloatAsState(
                            targetValue = if (selected) 1.08f else 1f,
                            animationSpec = spring(stiffness = Spring.StiffnessMediumLow),
                            label = "swatchScale",
                        )
                        Box(
                            modifier = Modifier
                                .size(48.dp)
                                .clip(CircleShape)
                                .selectable(
                                    selected = selected,
                                    role = Role.RadioButton,
                                    onClick = {
                                        UiHaptics.tick(view)
                                        onSpecChange(spec.copy(color = co))
                                    },
                                ),
                            contentAlignment = Alignment.Center,
                        ) {
                            Box(
                                modifier = Modifier
                                    .size(38.dp)
                                    .graphicsLayer {
                                        scaleX = scale
                                        scaleY = scale
                                    }
                                    .clip(CircleShape)
                                    .background(swatchBrush)
                                    .border(1.dp, MaterialTheme.colorScheme.outlineVariant, CircleShape),
                                contentAlignment = Alignment.Center,
                            ) {
                                if (selected) {
                                    Surface(
                                        color = Color.Transparent,
                                        shape = CircleShape,
                                        border = BorderStroke(2.5.dp, MaterialTheme.colorScheme.primary),
                                        modifier = Modifier.fillMaxSize(),
                                    ) {}
                                    Icon(
                                        Icons.Outlined.Check,
                                        contentDescription = colorLabel,
                                        tint = if (lightInk) Color(0xFF1A1A1A) else Color.White,
                                        modifier = Modifier.size(16.dp),
                                    )
                                }
                            }
                        }
                    }
                }
            }
        } else {
            // Moves (15)
            SectionTitleRow(
                title = stringResource(R.string.studio_animations_label),
                current = stringResource(grokMoveLabelRes(activeMove)),
            )
            moveRows.forEach { rowMoves ->
                Row(
                    Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(Spacing.xs),
                ) {
                    rowMoves.forEach { mv ->
                        val selected = activeMove == mv
                        GrokOptionTile(
                            selected = selected,
                            label = stringResource(grokMoveLabelRes(mv)),
                            onClick = {
                                UiHaptics.tick(view)
                                onMoveChange(mv)
                            },
                            modifier = Modifier.weight(1f),
                        ) {
                            GrokBotCanvas(
                                spec = spec,
                                move = mv,
                                variant = "tile",
                                staticMovePreview = true,
                                modifier = Modifier.size(tilePreviewSize),
                            )
                        }
                    }
                    repeat(cols - rowMoves.size) { Spacer(Modifier.weight(1f)) }
                }
            }
        }
    }
}

@Composable
private fun SectionTitleRow(title: String, current: String) {
    Row(
        Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(title, style = MaterialTheme.typography.labelLarge, fontWeight = FontWeight.SemiBold)
        Text(current, style = MaterialTheme.typography.labelMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
    }
}

@Composable
private fun GrokOptionTile(
    selected: Boolean,
    label: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    preview: @Composable () -> Unit,
) {
    OutlinedCard(
        onClick = onClick,
        shape = RoundedCornerShape(12.dp),
        border = if (selected) {
            BorderStroke(2.dp, MaterialTheme.colorScheme.primary)
        } else {
            BorderStroke(1.dp, MaterialTheme.colorScheme.outlineVariant)
        },
        modifier = modifier.defaultMinSize(minHeight = 48.dp).semantics { this.selected = selected },
    ) {
        Column(
            Modifier.fillMaxWidth().padding(vertical = 6.dp, horizontal = 4.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(4.dp),
        ) {
            preview()
            Text(
                label,
                style = MaterialTheme.typography.labelSmall,
                textAlign = TextAlign.Center,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
    }
}
