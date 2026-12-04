package org.pjstatecm.graceride.ui.components

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.spring
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.foundation.background
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.gestures.detectTransformGestures
import androidx.compose.foundation.gestures.detectVerticalDragGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.displayCutoutPadding
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.Add
import androidx.compose.material.icons.outlined.BrokenImage
import androidx.compose.material.icons.outlined.Close
import androidx.compose.material.icons.outlined.Refresh
import androidx.compose.material.icons.outlined.Remove
import androidx.compose.material.icons.outlined.RestartAlt
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import androidx.compose.ui.window.SecureFlagPolicy
import coil.compose.AsyncImage
import coil.compose.ImagePainter
import kotlinx.coroutines.launch
import org.pjstatecm.graceride.R
import org.pjstatecm.graceride.ui.theme.Spacing

/**
 * Full-screen dark-scrim lightbox for proof, receipt, QR, and guide step images.
 * Supports centroid-anchored pinch-to-zoom (1x–4x), bounded panning, animated double-tap
 * zoom toggle, swipe-down dismiss at 1x, accessible zoom buttons, and retry on failure.
 */
@Composable
fun ZoomableImageDialog(
    model: Any?,
    title: String,
    onDismiss: () -> Unit,
    secure: Boolean = true,
    imageBackgroundColor: Color = Color.Transparent,
) {
    Dialog(
        onDismissRequest = onDismiss,
        properties = DialogProperties(
            usePlatformDefaultWidth = false,
            decorFitsSystemWindows = false,
            securePolicy = if (secure) SecureFlagPolicy.SecureOn else SecureFlagPolicy.Inherit,
        ),
    ) {
        val scope = rememberCoroutineScope()
        val scaleAnim = remember(model) { Animatable(1f) }
        val offsetXAnim = remember(model) { Animatable(0f) }
        val offsetYAnim = remember(model) { Animatable(0f) }
        var containerSize by remember { mutableStateOf(IntSize.Zero) }
        var retryNonce by remember { mutableIntStateOf(0) }
        var showChrome by remember { mutableStateOf(true) }
        var loadState by remember(model, retryNonce) {
            mutableStateOf(if (model == null) "error" else "loading")
        }

        fun clampedOffset(candidate: Offset, targetScale: Float): Offset {
            if (targetScale <= 1.01f || containerSize.width <= 0 || containerSize.height <= 0) {
                return Offset.Zero
            }
            val maxX = ((targetScale - 1f) * containerSize.width) / 2f
            val maxY = ((targetScale - 1f) * containerSize.height) / 2f
            return Offset(
                x = candidate.x.coerceIn(-maxX, maxX),
                y = candidate.y.coerceIn(-maxY, maxY),
            )
        }

        fun animateToScale(targetScale: Float, targetOffset: Offset = Offset.Zero) {
            val clamped = clampedOffset(targetOffset, targetScale)
            scope.launch {
                launch { scaleAnim.animateTo(targetScale, spring(dampingRatio = 0.8f, stiffness = 400f)) }
                launch { offsetXAnim.animateTo(clamped.x, spring(dampingRatio = 0.8f, stiffness = 400f)) }
                launch { offsetYAnim.animateTo(clamped.y, spring(dampingRatio = 0.8f, stiffness = 400f)) }
            }
        }

        Box(
            modifier = Modifier
                .fillMaxSize()
                .background(Color.Black.copy(alpha = 0.94f))
                .statusBarsPadding()
                .navigationBarsPadding()
                .displayCutoutPadding(),
        ) {
            Box(
                modifier = Modifier
                    .fillMaxSize()
                    .onSizeChanged {
                        containerSize = it
                        val clamped = clampedOffset(Offset(offsetXAnim.value, offsetYAnim.value), scaleAnim.value)
                        scope.launch {
                            offsetXAnim.snapTo(clamped.x)
                            offsetYAnim.snapTo(clamped.y)
                        }
                    }
                    .pointerInput(model) {
                        detectTransformGestures { centroid, pan, zoom, _ ->
                            val curScale = scaleAnim.value
                            val nextScale = (curScale * zoom).coerceIn(1f, 4f)
                            val curOffset = Offset(offsetXAnim.value, offsetYAnim.value)
                            val center = Offset(containerSize.width / 2f, containerSize.height / 2f)
                            val ratio = if (curScale > 0f) nextScale / curScale else 1f
                            val zoomedOffset = (curOffset + (centroid - center) * (1f - ratio)) + pan
                            val nextOffset = if (nextScale <= 1.01f) Offset.Zero else clampedOffset(zoomedOffset, nextScale)
                            scope.launch {
                                scaleAnim.snapTo(nextScale)
                                offsetXAnim.snapTo(nextOffset.x)
                                offsetYAnim.snapTo(nextOffset.y)
                            }
                        }
                    }
                    .pointerInput(model) {
                        detectTapGestures(
                            onTap = { showChrome = !showChrome },
                            onDoubleTap = { tapOffset ->
                                if (scaleAnim.value > 1.2f) {
                                    animateToScale(1f, Offset.Zero)
                                } else {
                                    val target = 2.5f
                                    val center = Offset(containerSize.width / 2f, containerSize.height / 2f)
                                    animateToScale(target, (center - tapOffset) * (target - 1f))
                                }
                            },
                        )
                    }
                    .pointerInput(model) {
                        var dragTotal = 0f
                        detectVerticalDragGestures(
                            onDragStart = { dragTotal = 0f },
                            onVerticalDrag = { _, dragAmount ->
                                if (scaleAnim.value <= 1.02f) {
                                    dragTotal += dragAmount
                                }
                            },
                            onDragEnd = {
                                if (scaleAnim.value <= 1.02f && dragTotal > 140f) {
                                    onDismiss()
                                }
                            },
                        )
                    },
                contentAlignment = Alignment.Center,
            ) {
                if (model != null) {
                    val imgModel = if (retryNonce == 0) model else model
                    AsyncImage(
                        model = imgModel,
                        contentDescription = title,
                        contentScale = ContentScale.Fit,
                        onLoading = { loadState = "loading" },
                        onSuccess = { loadState = "loaded" },
                        onError = { loadState = "error" },
                        modifier = Modifier
                            .fillMaxSize()
                            .graphicsLayer {
                                scaleX = scaleAnim.value
                                scaleY = scaleAnim.value
                                translationX = offsetXAnim.value
                                translationY = offsetYAnim.value
                            }
                            .padding(horizontal = Spacing.sm, vertical = Spacing.xl)
                            .then(
                                if (imageBackgroundColor != Color.Transparent && loadState == "loaded") {
                                    Modifier.background(imageBackgroundColor, RoundedCornerShape(12.dp))
                                } else {
                                    Modifier
                                },
                            ),
                    )
                }
                when (loadState) {
                    "loading" -> CircularProgressIndicator(color = Color.White)
                    "error" -> Column(
                        horizontalAlignment = Alignment.CenterHorizontally,
                        verticalArrangement = Arrangement.spacedBy(Spacing.xs),
                    ) {
                        Icon(
                            imageVector = Icons.Outlined.BrokenImage,
                            contentDescription = null,
                            tint = Color.White.copy(alpha = 0.75f),
                            modifier = Modifier.size(40.dp),
                        )
                        Text(
                            text = stringResource(R.string.common_image_load_failed),
                            style = MaterialTheme.typography.bodyMedium,
                            color = Color.White.copy(alpha = 0.85f),
                        )
                        if (model != null) {
                            OutlinedButton(
                                onClick = {
                                    loadState = "loading"
                                    retryNonce++
                                },
                                modifier = Modifier.padding(top = Spacing.xs),
                            ) {
                                Icon(Icons.Outlined.Refresh, contentDescription = null, tint = Color.White)
                                Spacer(Modifier.width(Spacing.xxs))
                                Text(stringResource(R.string.common_retry), color = Color.White)
                            }
                        }
                    }
                }
            }

            AnimatedVisibility(
                visible = showChrome,
                enter = fadeIn(),
                exit = fadeOut(),
                modifier = Modifier.align(Alignment.TopCenter),
            ) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .background(Color.Black.copy(alpha = 0.55f))
                        .padding(horizontal = Spacing.sm, vertical = Spacing.xs),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        text = title,
                        style = MaterialTheme.typography.titleMedium,
                        color = Color.White,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                        modifier = Modifier.weight(1f).padding(end = Spacing.xs),
                    )
                    IconButton(
                        onClick = onDismiss,
                        colors = IconButtonDefaults.iconButtonColors(
                            containerColor = Color.White.copy(alpha = 0.16f),
                            contentColor = Color.White,
                        ),
                        modifier = Modifier.size(48.dp),
                    ) {
                        Icon(
                            imageVector = Icons.Outlined.Close,
                            contentDescription = stringResource(R.string.common_close),
                        )
                    }
                }
            }

            AnimatedVisibility(
                visible = showChrome && loadState == "loaded",
                enter = fadeIn(),
                exit = fadeOut(),
                modifier = Modifier
                    .align(Alignment.BottomCenter)
                    .padding(bottom = Spacing.sm),
            ) {
                Surface(
                    color = Color.Black.copy(alpha = 0.6f),
                    contentColor = Color.White,
                    shape = CircleShape,
                ) {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(Spacing.xxs),
                        modifier = Modifier.padding(horizontal = Spacing.xs),
                    ) {
                        IconButton(
                            onClick = { animateToScale((scaleAnim.value - 0.75f).coerceAtLeast(1f)) },
                            enabled = scaleAnim.value > 1.05f,
                            modifier = Modifier.size(48.dp),
                        ) {
                            Icon(Icons.Outlined.Remove, contentDescription = stringResource(R.string.zoom_out))
                        }
                        IconButton(
                            onClick = { animateToScale(1f, Offset.Zero) },
                            enabled = scaleAnim.value > 1.05f,
                            modifier = Modifier.size(48.dp),
                        ) {
                            Icon(Icons.Outlined.RestartAlt, contentDescription = stringResource(R.string.zoom_reset))
                        }
                        IconButton(
                            onClick = { animateToScale((scaleAnim.value + 0.75f).coerceAtMost(4f)) },
                            enabled = scaleAnim.value < 3.95f,
                            modifier = Modifier.size(48.dp),
                        ) {
                            Icon(Icons.Outlined.Add, contentDescription = stringResource(R.string.zoom_in))
                        }
                    }
                }
            }
        }
    }
}
