package org.pjstatecm.graceride.ui.theme

import android.provider.Settings
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.AutoAwesome
import androidx.compose.material3.ColorScheme
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedCard
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.BlendMode
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.Paint
import androidx.compose.ui.graphics.PaintingStyle
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.RadialGradientShader
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.rotate
import androidx.compose.ui.graphics.drawscope.scale
import androidx.compose.ui.graphics.drawscope.withTransform
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import org.pjstatecm.graceride.R
import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.ceil
import kotlin.math.cos
import kotlin.math.exp
import kotlin.math.max
import kotlin.math.min
import kotlin.math.pow
import kotlin.math.roundToInt
import kotlin.math.sin
import kotlin.random.Random
import androidx.compose.ui.graphics.Canvas as ComposeImageCanvas

/** Seasonal themes selectable by Admin and opt-outable by users. */
enum class SeasonalTheme(val key: String) {
    NORMAL("normal"),
    CHRISTMAS("christmas"),
    HARI_RAYA("hari_raya"),
    CHINESE_NEW_YEAR("chinese_new_year"),
    DEEPAVALI("deepavali"),
    ;

    companion object {
        fun fromKey(raw: String?): SeasonalTheme {
            val cleaned = raw?.trim()?.lowercase().orEmpty()
            return entries.firstOrNull { it.key == cleaned } ?: NORMAL
        }
    }
}

internal data class SeasonalPalette(
    val btnBg: Color,
    val btnInk: Color,
    val accent2: Color,
    val particleColors: List<Color>,
    val garlandColors: List<Color>,
    val cordColor: Color,
    val glowColor: Color,
    val swatchPrimary: Color,
    val swatchAccent: Color,
    val auroraColors: List<Color>,
    val ribbonCore: Color,
    val ribbonGlow: Color,
    val sparkColor: Color,
    val snowTop: Color,
    val snowMid: Color,
    val snowShadow: Color,
    val snowRidge: Color,
    val snowInk: Color,
    val isDark: Boolean,
)

private val NormalSeasonalPalette = SeasonalPalette(
    btnBg = BrandRed,
    btnInk = Color.White,
    accent2 = BrandRed,
    particleColors = emptyList(),
    garlandColors = emptyList(),
    cordColor = GrBorder,
    glowColor = Color.Transparent,
    swatchPrimary = GrPrimary,
    swatchAccent = BrandRed,
    auroraColors = emptyList(),
    ribbonCore = GrPrimary,
    ribbonGlow = Color.Transparent,
    sparkColor = GrPrimary,
    snowTop = Color.White,
    snowMid = Color(0xFFEAF4FA),
    snowShadow = Color(0xFFC4DBE8),
    snowRidge = Color(0xFFD7EAF5),
    snowInk = Color.White,
    isDark = false,
)

internal val LocalSeasonalColors = staticCompositionLocalOf { NormalSeasonalPalette }
internal val LocalSeasonalTheme = staticCompositionLocalOf { SeasonalTheme.NORMAL }

internal fun seasonalSwatch(season: SeasonalTheme): Pair<Color, Color> = when (season) {
    SeasonalTheme.NORMAL -> GrPrimary to BrandRed
    SeasonalTheme.CHRISTMAS -> Color(0xFF1E5B73) to Color(0xFF7BD3F7)
    SeasonalTheme.HARI_RAYA -> Color(0xFF165B4B) to Color(0xFFC9A66B)
    SeasonalTheme.CHINESE_NEW_YEAR -> Color(0xFF8C2D2B) to Color(0xFFC9A25B)
    SeasonalTheme.DEEPAVALI -> Color(0xFF4A3870) to Color(0xFFD69B4D)
}

internal fun seasonalPalette(season: SeasonalTheme, darkTheme: Boolean): SeasonalPalette = when (season) {
    SeasonalTheme.NORMAL -> NormalSeasonalPalette
    SeasonalTheme.CHRISTMAS -> SeasonalPalette(
        btnBg = if (darkTheme) Color(0xFF1E6D8C) else Color(0xFF1E5B73),
        btnInk = Color.White,
        accent2 = if (darkTheme) Color(0xFFB8ECFF) else Color(0xFF7BD3F7),
        particleColors = if (darkTheme) {
            listOf(Color.White, Color(0xFFE2F6FF), Color(0xFF7BD3F7))
        } else {
            listOf(Color.White, Color(0xFFE2F3FD), Color(0xFF8CC9E8))
        },
        garlandColors = if (darkTheme) {
            listOf(Color(0xFF7BD3F7), Color(0xFFD8F5FF), Color(0xFF56B8A8), Color(0xFFA6D8FF))
        } else {
            listOf(Color(0xFF9EDDF9), Color(0xFFE8F7FF), Color(0xFF5CA9CE), Color(0xFFC7EBFC))
        },
        cordColor = if (darkTheme) Color(0xFF3A6B82) else Color(0xFF4E86A0),
        glowColor = if (darkTheme) Color(0xFF3A88AE) else Color(0xFFBFE6FA),
        swatchPrimary = Color(0xFF1E5B73),
        swatchAccent = Color(0xFF7BD3F7),
        auroraColors = if (darkTheme) {
            listOf(Color(0xFF4DD7D0), Color(0xFF7BD3F7), Color(0xFF8EB8FF))
        } else {
            listOf(Color(0xFF9CDDF8), Color(0xFFC2EBF9), Color(0xFF7BBCE6))
        },
        ribbonCore = if (darkTheme) Color(0xFFB9ECFF) else Color(0xFF67B9E0),
        ribbonGlow = if (darkTheme) Color(0xFF58BFEA) else Color(0xFFBDE8FA),
        sparkColor = if (darkTheme) Color(0xFFE8F9FF) else Color(0xFF1E5B73),
        snowTop = if (darkTheme) Color(0xFFF2F9FD) else Color.White,
        snowMid = if (darkTheme) Color(0xFFD1E7F5) else Color(0xFFEAF4FA),
        snowShadow = if (darkTheme) Color(0xFF6F9AB6) else Color(0xFFC4DBE8),
        snowRidge = if (darkTheme) Color(0xFF456D89) else Color(0xFFD7EAF5),
        snowInk = Color.White,
        isDark = darkTheme,
    )
    SeasonalTheme.HARI_RAYA -> SeasonalPalette(
        btnBg = Color(0xFF165B4B),
        btnInk = Color.White,
        accent2 = if (darkTheme) Color(0xFFE2C384) else Color(0xFFC9A66B),
        particleColors = if (darkTheme) {
            listOf(Color(0xFFE2C384), Color(0xFFF2DFB4), Color(0xFF6BC7A8))
        } else {
            listOf(Color(0xFFC9A66B), Color(0xFFDFC38E), Color(0xFF2E7D67))
        },
        garlandColors = if (darkTheme) {
            listOf(Color(0xFFE2C384), Color(0xFF6BC7A8), Color(0xFFF2DFB4), Color(0xFF8AD7BD))
        } else {
            listOf(Color(0xFFC9A66B), Color(0xFF2E7D67), Color(0xFFE0C694), Color(0xFF165B4B))
        },
        cordColor = if (darkTheme) Color(0xFF3D6B5B) else Color(0xFF4E7F70),
        glowColor = if (darkTheme) Color(0xFF587C64) else Color(0xFFDEC592),
        swatchPrimary = Color(0xFF165B4B),
        swatchAccent = Color(0xFFC9A66B),
        auroraColors = if (darkTheme) {
            listOf(Color(0xFF3F9E7D), Color(0xFFB99757), Color(0xFF57B894))
        } else {
            listOf(Color(0xFFA5D1BE), Color(0xFFDFC79A), Color(0xFF7BB79E))
        },
        ribbonCore = if (darkTheme) Color(0xFFE2C384) else Color(0xFFC9A66B),
        ribbonGlow = if (darkTheme) Color(0xFF92C7AE) else Color(0xFFE6D0A3),
        sparkColor = if (darkTheme) Color(0xFFF3E5BE) else Color(0xFF165B4B),
        snowTop = Color.White,
        snowMid = Color(0xFFEAF4FA),
        snowShadow = Color(0xFFC4DBE8),
        snowRidge = Color(0xFFD7EAF5),
        snowInk = Color.White,
        isDark = darkTheme,
    )
    SeasonalTheme.CHINESE_NEW_YEAR -> SeasonalPalette(
        btnBg = Color(0xFF8C2D2B),
        btnInk = Color.White,
        accent2 = if (darkTheme) Color(0xFFE6C17A) else Color(0xFFC9A25B),
        particleColors = if (darkTheme) {
            listOf(Color(0xFFE6C17A), Color(0xFFF3D9A6), Color(0xFFE0867E))
        } else {
            listOf(Color(0xFFC9A25B), Color(0xFFDFBD80), Color(0xFFA84441))
        },
        garlandColors = if (darkTheme) {
            listOf(Color(0xFFE6C17A), Color(0xFFE0867E), Color(0xFFF3D9A6), Color(0xFFC96A62))
        } else {
            listOf(Color(0xFFC9A25B), Color(0xFF8C2D2B), Color(0xFFE2C692), Color(0xFFB44D49))
        },
        cordColor = if (darkTheme) Color(0xFF7A4340) else Color(0xFF9A554E),
        glowColor = if (darkTheme) Color(0xFF7E563B) else Color(0xFFE6CB9A),
        swatchPrimary = Color(0xFF8C2D2B),
        swatchAccent = Color(0xFFC9A25B),
        auroraColors = if (darkTheme) {
            listOf(Color(0xFF9E4A45), Color(0xFFB88E4A), Color(0xFFBA665E))
        } else {
            listOf(Color(0xFFE2B8AE), Color(0xFFE5CFA2), Color(0xFFD49C95))
        },
        ribbonCore = if (darkTheme) Color(0xFFE6C17A) else Color(0xFFC9A25B),
        ribbonGlow = if (darkTheme) Color(0xFFCC8075) else Color(0xFFE4BD8C),
        sparkColor = if (darkTheme) Color(0xFFF6E2B8) else Color(0xFF8C2D2B),
        snowTop = Color.White,
        snowMid = Color(0xFFEAF4FA),
        snowShadow = Color(0xFFC4DBE8),
        snowRidge = Color(0xFFD7EAF5),
        snowInk = Color.White,
        isDark = darkTheme,
    )
    SeasonalTheme.DEEPAVALI -> SeasonalPalette(
        btnBg = Color(0xFF4A3870),
        btnInk = Color.White,
        accent2 = if (darkTheme) Color(0xFFEAB86D) else Color(0xFFD69B4D),
        particleColors = if (darkTheme) {
            listOf(Color(0xFFEAB86D), Color(0xFFF7D49A), Color(0xFFB49EE6))
        } else {
            listOf(Color(0xFFD69B4D), Color(0xFFE8BC7C), Color(0xFF7A63A8))
        },
        garlandColors = if (darkTheme) {
            listOf(Color(0xFFEAB86D), Color(0xFFB49EE6), Color(0xFFF7D49A), Color(0xFF8E78C4))
        } else {
            listOf(Color(0xFFD69B4D), Color(0xFF6B5399), Color(0xFFEBC88E), Color(0xFF4A3870))
        },
        cordColor = if (darkTheme) Color(0xFF594B7A) else Color(0xFF6B598C),
        glowColor = if (darkTheme) Color(0xFF755D43) else Color(0xFFE8CA98),
        swatchPrimary = Color(0xFF4A3870),
        swatchAccent = Color(0xFFD69B4D),
        auroraColors = if (darkTheme) {
            listOf(Color(0xFF6A529B), Color(0xFFC2914C), Color(0xFF836AB5))
        } else {
            listOf(Color(0xFFC2B5DF), Color(0xFFE6CA9E), Color(0xFFA695CB))
        },
        ribbonCore = if (darkTheme) Color(0xFFEAB86D) else Color(0xFFD69B4D),
        ribbonGlow = if (darkTheme) Color(0xFF9E87D4) else Color(0xFFBBA8DF),
        sparkColor = if (darkTheme) Color(0xFFFAF0D8) else Color(0xFF4A3870),
        snowTop = Color.White,
        snowMid = Color(0xFFEAF4FA),
        snowShadow = Color(0xFFC4DBE8),
        snowRidge = Color(0xFFD7EAF5),
        snowInk = Color.White,
        isDark = darkTheme,
    )
}

internal fun seasonalColorScheme(
    season: SeasonalTheme,
    darkTheme: Boolean,
    baseLight: ColorScheme,
    baseDark: ColorScheme,
): ColorScheme = when (season) {
    SeasonalTheme.NORMAL -> if (darkTheme) baseDark else baseLight
    SeasonalTheme.CHRISTMAS -> if (darkTheme) {
        darkColorScheme(
            primary = Color(0xFF7BD3F7),
            onPrimary = Color(0xFF071923),
            primaryContainer = Color(0xFF102638),
            onPrimaryContainer = Color(0xFFB8ECFF),
            secondary = GrInfoDark,
            onSecondary = Color(0xFF071923),
            secondaryContainer = Color(0xFF102638),
            onSecondaryContainer = GrInfoDark,
            tertiary = GrSuccessDark,
            onTertiary = Color(0xFF071923),
            tertiaryContainer = GrSuccessSoftDark,
            onTertiaryContainer = GrSuccessDark,
            background = Color(0xFF0B1520),
            onBackground = GrTextDark,
            surface = Color(0xFF0B1520),
            onSurface = GrTextDark,
            surfaceVariant = Color(0xFF122131),
            onSurfaceVariant = GrMutedDark,
            surfaceBright = Color(0xFF1B2E42),
            surfaceDim = Color(0xFF081018),
            surfaceContainerLowest = Color(0xE60B1520),
            surfaceContainerLow = Color(0xE0101E2D),
            surfaceContainer = Color(0xE6152739),
            surfaceContainerHigh = Color(0xFF1D3146),
            surfaceContainerHighest = Color(0xFF253C54),
            outline = GrMutedDark,
            outlineVariant = Color(0xFF20374D),
            error = GrDangerDark,
            onError = GrPrimaryInkDark,
            errorContainer = GrDangerSoftDark,
            onErrorContainer = GrDangerDark,
        )
    } else {
        lightColorScheme(
            primary = Color(0xFF1E5B73),
            onPrimary = Color.White,
            primaryContainer = Color(0xFFE5F1F7),
            onPrimaryContainer = Color(0xFF17495D),
            secondary = GrInfo,
            onSecondary = Color.White,
            secondaryContainer = GrInfoSoft,
            onSecondaryContainer = GrInfo,
            tertiary = GrSuccess,
            onTertiary = Color.White,
            tertiaryContainer = GrSuccessSoft,
            onTertiaryContainer = GrSuccess,
            background = Color(0xFFF3F8FC),
            onBackground = GrText,
            surface = Color(0xFFF3F8FC),
            onSurface = GrText,
            surfaceVariant = Color(0xFFE7F1F8),
            onSurfaceVariant = GrMuted,
            surfaceBright = Color(0xFFFDFEFF),
            surfaceDim = Color(0xFFDDEBF4),
            surfaceContainerLowest = Color(0xEBFCFEFF),
            surfaceContainerLow = Color(0xE8F6FBFE),
            surfaceContainer = Color(0xEBECF5FA),
            surfaceContainerHigh = Color(0xFFE2EEF6),
            surfaceContainerHighest = Color(0xFFD8E7F2),
            outline = GrMuted,
            outlineVariant = Color(0xFFCBE0EE),
            error = GrDanger,
            onError = Color.White,
            errorContainer = GrDangerSoft,
            onErrorContainer = GrDanger,
        )
    }
    SeasonalTheme.HARI_RAYA -> if (darkTheme) {
        darkColorScheme(
            primary = Color(0xFF6BC7A8),
            onPrimary = Color(0xFF072219),
            primaryContainer = Color(0xFF122922),
            onPrimaryContainer = Color(0xFF8AD7BD),
            secondary = GrInfoDark,
            onSecondary = Color(0xFF072219),
            secondaryContainer = Color(0xFF122922),
            onSecondaryContainer = GrInfoDark,
            tertiary = GrSuccessDark,
            onTertiary = Color(0xFF072219),
            tertiaryContainer = GrSuccessSoftDark,
            onTertiaryContainer = GrSuccessDark,
            background = Color(0xFF0D1613),
            onBackground = GrTextDark,
            surface = Color(0xFF0D1613),
            onSurface = GrTextDark,
            surfaceVariant = Color(0xFF15221E),
            onSurfaceVariant = GrMutedDark,
            surfaceBright = Color(0xFF1E302A),
            surfaceDim = Color(0xFF09100E),
            surfaceContainerLowest = Color(0xE60D1613),
            surfaceContainerLow = Color(0xE012201B),
            surfaceContainer = Color(0xE6172822),
            surfaceContainerHigh = Color(0xFF1F332C),
            surfaceContainerHighest = Color(0xFF283E36),
            outline = GrMutedDark,
            outlineVariant = Color(0xFF243831),
            error = GrDangerDark,
            onError = GrPrimaryInkDark,
            errorContainer = GrDangerSoftDark,
            onErrorContainer = GrDangerDark,
        )
    } else {
        lightColorScheme(
            primary = Color(0xFF165B4B),
            onPrimary = Color.White,
            primaryContainer = Color(0xFFE5EFEA),
            onPrimaryContainer = Color(0xFF10473A),
            secondary = GrInfo,
            onSecondary = Color.White,
            secondaryContainer = GrInfoSoft,
            onSecondaryContainer = GrInfo,
            tertiary = GrSuccess,
            onTertiary = Color.White,
            tertiaryContainer = GrSuccessSoft,
            onTertiaryContainer = GrSuccess,
            background = Color(0xFFF5F7F5),
            onBackground = GrText,
            surface = Color(0xFFF5F7F5),
            onSurface = GrText,
            surfaceVariant = Color(0xFFEAEFEA),
            onSurfaceVariant = GrMuted,
            surfaceBright = Color(0xFFFCFDFC),
            surfaceDim = Color(0xFFE0E8E1),
            surfaceContainerLowest = Color(0xEBFCFDFC),
            surfaceContainerLow = Color(0xE8F3F7F4),
            surfaceContainer = Color(0xEBEBF1EC),
            surfaceContainerHigh = Color(0xFFE2EBE4),
            surfaceContainerHighest = Color(0xFFD7E2D9),
            outline = GrMuted,
            outlineVariant = Color(0xFFCEDCCF),
            error = GrDanger,
            onError = Color.White,
            errorContainer = GrDangerSoft,
            onErrorContainer = GrDanger,
        )
    }
    SeasonalTheme.CHINESE_NEW_YEAR -> if (darkTheme) {
        darkColorScheme(
            primary = Color(0xFFE0867E),
            onPrimary = Color(0xFF270B0A),
            primaryContainer = Color(0xFF2C1919),
            onPrimaryContainer = Color(0xFFEC9E97),
            secondary = GrInfoDark,
            onSecondary = Color(0xFF270B0A),
            secondaryContainer = Color(0xFF2C1919),
            onSecondaryContainer = GrInfoDark,
            tertiary = GrSuccessDark,
            onTertiary = Color(0xFF270B0A),
            tertiaryContainer = GrSuccessSoftDark,
            onTertiaryContainer = GrSuccessDark,
            background = Color(0xFF171010),
            onBackground = GrTextDark,
            surface = Color(0xFF171010),
            onSurface = GrTextDark,
            surfaceVariant = Color(0xFF221717),
            onSurfaceVariant = GrMutedDark,
            surfaceBright = Color(0xFF2E2020),
            surfaceDim = Color(0xFF110B0B),
            surfaceContainerLowest = Color(0xE6171010),
            surfaceContainerLow = Color(0xE01E1414),
            surfaceContainer = Color(0xE6261A1A),
            surfaceContainerHigh = Color(0xFF302121),
            surfaceContainerHighest = Color(0xFF3A2929),
            outline = GrMutedDark,
            outlineVariant = Color(0xFF3B2828),
            error = GrDangerDark,
            onError = GrPrimaryInkDark,
            errorContainer = GrDangerSoftDark,
            onErrorContainer = GrDangerDark,
        )
    } else {
        lightColorScheme(
            primary = Color(0xFF8C2D2B),
            onPrimary = Color.White,
            primaryContainer = Color(0xFFF5E8E6),
            onPrimaryContainer = Color(0xFF702220),
            secondary = GrInfo,
            onSecondary = Color.White,
            secondaryContainer = GrInfoSoft,
            onSecondaryContainer = GrInfo,
            tertiary = GrSuccess,
            onTertiary = Color.White,
            tertiaryContainer = GrSuccessSoft,
            onTertiaryContainer = GrSuccess,
            background = Color(0xFFFAF6F3),
            onBackground = GrText,
            surface = Color(0xFFFAF6F3),
            onSurface = GrText,
            surfaceVariant = Color(0xFFF2EAE4),
            onSurfaceVariant = GrMuted,
            surfaceBright = Color(0xFFFEFBF9),
            surfaceDim = Color(0xFFEBE0D8),
            surfaceContainerLowest = Color(0xEBFEFBF9),
            surfaceContainerLow = Color(0xE8F8F2EE),
            surfaceContainer = Color(0xEBF1E9E3),
            surfaceContainerHigh = Color(0xFFE9DFD8),
            surfaceContainerHighest = Color(0xFFE0D4CB),
            outline = GrMuted,
            outlineVariant = Color(0xFFE2D0C5),
            error = GrDanger,
            onError = Color.White,
            errorContainer = GrDangerSoft,
            onErrorContainer = GrDanger,
        )
    }
    SeasonalTheme.DEEPAVALI -> if (darkTheme) {
        darkColorScheme(
            primary = Color(0xFFB49EE6),
            onPrimary = Color(0xFF19112A),
            primaryContainer = Color(0xFF211B33),
            onPrimaryContainer = Color(0xFFC8B7EE),
            secondary = GrInfoDark,
            onSecondary = Color(0xFF19112A),
            secondaryContainer = Color(0xFF211B33),
            onSecondaryContainer = GrInfoDark,
            tertiary = GrSuccessDark,
            onTertiary = Color(0xFF19112A),
            tertiaryContainer = GrSuccessSoftDark,
            onTertiaryContainer = GrSuccessDark,
            background = Color(0xFF120F1C),
            onBackground = GrTextDark,
            surface = Color(0xFF120F1C),
            onSurface = GrTextDark,
            surfaceVariant = Color(0xFF1B1729),
            onSurfaceVariant = GrMutedDark,
            surfaceBright = Color(0xFF262038),
            surfaceDim = Color(0xFF0D0B14),
            surfaceContainerLowest = Color(0xE6120F1C),
            surfaceContainerLow = Color(0xE0181425),
            surfaceContainer = Color(0xE6201A30),
            surfaceContainerHigh = Color(0xFF28213B),
            surfaceContainerHighest = Color(0xFF322A48),
            outline = GrMutedDark,
            outlineVariant = Color(0xFF312945),
            error = GrDangerDark,
            onError = GrPrimaryInkDark,
            errorContainer = GrDangerSoftDark,
            onErrorContainer = GrDangerDark,
        )
    } else {
        lightColorScheme(
            primary = Color(0xFF4A3870),
            onPrimary = Color.White,
            primaryContainer = Color(0xFFECE6F6),
            onPrimaryContainer = Color(0xFF3B2C5B),
            secondary = GrInfo,
            onSecondary = Color.White,
            secondaryContainer = GrInfoSoft,
            onSecondaryContainer = GrInfo,
            tertiary = GrSuccess,
            onTertiary = Color.White,
            tertiaryContainer = GrSuccessSoft,
            onTertiaryContainer = GrSuccess,
            background = Color(0xFFF6F4FA),
            onBackground = GrText,
            surface = Color(0xFFF6F4FA),
            onSurface = GrText,
            surfaceVariant = Color(0xFFEDE9F5),
            onSurfaceVariant = GrMuted,
            surfaceBright = Color(0xFFFDFCFF),
            surfaceDim = Color(0xFFE5DFF0),
            surfaceContainerLowest = Color(0xEBFDFCFF),
            surfaceContainerLow = Color(0xE8F4F0FA),
            surfaceContainer = Color(0xEBECE7F5),
            surfaceContainerHigh = Color(0xFFE3DDF0),
            surfaceContainerHighest = Color(0xFFD8D0E8),
            outline = GrMuted,
            outlineVariant = Color(0xFFD5CDE4),
            error = GrDanger,
            onError = Color.White,
            errorContainer = GrDangerSoft,
            onErrorContainer = GrDanger,
        )
    }
}

/* ---------- Cached 5-Sprite Photorealistic Snow Atlas ---------- */

private enum class SnowKind { FLUFFY_1, FLUFFY_2, MIST, DENDRITE, PLATE, BOKEH, STAR, PETAL, SPARK }

private class SnowAtlas(
    val fluffy1: ImageBitmap,
    val fluffy2: ImageBitmap,
    val mist: ImageBitmap,
    val dendrite: ImageBitmap,
    val plate: ImageBitmap,
)

private fun radialFillShader(cx: Float, cy: Float, radius: Float, stops: List<Pair<Float, Color>>): Paint =
    Paint().apply {
        isAntiAlias = true
        shader = RadialGradientShader(
            center = Offset(cx, cy),
            radius = radius,
            colors = stops.map { it.second },
            colorStops = stops.map { it.first },
        )
    }

private fun makeClumpBitmap(sizePx: Int, ink: Color, coolTint: Color, puffs: List<Triple<Float, Float, Float>>): ImageBitmap {
    val bmp = ImageBitmap(sizePx, sizePx)
    val canvas = ComposeImageCanvas(bmp)
    val mid = sizePx * 0.5f
    val haloPaint = radialFillShader(
        mid,
        mid,
        sizePx * 0.44f,
        listOf(
            0f to ink.copy(alpha = 0.36f),
            0.55f to coolTint.copy(alpha = 0.14f),
            1f to Color.Transparent,
        ),
    )
    canvas.drawCircle(Offset(mid, mid), sizePx * 0.44f, haloPaint)

    val scale = sizePx / 72f
    for ((dx, dy, pr) in puffs) {
        val cx = mid + dx * scale
        val cy = mid + dy * scale
        val rad = pr * scale
        val pPaint = radialFillShader(
            cx,
            cy,
            rad,
            listOf(
                0f to ink.copy(alpha = 0.88f),
                0.55f to ink.copy(alpha = 0.48f),
                1f to Color.Transparent,
            ),
        )
        canvas.drawCircle(Offset(cx, cy), rad, pPaint)
    }
    return bmp
}

private fun buildSnowAtlas(pal: SeasonalPalette): SnowAtlas {
    val size = 72
    val ink = pal.snowInk
    val cool = pal.particleColors.getOrElse(2) { pal.ribbonGlow }
    val mid = size * 0.5f

    val fluffy1 = makeClumpBitmap(
        size,
        ink,
        cool,
        listOf(
            Triple(0f, 0f, 12f),
            Triple(-8f, -5f, 9f),
            Triple(8f, -3f, 10f),
            Triple(-4f, 8f, 9f),
            Triple(7f, 7f, 8f),
            Triple(0f, -9f, 7f),
        ),
    )
    val fluffy2 = makeClumpBitmap(
        size,
        ink,
        cool,
        listOf(
            Triple(0f, 0f, 11f),
            Triple(-7f, 4f, 10f),
            Triple(7f, -5f, 9f),
            Triple(-5f, -7f, 8f),
            Triple(9f, 4f, 8f),
            Triple(1f, 10f, 7f),
        ),
    )

    val mist = ImageBitmap(size, size).also { bmp ->
        val canvas = ComposeImageCanvas(bmp)
        val g = radialFillShader(
            mid,
            mid,
            size * 0.46f,
            listOf(
                0f to ink.copy(alpha = 0.92f),
                0.32f to ink.copy(alpha = 0.52f),
                0.70f to cool.copy(alpha = 0.14f),
                1f to Color.Transparent,
            ),
        )
        canvas.drawCircle(Offset(mid, mid), size * 0.46f, g)
    }

    val dendrite = ImageBitmap(size, size).also { bmp ->
        val canvas = ComposeImageCanvas(bmp)
        val halo = radialFillShader(
            mid,
            mid,
            size * 0.45f,
            listOf(0f to ink.copy(alpha = 0.50f), 0.45f to cool.copy(alpha = 0.16f), 1f to Color.Transparent),
        )
        canvas.drawCircle(Offset(mid, mid), size * 0.45f, halo)

        val armStroke = Paint().apply {
            isAntiAlias = true
            color = ink.copy(alpha = 0.94f)
            style = PaintingStyle.Stroke
            strokeCap = StrokeCap.Round
            strokeJoin = StrokeJoin.Round
            strokeWidth = 1.6f
        }
        val twigStroke = Paint().apply {
            isAntiAlias = true
            color = ink.copy(alpha = 0.88f)
            style = PaintingStyle.Stroke
            strokeCap = StrokeCap.Round
            strokeWidth = 1.15f
        }
        val armLen = size * 0.36f
        val branches = listOf(0.42f to 0.25f, 0.68f to 0.20f, 0.86f to 0.11f)
        for (i in 0 until 6) {
            val theta = (i * PI / 3.0).toFloat()
            val dirX = sin(theta)
            val dirY = -cos(theta)
            canvas.drawLine(Offset(mid, mid), Offset(mid + dirX * armLen, mid + dirY * armLen), armStroke)
            for ((ratio, bFrac) in branches) {
                val bx = mid + dirX * (armLen * ratio)
                val by = mid + dirY * (armLen * ratio)
                val bl = armLen * bFrac
                for (sign in listOf(-1f, 1f)) {
                    val bAngle = theta + sign * (PI / 4.0).toFloat()
                    canvas.drawLine(
                        Offset(bx, by),
                        Offset(bx + sin(bAngle) * bl, by - cos(bAngle) * bl),
                        twigStroke,
                    )
                }
            }
        }
        val hexPath = Path().apply {
            for (i in 0 until 6) {
                val a = (i * PI / 3.0).toFloat()
                val px = mid + cos(a) * 3.8f
                val py = mid + sin(a) * 3.8f
                if (i == 0) moveTo(px, py) else lineTo(px, py)
            }
            close()
        }
        canvas.drawPath(hexPath, Paint().apply { isAntiAlias = true; color = ink.copy(alpha = 0.96f) })
    }

    val plate = ImageBitmap(size, size).also { bmp ->
        val canvas = ComposeImageCanvas(bmp)
        val halo = radialFillShader(
            mid,
            mid,
            size * 0.42f,
            listOf(0f to ink.copy(alpha = 0.42f), 0.60f to cool.copy(alpha = 0.15f), 1f to Color.Transparent),
        )
        canvas.drawCircle(Offset(mid, mid), size * 0.42f, halo)

        val outer = Path().apply {
            for (i in 0 until 6) {
                val a = (i * PI / 3.0).toFloat()
                val px = mid + cos(a) * 16f
                val py = mid + sin(a) * 16f
                if (i == 0) moveTo(px, py) else lineTo(px, py)
            }
            close()
        }
        canvas.drawPath(outer, Paint().apply { isAntiAlias = true; color = ink.copy(alpha = 0.62f) })
        canvas.drawPath(outer, Paint().apply { isAntiAlias = true; style = PaintingStyle.Stroke; strokeWidth = 1.4f; color = ink.copy(alpha = 0.92f) })

        val inner = Path().apply {
            for (i in 0 until 6) {
                val a = (i * PI / 3.0).toFloat()
                val px = mid + cos(a) * 9.5f
                val py = mid + sin(a) * 9.5f
                if (i == 0) moveTo(px, py) else lineTo(px, py)
            }
            close()
        }
        canvas.drawPath(inner, Paint().apply { isAntiAlias = true; style = PaintingStyle.Stroke; strokeWidth = 0.9f; color = cool.copy(alpha = 0.85f) })
    }

    return SnowAtlas(fluffy1, fluffy2, mist, dendrite, plate)
}

/* ---------- Simulation Models ---------- */

private class WindRibbon(
    var yBase: Float,
    val ampNorm: Float,
    val freq: Float,
    var phase: Float,
    val speed: Float,
    var head: Float,
    val widthDp: Float,
)

private class GrowingBloom(
    val xNorm: Float,
    val yNorm: Float,
    val maxRDp: Float,
    val rotDeg: Float,
    var age: Float,
    val growDur: Float = 1.3f,
    val holdDur: Float = 2.6f,
    val fadeDur: Float = 1.4f,
)

private class MistPuff(
    var xPx: Float,
    var yPx: Float,
    var vxPx: Float,
    var vyPx: Float,
    val rPx: Float,
    val maxRPx: Float,
    val alpha: Float,
    var life: Float = 0f,
    val maxLife: Float = 0.5f,
)

private class SimParticle {
    var xPx = 0f
    var yPx = 0f
    var vxPx = 0f
    var vyPx = 0f
    var radiusPx = 4f
    var alpha = 0.7f
    var colorIdx = 0
    var kind = SnowKind.FLUFFY_1
    var depth = 0.5f
    var phase = 0f
    var rotDeg = 0f
    var vRotDeg = 0f
    var tumble = 0f
    var vTumble = 0f
    var bouncesLeft = 0
    var stillTimer = 0f
    var temp = false

    fun reset(season: SeasonalTheme, w: Float, h: Float, density: Float, atTop: Boolean) {
        depth = 0.2f + Random.nextFloat() * 0.85f
        colorIdx = Random.nextInt(3)
        phase = Random.nextFloat() * (2f * PI.toFloat())
        rotDeg = Random.nextFloat() * 360f
        tumble = Random.nextFloat() * (2f * PI.toFloat())
        stillTimer = 0f
        temp = false

        when (season) {
            SeasonalTheme.CHRISTMAS -> {
                val roll = Random.nextFloat()
                kind = when {
                    depth > 0.85f && roll > 0.72f -> SnowKind.BOKEH
                    roll < 0.28f -> SnowKind.FLUFFY_1
                    roll < 0.56f -> SnowKind.FLUFFY_2
                    roll < 0.72f -> SnowKind.MIST
                    roll < 0.86f -> SnowKind.DENDRITE
                    else -> SnowKind.PLATE
                }
                val rDp = when (kind) {
                    SnowKind.BOKEH -> 8f + Random.nextFloat() * 7f
                    SnowKind.DENDRITE, SnowKind.PLATE -> 3.6f + depth * 4.8f
                    else -> 2.1f + depth * 4.2f
                }
                radiusPx = rDp * density
                xPx = Random.nextFloat() * w
                yPx = if (atTop) -14f * density - Random.nextFloat() * 60f * density else Random.nextFloat() * max(100f, h - 30f * density)
                vxPx = (Random.nextFloat() - 0.5f) * 14f * density
                vyPx = (18f + depth * 42f) * density
                alpha = if (kind == SnowKind.BOKEH) 0.16f + Random.nextFloat() * 0.12f else 0.52f + depth * 0.42f
                vRotDeg = (Random.nextFloat() - 0.5f) * 55f
                vTumble = 0.7f + Random.nextFloat() * 1.4f
                bouncesLeft = if (kind == SnowKind.BOKEH) 0 else 2
            }
            SeasonalTheme.HARI_RAYA -> {
                kind = if (Random.nextFloat() < 0.38f) SnowKind.STAR else SnowKind.SPARK
                radiusPx = (if (kind == SnowKind.STAR) 2.5f + depth * 2.4f else 1.3f + depth * 1.9f) * density
                xPx = Random.nextFloat() * w
                yPx = if (atTop) h + 12f * density + Random.nextFloat() * 30f * density else Random.nextFloat() * h
                vxPx = (Random.nextFloat() - 0.5f) * 10f * density
                vyPx = -(9f + depth * 20f) * density
                alpha = 0.36f + depth * 0.42f
                vRotDeg = (Random.nextFloat() - 0.5f) * 32f
                vTumble = 0f
                bouncesLeft = 0
            }
            SeasonalTheme.CHINESE_NEW_YEAR -> {
                kind = if (Random.nextFloat() < 0.55f) SnowKind.PETAL else SnowKind.SPARK
                radiusPx = (if (kind == SnowKind.PETAL) 2.9f + depth * 3.4f else 1.4f + depth * 1.8f) * density
                xPx = if (atTop) -18f * density else Random.nextFloat() * w
                yPx = if (atTop) Random.nextFloat() * h * 0.65f else Random.nextFloat() * h
                vxPx = (14f + depth * 24f) * density
                vyPx = (10f + depth * 18f) * density
                alpha = 0.42f + depth * 0.38f
                vRotDeg = (Random.nextFloat() - 0.5f) * 75f
                vTumble = 1.1f
                bouncesLeft = 0
            }
            SeasonalTheme.DEEPAVALI, SeasonalTheme.NORMAL -> {
                kind = if (Random.nextFloat() < 0.30f) SnowKind.STAR else SnowKind.SPARK
                radiusPx = (if (kind == SnowKind.STAR) 2.4f + depth * 2.3f else 1.4f + depth * 2.0f) * density
                xPx = Random.nextFloat() * w
                yPx = if (atTop) h + 12f * density + Random.nextFloat() * 25f * density else Random.nextFloat() * h
                vxPx = (Random.nextFloat() - 0.5f) * 12f * density
                vyPx = -(11f + depth * 22f) * density
                alpha = 0.38f + depth * 0.44f
                vRotDeg = (Random.nextFloat() - 0.5f) * 36f
                vTumble = 0f
                bouncesLeft = 0
            }
        }
    }
}

private class GroundGlitter(val col: Int, val phase: Float, val speed: Float, val rDp: Float)

private class SeasonalEngineState(val season: SeasonalTheme) {
    var initializedSize = Size.Zero
    var density = 1f
    val particles = ArrayList<SimParticle>(90)
    val mistPuffs = ArrayList<MistPuff>(44)
    val blooms = ArrayList<GrowingBloom>(10)
    val glitters = ArrayList<GroundGlitter>(18)
    val ribbons = listOf(
        WindRibbon(0.14f, 0.036f, 1.35f, 0.4f, 0.14f, 0.15f, 1.2f),
        WindRibbon(0.84f, 0.032f, 1.65f, 2.3f, 0.11f, -0.25f, 1.1f),
    )
    var colWidthPx = 8f
    var cols = 0
    var snowHeight = FloatArray(0)
    var snowTarget = FloatArray(0)
    var totalElapsed = 0f
    var nextBloomIn = 2.6f
    var cornerCursor = 0

    private val anchors = listOf(
        0.13f to 0.17f,
        0.87f to 0.17f,
        0.12f to 0.83f,
        0.88f to 0.83f,
    )

    fun ensureViewport(w: Float, h: Float, pxPerDp: Float) {
        if (w <= 1f || h <= 1f) return
        val newCols = ceil(w / (4f * pxPerDp)).toInt() + 2
        if (initializedSize.width == w && initializedSize.height == h && cols == newCols) return

        density = pxPerDp
        colWidthPx = 4f * pxPerDp
        initializedSize = Size(w, h)
        cols = newCols
        snowHeight = FloatArray(cols)
        snowTarget = FloatArray(cols)

        if (season == SeasonalTheme.CHRISTMAS) {
            for (c in 0 until cols) {
                val u = c.toFloat() / max(1, cols - 1)
                val edgeSlope = cos(u * 2f * PI.toFloat()) * 3.5f * pxPerDp
                val base = (5f * pxPerDp) + edgeSlope +
                    sin(u * 3.2f * PI.toFloat()) * 2.6f * pxPerDp +
                    cos(u * 7.1f * PI.toFloat()) * 1.1f * pxPerDp
                val clamped = max(2f * pxPerDp, base)
                snowHeight[c] = clamped
                snowTarget[c] = clamped
            }
        }

        if (particles.isEmpty()) {
            val count = if (season == SeasonalTheme.CHRISTMAS) 52 else 34
            repeat(count) {
                particles.add(SimParticle().apply { reset(season, w, h, pxPerDp, atTop = false) })
            }
            glitters.clear()
            repeat(16) {
                glitters.add(
                    GroundGlitter(
                        col = Random.nextInt(max(1, cols)),
                        phase = Random.nextFloat() * 6.28f,
                        speed = 2.2f + Random.nextFloat() * 2.8f,
                        rDp = 0.8f + Random.nextFloat() * 0.8f,
                    ),
                )
            }
            if (blooms.isEmpty()) {
                blooms.add(GrowingBloom(0.13f, 0.17f, 34f, 12f, age = 0.3f))
            }
        }
    }

    fun triggerBurst() {
        if (blooms.size > 7) blooms.removeAt(0)
        blooms.add(GrowingBloom(0.14f, 0.18f, 40f, Random.nextFloat() * 180f, age = 0f))
        if (blooms.size > 7) blooms.removeAt(0)
        blooms.add(GrowingBloom(0.86f, 0.18f, 40f, Random.nextFloat() * 180f, age = 0f))
        ribbons.forEachIndexed { idx, r -> r.head = if (idx == 0) 0.05f else -0.15f }

        val w = initializedSize.width
        val h = initializedSize.height
        if (w <= 1f || h <= 1f || particles.size >= 88) return
        repeat(12) {
            particles.add(
                SimParticle().apply {
                    reset(season, w, h, density, atTop = true)
                    temp = true
                    xPx = w * (0.20f + Random.nextFloat() * 0.60f)
                    yPx = if (season == SeasonalTheme.HARI_RAYA || season == SeasonalTheme.DEEPAVALI) {
                        h * 0.75f
                    } else {
                        h * 0.18f
                    }
                    vxPx = (Random.nextFloat() - 0.5f) * 88f * density
                    vyPx = if (season == SeasonalTheme.CHRISTMAS) {
                        (12f + Random.nextFloat() * 34f) * density
                    } else {
                        -(24f + Random.nextFloat() * 52f) * density
                    }
                },
            )
        }
    }

    private fun depositSnow(xPx: Float, amountPx: Float) {
        if (cols <= 0) return
        val cCenter = (xPx / colWidthPx).roundToInt()
        val cap = min(36f * density, initializedSize.height * 0.065f)
        for (dc in -3..3) {
            val col = cCenter + dc
            if (col in 0 until cols) {
                val weight = exp(-(dc * dc) / 3.2f)
                snowTarget[col] = min(cap, snowTarget[col] + amountPx * weight)
            }
        }
    }

    private fun relaxSnow() {
        if (cols < 3) return
        val stepDiff = 1.4f * density
        repeat(2) {
            for (c in 1 until cols - 1) {
                val diffL = snowTarget[c] - snowTarget[c - 1]
                val diffR = snowTarget[c] - snowTarget[c + 1]
                if (diffL > stepDiff) {
                    val flow = (diffL - stepDiff) * 0.25f
                    snowTarget[c] -= flow
                    snowTarget[c - 1] += flow
                }
                if (diffR > stepDiff) {
                    val flow = (diffR - stepDiff) * 0.25f
                    snowTarget[c] -= flow
                    snowTarget[c + 1] += flow
                }
                snowHeight[c] += (snowTarget[c] - snowHeight[c]) * 0.20f
            }
            snowHeight[0] += (snowTarget[0] - snowHeight[0]) * 0.20f
            snowHeight[cols - 1] += (snowTarget[cols - 1] - snowHeight[cols - 1]) * 0.20f
        }
    }

    fun step(dtRaw: Float) {
        val dt = dtRaw.coerceIn(0f, 0.05f)
        totalElapsed += dt
        val w = initializedSize.width
        val h = initializedSize.height
        if (w <= 1f || h <= 1f) return

        // Ribbons
        for (rb in ribbons) {
            rb.head += rb.speed * dt
            if (rb.head > 1.38f) {
                rb.head = -0.35f
                rb.yBase = if (rb.yBase < 0.5f) 0.11f + Random.nextFloat() * 0.09f else 0.80f + Random.nextFloat() * 0.07f
                rb.phase = Random.nextFloat() * (2f * PI.toFloat())
            }
        }

        // Blooms
        nextBloomIn -= dt
        if (nextBloomIn <= 0f) {
            val (ax, ay) = anchors[cornerCursor % anchors.size]
            cornerCursor++
            if (blooms.size > 7) blooms.removeAt(0)
            blooms.add(
                GrowingBloom(
                    xNorm = ax + (Random.nextFloat() - 0.5f) * 0.03f,
                    yNorm = ay + (Random.nextFloat() - 0.5f) * 0.04f,
                    maxRDp = 28f + Random.nextFloat() * 14f,
                    rotDeg = Random.nextFloat() * 360f,
                    age = 0f,
                ),
            )
            nextBloomIn = 3.2f + Random.nextFloat() * 2.2f
        }
        val blIter = blooms.iterator()
        while (blIter.hasNext()) {
            val b = blIter.next()
            b.age += dt
            if (b.age >= b.growDur + b.holdDur + b.fadeDur) blIter.remove()
        }

        // Mist puffs
        val mIter = mistPuffs.iterator()
        while (mIter.hasNext()) {
            val m = mIter.next()
            m.life += dt
            m.xPx += m.vxPx * dt
            m.yPx += m.vyPx * dt
            m.vxPx *= 0.92f
            m.vyPx += 12f * density * dt
            if (m.life >= m.maxLife) mIter.remove()
        }

        // Particles + Snow bounce + Heightfield gather
        var idx = particles.size - 1
        while (idx >= 0) {
            val p = particles[idx]
            val windX = (sin(totalElapsed * 0.52f + p.yPx * 0.004f + p.xPx * 0.002f) * 14f +
                cos(totalElapsed * 0.28f + p.phase) * 6f) * density

            if (season == SeasonalTheme.CHRISTMAS) {
                p.vxPx += (windX * (0.4f + p.depth * 0.5f) - p.vxPx) * dt * 1.4f
                p.vyPx = min((22f + p.depth * 48f) * density, p.vyPx + 12f * p.depth * density * dt)
                p.xPx += p.vxPx * dt
                p.yPx += p.vyPx * dt
                p.rotDeg += p.vRotDeg * dt
                p.tumble += p.vTumble * dt

                val col = (p.xPx / colWidthPx).roundToInt().coerceIn(0, max(0, cols - 1))
                val groundY = h - (snowHeight.getOrNull(col) ?: 0f)

                if (p.kind != SnowKind.BOKEH && p.yPx + p.radiusPx * 0.6f >= groundY) {
                    p.yPx = groundY - p.radiusPx * 0.6f
                    if (p.bouncesLeft > 0 && p.vyPx > 22f * density) {
                        p.vyPx = -p.vyPx * (0.28f + Random.nextFloat() * 0.16f)
                        p.vxPx += (Random.nextFloat() - 0.5f) * 44f * density
                        p.bouncesLeft -= 1
                        p.radiusPx = max(1.5f * density, p.radiusPx * 0.88f)
                        p.stillTimer = 0f

                        if (mistPuffs.size < 36) {
                            repeat(2) {
                                mistPuffs.add(
                                    MistPuff(
                                        xPx = p.xPx + (Random.nextFloat() - 0.5f) * 4f * density,
                                        yPx = groundY - density,
                                        vxPx = (Random.nextFloat() - 0.5f) * 26f * density,
                                        vyPx = -(8f + Random.nextFloat() * 14f) * density,
                                        rPx = 1.8f * density,
                                        maxRPx = (7f + Random.nextFloat() * 5f) * density,
                                        alpha = 0.42f,
                                        maxLife = 0.45f + Random.nextFloat() * 0.20f,
                                    ),
                                )
                            }
                        }
                    } else {
                        p.vyPx *= 0.45f
                        p.vxPx *= 0.84f
                        if (abs(p.vyPx) < 18f * density && abs(p.vxPx) < 26f * density) {
                            p.stillTimer += dt
                        }
                        if (p.stillTimer >= 0.18f) {
                            depositSnow(p.xPx, min(1.6f * density, p.radiusPx * 0.22f))
                            if (p.temp) {
                                particles.removeAt(idx)
                            } else {
                                p.reset(season, w, h, density, atTop = true)
                            }
                            idx--
                            continue
                        }
                    }
                }

                if (p.xPx < -30f * density) p.xPx = w + 25f * density
                if (p.xPx > w + 30f * density) p.xPx = -25f * density
                if (p.yPx > h + 24f * density) {
                    if (p.temp) particles.removeAt(idx) else p.reset(season, w, h, density, atTop = true)
                }
            } else {
                p.xPx += (p.vxPx + windX * 0.35f) * dt
                p.yPx += p.vyPx * dt
                p.rotDeg += p.vRotDeg * dt
                p.tumble += p.vTumble * dt

                val out = p.yPx < -30f * density || p.yPx > h + 30f * density ||
                    p.xPx < -30f * density || p.xPx > w + 30f * density
                if (out) {
                    if (p.temp) particles.removeAt(idx) else p.reset(season, w, h, density, atTop = true)
                }
            }
            idx--
        }

        if (season == SeasonalTheme.CHRISTMAS) {
            relaxSnow()
        }
    }
}

/** Behind-content Frozen-grade ambient canvas (pointer-transparent, animation-scale aware). */
@Composable
fun SeasonalOverlay(
    season: SeasonalTheme,
    modifier: Modifier = Modifier,
    burstTrigger: Int = 0,
) {
    if (season == SeasonalTheme.NORMAL) return
    val context = LocalContext.current
    val animationsEnabled = remember {
        val scale = try {
            Settings.Global.getFloat(context.contentResolver, Settings.Global.ANIMATOR_DURATION_SCALE, 1f)
        } catch (_: Throwable) {
            1f
        }
        scale > 0f
    }
    if (!animationsEnabled) return

    val activePalette = LocalSeasonalColors.current
    val atlas = remember(activePalette.snowInk, activePalette.particleColors.getOrNull(2)) {
        buildSnowAtlas(activePalette)
    }
    val engine = remember(season) { SeasonalEngineState(season) }
    var frameNanos by remember(season) { mutableLongStateOf(-1L) }

    LaunchedEffect(burstTrigger, season) {
        if (burstTrigger > 0) {
            engine.triggerBurst()
        }
    }

    LaunchedEffect(season) {
        var lastNanos = 0L
        val minFrameIntervalNanos = 33_333_333L // ~30 fps keeps battery impact low on older devices
        while (true) {
            withFrameNanos { now ->
                if (lastNanos == 0L) {
                    lastNanos = now
                    frameNanos = now
                } else if (now - lastNanos >= minFrameIntervalNanos) {
                    val dt = (now - lastNanos) / 1_000_000_000f
                    engine.step(dt)
                    lastNanos = now
                    frameNanos = now
                }
            }
        }
    }

    Canvas(modifier = modifier.fillMaxSize()) {
        if (frameNanos == -1L) return@Canvas
        val w = size.width
        val h = size.height
        engine.ensureViewport(w, h, density)
        val t = engine.totalElapsed

        // Layer 1: Aurora Curtains
        drawAuroraCurtains(w, h, t, activePalette, season)

        // Layer 2: Perimeter Magic Wind Ribbons
        drawMagicRibbons(engine.ribbons, w, h, t, activePalette, season)

        // Layer 3: Real-Time Growing Crystal & Festival Blooms
        for (bloom in engine.blooms) {
            drawGrowingCrystalBloom(bloom, w, h, activePalette, season, density)
        }

        // Layer 4: Multi-Archetype Particles & 5-Sprite Snow
        val pColors = activePalette.particleColors
        for (p in engine.particles) {
            val c = pColors[p.colorIdx % max(1, pColors.size)]
            val tw = if (season == SeasonalTheme.HARI_RAYA || season == SeasonalTheme.DEEPAVALI) {
                0.72f + 0.28f * sin(t * 2.4f + p.phase)
            } else {
                1f
            }
            val effAlpha = (p.alpha * tw).coerceIn(0f, 1f)
            val center = Offset(p.xPx, p.yPx)

            if (season == SeasonalTheme.CHRISTMAS) {
                if (p.kind == SnowKind.BOKEH) {
                    drawCircle(
                        brush = Brush.radialGradient(
                            0f to c.copy(alpha = effAlpha * 0.9f),
                            0.55f to c.copy(alpha = effAlpha * 0.35f),
                            1f to Color.Transparent,
                            center = center,
                            radius = p.radiusPx,
                        ),
                        radius = p.radiusPx,
                        center = center,
                    )
                } else {
                    val bmp = when (p.kind) {
                        SnowKind.FLUFFY_1 -> atlas.fluffy1
                        SnowKind.FLUFFY_2 -> atlas.fluffy2
                        SnowKind.MIST -> atlas.mist
                        SnowKind.DENDRITE -> atlas.dendrite
                        SnowKind.PLATE -> atlas.plate
                        else -> atlas.mist
                    }
                    val sz = (p.radiusPx * 3.1f).roundToInt().coerceAtLeast(4)
                    val tumbleY = if (p.kind == SnowKind.DENDRITE || p.kind == SnowKind.PLATE) {
                        abs(cos(p.tumble)).coerceAtLeast(0.28f)
                    } else {
                        1f
                    }
                    withTransform({
                        translate(p.xPx, p.yPx)
                        rotate(p.rotDeg, pivot = Offset.Zero)
                        scale(1f, tumbleY, pivot = Offset.Zero)
                    }) {
                        drawImage(
                            image = bmp,
                            dstOffset = IntOffset(-sz / 2, -sz / 2),
                            dstSize = IntSize(sz, sz),
                            alpha = effAlpha,
                        )
                    }
                }
            } else {
                when (p.kind) {
                    SnowKind.STAR -> drawEightPointStar(center, p.radiusPx * 1.4f, p.rotDeg, c.copy(alpha = effAlpha))
                    SnowKind.PETAL -> {
                        val ty = abs(cos(p.tumble)).coerceAtLeast(0.32f)
                        withTransform({
                            translate(p.xPx, p.yPx)
                            rotate(p.rotDeg, pivot = Offset.Zero)
                            scale(1f, ty, pivot = Offset.Zero)
                        }) {
                            drawOval(
                                color = c.copy(alpha = effAlpha),
                                topLeft = Offset(-p.radiusPx * 1.15f, -p.radiusPx * 0.55f),
                                size = Size(p.radiusPx * 2.3f, p.radiusPx * 1.1f),
                            )
                        }
                    }
                    else -> {
                        val glowR = p.radiusPx * 2.1f
                        drawCircle(
                            brush = Brush.radialGradient(
                                0f to activePalette.sparkColor.copy(alpha = effAlpha),
                                0.5f to c.copy(alpha = effAlpha * 0.45f),
                                1f to Color.Transparent,
                                center = center,
                                radius = glowR,
                            ),
                            radius = glowR,
                            center = center,
                        )
                    }
                }
            }
        }

        // Layer 5: Impact Powder Mist Puffs & Rest-to-Gather Snowpack
        for (m in engine.mistPuffs) {
            val prog = (m.life / m.maxLife).coerceIn(0f, 1f)
            val curR = m.rPx + (m.maxRPx - m.rPx) * prog
            val a = m.alpha * (1f - prog)
            drawCircle(
                brush = Brush.radialGradient(
                    0f to activePalette.snowTop.copy(alpha = a),
                    1f to Color.Transparent,
                    center = Offset(m.xPx, m.yPx),
                    radius = curR,
                ),
                radius = curR,
                center = Offset(m.xPx, m.yPx),
            )
        }

        if (season == SeasonalTheme.CHRISTMAS) {
            drawSnowpack(w, h, engine, activePalette, t, density)
        } else {
            val floorH = 42f * density
            drawRect(
                brush = Brush.verticalGradient(
                    0f to Color.Transparent,
                    1f to activePalette.glowColor.copy(alpha = if (activePalette.isDark) 0.14f else 0.12f),
                    startY = h - floorH,
                    endY = h,
                ),
                topLeft = Offset(0f, h - floorH),
                size = Size(w, floorH),
            )
        }
    }
}

/* ---------- Compositing Layers Helpers ---------- */

private fun DrawScope.drawAuroraCurtains(
    w: Float,
    h: Float,
    t: Float,
    pal: SeasonalPalette,
    season: SeasonalTheme,
) {
    if (pal.auroraColors.isEmpty()) return
    val baseOpacity = if (season == SeasonalTheme.CHRISTMAS) {
        if (pal.isDark) 0.16f else 0.14f
    } else {
        if (pal.isDark) 0.12f else 0.11f
    }
    val blend = if (pal.isDark) BlendMode.Plus else BlendMode.SrcOver
    val step = max(18f, w / 24f)

    for (band in 0 until 3) {
        val col = pal.auroraColors[band % pal.auroraColors.size]
        val yBase = h * (0.08f + band * 0.075f)
        val amp = h * (0.04f + band * 0.015f)
        val curtainH = h * (0.28f + band * 0.05f)
        val path = Path().apply {
            moveTo(-20f, yBase)
            var x = 0f
            while (x <= w + step) {
                val y = yBase +
                    sin(x * 0.0042f + t * (0.35f + band * 0.08f) + band * 1.4f) * amp +
                    cos(x * 0.0085f - t * 0.25f + band) * (amp * 0.42f)
                lineTo(x, y)
                x += step
            }
            lineTo(w + 20f, yBase + curtainH)
            lineTo(-20f, yBase + curtainH)
            close()
        }
        val aMid = (baseOpacity * (1f - band * 0.16f)).coerceIn(0f, 1f)
        drawPath(
            path = path,
            brush = Brush.verticalGradient(
                0f to Color.Transparent,
                0.28f to col.copy(alpha = aMid),
                0.68f to col.copy(alpha = aMid * 0.42f),
                1f to Color.Transparent,
                startY = yBase - amp,
                endY = yBase + curtainH,
            ),
            blendMode = blend,
        )
    }
}

private fun DrawScope.drawMagicRibbons(
    ribbons: List<WindRibbon>,
    w: Float,
    h: Float,
    t: Float,
    pal: SeasonalPalette,
    season: SeasonalTheme,
) {
    val blend = if (pal.isDark) BlendMode.Plus else BlendMode.SrcOver
    val seasonScale = if (season == SeasonalTheme.CHRISTMAS) 0.55f else 1f
    val segs = 32
    val tailSpan = 0.46f

    for (rb in ribbons) {
        val amp = rb.ampNorm * h
        val pts = ArrayList<Offset>(segs + 1)
        for (i in 0..segs) {
            val f = i.toFloat() / segs
            val u = rb.head - (1f - f) * tailSpan
            val x = u * w
            val y = rb.yBase * h +
                sin(u * 2f * PI.toFloat() * rb.freq + t * 0.85f + rb.phase) * amp +
                cos(u * 3.1f * PI.toFloat() - t * 0.55f) * (amp * 0.38f)
            pts.add(Offset(x, y))
        }
        val p0 = pts.first()
        val pLast = pts.last()
        val fullPath = Path().apply {
            pts.forEachIndexed { idx, pt -> if (idx == 0) moveTo(pt.x, pt.y) else lineTo(pt.x, pt.y) }
        }
        val baseW = rb.widthDp.dp.toPx()

        drawPath(
            path = fullPath,
            brush = Brush.linearGradient(
                0f to Color.Transparent,
                0.45f to pal.ribbonGlow.copy(alpha = (if (pal.isDark) 0.14f else 0.16f) * seasonScale),
                0.88f to pal.ribbonGlow.copy(alpha = (if (pal.isDark) 0.24f else 0.26f) * seasonScale),
                1f to Color.Transparent,
                start = p0,
                end = pLast,
            ),
            style = Stroke(width = baseW * 6.5f, cap = StrokeCap.Round, join = StrokeJoin.Round),
            blendMode = blend,
        )
        drawPath(
            path = fullPath,
            brush = Brush.linearGradient(
                0f to Color.Transparent,
                0.55f to pal.ribbonCore.copy(alpha = (if (pal.isDark) 0.26f else 0.28f) * seasonScale),
                0.92f to pal.ribbonCore.copy(alpha = (if (pal.isDark) 0.52f else 0.45f) * seasonScale),
                1f to Color.Transparent,
                start = p0,
                end = pLast,
            ),
            style = Stroke(width = baseW * 2.0f, cap = StrokeCap.Round, join = StrokeJoin.Round),
            blendMode = blend,
        )

        val coreStart = (segs * 0.55f).toInt()
        val corePath = Path().apply {
            for (i in coreStart..segs) {
                val pt = pts[i]
                if (i == coreStart) moveTo(pt.x, pt.y) else lineTo(pt.x, pt.y)
            }
        }
        drawPath(
            path = corePath,
            color = pal.sparkColor.copy(alpha = (if (pal.isDark) 0.62f else 0.45f) * seasonScale),
            style = Stroke(width = 1.05.dp.toPx(), cap = StrokeCap.Round),
            blendMode = blend,
        )

        if (pLast.x > -10f && pLast.x < w + 10f) {
            val flareR = 13.dp.toPx()
            drawCircle(
                brush = Brush.radialGradient(
                    0f to pal.sparkColor.copy(alpha = (if (pal.isDark) 0.72f else 0.55f) * seasonScale),
                    0.45f to pal.ribbonCore.copy(alpha = 0.28f * seasonScale),
                    1f to Color.Transparent,
                    center = pLast,
                    radius = flareR,
                ),
                radius = flareR,
                center = pLast,
                blendMode = blend,
            )
        }
    }
}

private fun DrawScope.drawFractalBranch(
    lenPx: Float,
    progress: Float,
    color: Color,
    alpha: Float,
    strokePx: Float,
    depth: Int,
) {
    if (progress <= 0f || lenPx < 2f) return
    val curLen = lenPx * min(1f, progress)
    drawLine(
        color = color.copy(alpha = alpha),
        start = Offset.Zero,
        end = Offset(0f, -curLen),
        strokeWidth = strokePx,
        cap = StrokeCap.Round,
    )
    if (depth > 0 && progress > 0.35f) {
        val subProg = (progress - 0.35f) / 0.65f
        for ((ratio, subRatio) in listOf(0.46f to 0.38f, 0.74f to 0.24f)) {
            val by = -lenPx * ratio
            if (abs(by) <= curLen) {
                for (dir in listOf(-1f, 1f)) {
                    withTransform({
                        translate(0f, by)
                        rotate(dir * 60f, pivot = Offset.Zero)
                    }) {
                        drawFractalBranch(lenPx * subRatio, subProg, color, alpha * 0.88f, strokePx * 0.72f, depth - 1)
                    }
                }
            }
        }
    }
}

private fun DrawScope.drawGrowingCrystalBloom(
    bloom: GrowingBloom,
    w: Float,
    h: Float,
    pal: SeasonalPalette,
    season: SeasonalTheme,
    density: Float,
) {
    val age = bloom.age
    val growth: Float
    val alphaEnv: Float
    when {
        age < bloom.growDur -> {
            val p = age / bloom.growDur
            growth = 1f - (1f - p).pow(3)
            alphaEnv = min(1f, p * 2.2f)
        }
        age < bloom.growDur + bloom.holdDur -> {
            growth = 1f
            alphaEnv = 1f
        }
        else -> {
            val p = (age - bloom.growDur - bloom.holdDur) / bloom.fadeDur
            growth = 1f
            alphaEnv = max(0f, 1f - p)
        }
    }
    if (alphaEnv <= 0.01f) return

    val baseAlpha = alphaEnv * (if (pal.isDark) 0.64f else 0.56f)
    val maxRPx = bloom.maxRDp * density
    val cx = bloom.xNorm * w
    val cy = bloom.yNorm * h
    val haloR = max(4f, maxRPx * growth * 1.18f)

    withTransform({
        translate(cx, cy)
        rotate(bloom.rotDeg, pivot = Offset.Zero)
    }) {
        drawCircle(
            brush = Brush.radialGradient(
                0f to pal.ribbonGlow.copy(alpha = baseAlpha * 0.22f),
                0.65f to pal.ribbonCore.copy(alpha = baseAlpha * 0.07f),
                1f to Color.Transparent,
                center = Offset.Zero,
                radius = haloR,
            ),
            radius = haloR,
            center = Offset.Zero,
        )

        when (season) {
            SeasonalTheme.CHRISTMAS -> {
                for (i in 0 until 6) {
                    rotate(i * 60f, pivot = Offset.Zero) {
                        drawFractalBranch(maxRPx, growth, pal.ribbonCore, baseAlpha, 1.55f * density, 2)
                    }
                }
                if (growth > 0.25f) {
                    val pR = maxRPx * 0.26f * min(1f, (growth - 0.25f) / 0.75f)
                    val hex = Path().apply {
                        for (i in 0 until 6) {
                            val a = (i * PI / 3.0 + PI / 6.0).toFloat()
                            val px = cos(a) * pR
                            val py = sin(a) * pR
                            if (i == 0) moveTo(px, py) else lineTo(px, py)
                        }
                        close()
                    }
                    drawPath(hex, color = pal.sparkColor.copy(alpha = baseAlpha * 0.85f), style = Stroke(1.05f * density))
                }
            }
            SeasonalTheme.HARI_RAYA -> {
                val r = maxRPx * growth
                val s = r * 0.68f
                for (k in 0..1) {
                    rotate(k * 45f, pivot = Offset.Zero) {
                        drawRect(
                            color = pal.ribbonCore.copy(alpha = baseAlpha),
                            topLeft = Offset(-s, -s),
                            size = Size(s * 2f, s * 2f),
                            style = Stroke(1.25f * density),
                        )
                    }
                }
                if (growth > 0.35f) {
                    drawCircle(
                        color = pal.sparkColor.copy(alpha = baseAlpha * 0.9f),
                        radius = r * 0.35f,
                        center = Offset.Zero,
                        style = Stroke(1.1f * density),
                    )
                }
                drawCircle(color = pal.sparkColor.copy(alpha = baseAlpha), radius = 2.4f * density, center = Offset.Zero)
            }
            SeasonalTheme.CHINESE_NEW_YEAR -> {
                val r = maxRPx * growth
                for (i in 0 until 5) {
                    rotate(i * 72f, pivot = Offset.Zero) {
                        drawOval(
                            color = pal.ribbonGlow.copy(alpha = baseAlpha * 0.18f),
                            topLeft = Offset(-r * 0.25f, -r * 0.98f),
                            size = Size(r * 0.50f, r * 0.96f),
                        )
                        drawOval(
                            color = pal.ribbonCore.copy(alpha = baseAlpha),
                            topLeft = Offset(-r * 0.25f, -r * 0.98f),
                            size = Size(r * 0.50f, r * 0.96f),
                            style = Stroke(1.3f * density),
                        )
                    }
                }
                drawArc(
                    color = pal.sparkColor.copy(alpha = baseAlpha * 0.72f),
                    startAngle = -90f,
                    sweepAngle = 360f * growth,
                    useCenter = false,
                    topLeft = Offset(-r * 0.95f, -r * 0.95f),
                    size = Size(r * 1.9f, r * 1.9f),
                    style = Stroke(1.1f * density, cap = StrokeCap.Round),
                )
            }
            SeasonalTheme.DEEPAVALI, SeasonalTheme.NORMAL -> {
                val r = maxRPx * growth
                for (i in 0 until 12) {
                    rotate(i * 30f, pivot = Offset.Zero) {
                        val petal = Path().apply {
                            moveTo(0f, 0f)
                            quadraticTo(r * 0.2f, -r * 0.45f, 0f, -r * 0.92f)
                            quadraticTo(-r * 0.2f, -r * 0.45f, 0f, 0f)
                            close()
                        }
                        drawPath(petal, color = pal.ribbonGlow.copy(alpha = baseAlpha * 0.15f))
                        drawPath(petal, color = pal.ribbonCore.copy(alpha = baseAlpha), style = Stroke(1.15f * density))
                    }
                }
                drawCircle(
                    color = pal.sparkColor.copy(alpha = baseAlpha * 0.7f),
                    radius = r * 0.36f,
                    center = Offset.Zero,
                    style = Stroke(1.1f * density),
                )
            }
        }
    }
}

private fun DrawScope.drawEightPointStar(center: Offset, radius: Float, angleDeg: Float, color: Color) {
    rotate(angleDeg, pivot = center) {
        val path = Path().apply {
            for (k in 0 until 8) {
                val rad = if (k % 2 == 0) radius else radius * 0.32f
                val a = (k * PI / 4.0).toFloat()
                val px = center.x + cos(a) * rad
                val py = center.y + sin(a) * rad
                if (k == 0) moveTo(px, py) else lineTo(px, py)
            }
            close()
        }
        drawPath(path, color = color)
    }
}

private fun DrawScope.drawSnowpack(
    w: Float,
    h: Float,
    engine: SeasonalEngineState,
    pal: SeasonalPalette,
    t: Float,
    density: Float,
) {
    val cols = engine.cols
    if (cols < 2) return
    val colW = engine.colWidthPx
    val sh = engine.snowHeight
    var minTopY = h - 4f * density

    // Cool receding snow ridge behind foreground drift
    val ridgePath = Path().apply {
        moveTo(0f, h)
        for (c in 0 until cols) {
            val x = c * colW
            val drift = sh[c] * 1.18f + 3f * density + sin(c * 0.14f + 1.2f) * 2.5f * density
            val y = h - drift
            if (y < minTopY) minTopY = y
            lineTo(x, y)
        }
        lineTo(w + colW, h)
        close()
    }
    drawPath(ridgePath, color = pal.snowRidge.copy(alpha = if (pal.isDark) 0.46f else 0.72f))

    // Main snowpack body + crest path
    val crestPath = Path().apply {
        moveTo(0f, h - sh[0])
        for (c in 0 until cols - 1) {
            val x0 = c * colW
            val y0 = h - sh[c]
            val x1 = (c + 1) * colW
            val y1 = h - sh[c + 1]
            quadraticTo(x0, y0, (x0 + x1) * 0.5f, (y0 + y1) * 0.5f)
        }
    }
    val bodyPath = Path().apply {
        addPath(crestPath)
        lineTo(w + colW, h)
        lineTo(0f, h)
        close()
    }
    drawPath(
        path = bodyPath,
        brush = Brush.verticalGradient(
            0f to pal.snowTop.copy(alpha = if (pal.isDark) 0.94f else 0.98f),
            0.45f to pal.snowMid.copy(alpha = if (pal.isDark) 0.88f else 0.95f),
            1f to pal.snowShadow.copy(alpha = if (pal.isDark) 0.84f else 0.90f),
            startY = max(0f, minTopY),
            endY = h,
        ),
    )

    drawPath(
        path = crestPath,
        color = pal.snowTop.copy(alpha = if (pal.isDark) 0.72f else 0.95f),
        style = Stroke(width = 1.3f * density, cap = StrokeCap.Round),
    )

    for (g in engine.glitters) {
        val c = g.col.coerceIn(0, cols - 1)
        val colH = sh[c]
        if (colH < 5f * density) continue
        val tw = max(0f, sin(t * g.speed + g.phase)).pow(7)
        if (tw < 0.08f) continue
        drawCircle(
            color = pal.sparkColor.copy(alpha = tw * 0.75f),
            radius = g.rDp * density * (0.6f + tw * 0.7f),
            center = Offset(c * colW, h - colH * 0.65f),
        )
    }
}

/* ---------- Minimalist Editorial Seasonal Banner ---------- */

@Composable
private fun SeasonalMonogramBadge(
    season: SeasonalTheme,
    accent: Color,
    borderColor: Color,
    bgColor: Color,
) {
    val breathe = rememberInfiniteTransition(label = "monogram_breathe").animateFloat(
        initialValue = 0.95f,
        targetValue = 1.045f,
        animationSpec = infiniteRepeatable(
            animation = tween(durationMillis = 2200),
            repeatMode = RepeatMode.Reverse,
        ),
        label = "breathe",
    )
    Box(
        contentAlignment = Alignment.Center,
        modifier = Modifier
            .size(38.dp)
            .clip(CircleShape)
            .background(bgColor)
            .border(1.dp, borderColor, CircleShape),
    ) {
        Canvas(
            modifier = Modifier
                .size(20.dp)
                .graphicsLayer {
                    scaleX = breathe.value
                    scaleY = breathe.value
                },
        ) {
            val s = Stroke(width = 1.3.dp.toPx(), cap = StrokeCap.Round, join = StrokeJoin.Round)
            val cx = size.width * 0.5f
            val cy = size.height * 0.5f
            val r = size.minDimension * 0.42f
            when (season) {
                SeasonalTheme.CHRISTMAS -> {
                    for (i in 0 until 3) {
                        rotate(i * 60f, pivot = Offset(cx, cy)) {
                            drawLine(accent, Offset(cx, cy - r), Offset(cx, cy + r), strokeWidth = s.width, cap = StrokeCap.Round)
                        }
                    }
                    drawCircle(accent, radius = r * 0.22f, center = Offset(cx, cy), style = s)
                }
                SeasonalTheme.HARI_RAYA -> {
                    drawArc(
                        color = accent,
                        startAngle = 35f,
                        sweepAngle = 250f,
                        useCenter = false,
                        topLeft = Offset(cx - r * 0.85f, cy - r * 0.85f),
                        size = Size(r * 1.7f, r * 1.7f),
                        style = s,
                    )
                    drawLine(accent, Offset(cx + r * 0.42f, cy - r * 0.58f), Offset(cx + r * 0.42f, cy - r * 0.14f), strokeWidth = s.width, cap = StrokeCap.Round)
                    drawLine(accent, Offset(cx + r * 0.20f, cy - r * 0.36f), Offset(cx + r * 0.64f, cy - r * 0.36f), strokeWidth = s.width, cap = StrokeCap.Round)
                }
                SeasonalTheme.CHINESE_NEW_YEAR -> {
                    drawLine(accent, Offset(cx, cy - r), Offset(cx, cy - r * 0.72f), strokeWidth = s.width, cap = StrokeCap.Round)
                    drawRoundRect(
                        color = accent,
                        topLeft = Offset(cx - r * 0.62f, cy - r * 0.72f),
                        size = Size(r * 1.24f, r * 1.44f),
                        cornerRadius = androidx.compose.ui.geometry.CornerRadius(r * 0.6f, r * 0.6f),
                        style = s,
                    )
                    drawLine(accent, Offset(cx, cy - r * 0.72f), Offset(cx, cy + r * 0.72f), strokeWidth = s.width * 0.8f)
                }
                SeasonalTheme.DEEPAVALI, SeasonalTheme.NORMAL -> {
                    val flame = Path().apply {
                        moveTo(cx, cy - r * 0.92f)
                        quadraticTo(cx + r * 0.36f, cy - r * 0.28f, cx, cy - r * 0.05f)
                        quadraticTo(cx - r * 0.36f, cy - r * 0.28f, cx, cy - r * 0.92f)
                        close()
                    }
                    drawPath(flame, color = accent, style = s)
                    val bowl = Path().apply {
                        moveTo(cx - r * 0.85f, cy + r * 0.18f)
                        quadraticTo(cx, cy + r * 0.98f, cx + r * 0.85f, cy + r * 0.18f)
                        close()
                    }
                    drawPath(bowl, color = accent, style = s)
                }
            }
        }
    }
}

/** Quiet minimalist editorial greeting banner shown above the Home hero during seasonal themes. */
@Composable
fun SeasonalGreetingBanner(
    onCelebrate: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val season = LocalSeasonalTheme.current
    if (season == SeasonalTheme.NORMAL) return
    val palette = LocalSeasonalColors.current

    val title = when (season) {
        SeasonalTheme.CHRISTMAS -> stringResource(R.string.season_banner_christmas_title)
        SeasonalTheme.HARI_RAYA -> stringResource(R.string.season_banner_raya_title)
        SeasonalTheme.CHINESE_NEW_YEAR -> stringResource(R.string.season_banner_cny_title)
        SeasonalTheme.DEEPAVALI -> stringResource(R.string.season_banner_deepavali_title)
        SeasonalTheme.NORMAL -> ""
    }
    val subtitle = when (season) {
        SeasonalTheme.CHRISTMAS -> stringResource(R.string.season_banner_christmas_sub)
        SeasonalTheme.HARI_RAYA -> stringResource(R.string.season_banner_raya_sub)
        SeasonalTheme.CHINESE_NEW_YEAR -> stringResource(R.string.season_banner_cny_sub)
        SeasonalTheme.DEEPAVALI -> stringResource(R.string.season_banner_deepavali_sub)
        SeasonalTheme.NORMAL -> ""
    }
    val seasonLabel = when (season) {
        SeasonalTheme.CHRISTMAS -> stringResource(R.string.season_christmas)
        SeasonalTheme.HARI_RAYA -> stringResource(R.string.season_hari_raya)
        SeasonalTheme.CHINESE_NEW_YEAR -> stringResource(R.string.season_chinese_new_year)
        SeasonalTheme.DEEPAVALI -> stringResource(R.string.season_deepavali)
        SeasonalTheme.NORMAL -> ""
    }
    val celebrateLabel = stringResource(R.string.season_celebrate)

    OutlinedCard(
        modifier = modifier
            .fillMaxWidth()
            .semantics { contentDescription = seasonLabel },
        shape = RoundedCornerShape(14.dp),
        border = BorderStroke(1.dp, MaterialTheme.colorScheme.outlineVariant),
        colors = androidx.compose.material3.CardDefaults.outlinedCardColors(
            containerColor = MaterialTheme.colorScheme.primaryContainer.copy(alpha = 0.88f),
        ),
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 14.dp, vertical = 12.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            SeasonalMonogramBadge(
                season = season,
                accent = palette.accent2,
                borderColor = MaterialTheme.colorScheme.outlineVariant,
                bgColor = MaterialTheme.colorScheme.surfaceContainerLowest,
            )
            Column(modifier = Modifier.weight(1f)) {
                Text(
                    text = title,
                    fontFamily = FontFamily.Serif,
                    fontWeight = FontWeight.SemiBold,
                    fontSize = 15.sp,
                    color = MaterialTheme.colorScheme.onSurface,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
                Text(
                    text = subtitle,
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    maxLines = 2,
                    overflow = TextOverflow.Ellipsis,
                )
            }
            Surface(
                onClick = onCelebrate,
                shape = RoundedCornerShape(999.dp),
                color = MaterialTheme.colorScheme.surfaceContainerLowest,
                border = BorderStroke(1.dp, MaterialTheme.colorScheme.outlineVariant),
            ) {
                Row(
                    modifier = Modifier.padding(horizontal = 12.dp, vertical = 8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(5.dp),
                ) {
                    Icon(
                        imageVector = Icons.Outlined.AutoAwesome,
                        contentDescription = null,
                        tint = MaterialTheme.colorScheme.primary,
                        modifier = Modifier.size(14.dp),
                    )
                    Text(
                        text = celebrateLabel,
                        style = MaterialTheme.typography.labelMedium,
                        fontWeight = FontWeight.SemiBold,
                        color = MaterialTheme.colorScheme.primary,
                    )
                }
            }
        }
    }
}
