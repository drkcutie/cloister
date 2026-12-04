package dev.cloister.app.ui

import androidx.compose.animation.core.CubicBezierEasing
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.ColorScheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Shapes
import androidx.compose.material3.Typography
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import dev.cloister.app.R

/** The design tokens (spec #1, "UI and design system"). Day and Night are driven by time. */
@Immutable
data class CloisterColors(
    val ground: Color,
    val surface: Color,
    val sunk: Color,
    val line: Color,
    val ink: Color,
    val ink2: Color,
    val ink3: Color,
    val accent: Color,
    val brass: Color,
    val brassTint: Color,
    /** Text on Depth 3 to 5. */
    val onDeep: Color,
    val night: Boolean,
    /** The Cat's and the Garden's illustration colours. */
    val art: ArtColors,
)

/**
 * The illustration palette (the Cat, the Garden's pieces), in Day and Night: only illustrated
 * surfaces use it, never controls (ADR 0006).
 */
@Immutable
data class ArtColors(
    /** The Cat's coat, and its darker tail and markings. */
    val fur: Color,
    val furDark: Color,
    /** The cushion it sleeps on (and its paw marks when it's away). */
    val cushion: Color,
    /** Its eyes. */
    val eye: Color,
    val stone: Color,
    val wood: Color,
    val leaf: Color,
    val water: Color,
    /** A lantern's flame, the glow inside a Milestone. */
    val flame: Color,
    /** Roses, lemons and a Milestone's face. */
    val gold: Color,
    /** A Milestone's frame. */
    val goldTint: Color,
    /** A sundial's gnomon. */
    val mark: Color,
    /** The ring a lit lantern has by Night; none by Day. */
    val glow: Color?,
)

/**
 * One hue, five depths; also the Depth Rating scale. No red anywhere. Built on the brand's three
 * colours: seagrass `#5AAA95` (2), teal `#087F8C` (3) and dark teal `#095256` (4).
 */
object Depth {
    val d1 = Color(0xFFCFE6E0)
    val d2 = Color(0xFF5AAA95)
    val d3 = Color(0xFF087F8C)
    val d4 = Color(0xFF095256)
    val d5 = Color(0xFF063B3E)
    val all = listOf(d1, d2, d3, d4, d5)

    /** Text on Depth 1 and 2: the logo's navy-teal ink (5.7:1 on seagrass, where d5 falls short). */
    val inkOnShallow = Color(0xFF022634)

    /** Text on a depth swatch: navy ink on 1 and 2, [CloisterColors.onDeep] on 3 to 5. */
    fun inkOn(level: Int, c: CloisterColors): Color = if (level <= 2) inkOnShallow else c.onDeep
}

// Warm paper and the logo's navy-teal ink by Day; a teal-tinted dark by Night. Mirrors the
// desktop's `Palette::day` and `Palette::night` (desktop/crates/cloister-app/src/theme.rs).
val Day = CloisterColors(
    ground = Color(0xFFF4EEE4), surface = Color(0xFFFCF9F4), sunk = Color(0xFFEADFCF), line = Color(0xFFDCCFBD),
    ink = Color(0xFF022634), ink2 = Color(0xFF3B5961), ink3 = Color(0xFF4A646B), accent = Depth.d4,
    brass = Color(0xFF8C5222), brassTint = Color(0xFFF1E2CC), onDeep = Color(0xFFFCF9F4), night = false,
    art = ArtColors(
        fur = Color(0xFFEFA966), furDark = Color(0xFFB9773F), cushion = Color(0xFFEADFCF), eye = Color(0xFF022634),
        stone = Color(0xFFB9B3A6), wood = Color(0xFF8A6A44), leaf = Depth.d2, water = Depth.d1,
        flame = Color(0xFFEFE7D3), gold = Color(0xFF8C5222), goldTint = Color(0xFFF1E2CC), mark = Color(0xFF4A646B),
        glow = null,
    ),
)

val Night = CloisterColors(
    ground = Color(0xFF071A1B), surface = Color(0xFF0C2426), sunk = Color(0xFF113032), line = Color(0xFF1C4346),
    ink = Color(0xFFE4EFEC), ink2 = Color(0xFFA7C2BC), ink3 = Color(0xFFA7C2BC), accent = Depth.d2,
    brass = Color(0xFFE8C66A), brassTint = Color(0xFF1C4346), onDeep = Color(0xFFFCF9F4), night = true,
    art = ArtColors(
        fur = Color(0xFFD99A5E), furDark = Color(0xFF9A6436), cushion = Color(0xFF16393B), eye = Color(0xFFE4EFEC),
        stone = Color(0xFF5E6B68), wood = Color(0xFF5A4630), leaf = Depth.d3, water = Depth.d4,
        flame = Color(0xFFE8C66A), gold = Color(0xFFE8C66A), goldTint = Color(0xFF1C4346), mark = Color(0xFFA7C2BC),
        glow = Color(0xFFE8C66A),
    ),
)

val Garamond = FontFamily(
    Font(R.font.ebgaramond_regular, FontWeight.Normal),
    Font(R.font.ebgaramond_medium, FontWeight.Medium),
)
val SourceSans = FontFamily(
    Font(R.font.source_sans3_regular, FontWeight.Normal),
    Font(R.font.source_sans3_medium, FontWeight.Medium),
    Font(R.font.source_sans3_semibold, FontWeight.SemiBold),
)
val SourceCode = FontFamily(
    Font(R.font.source_code_pro_regular, FontWeight.Normal),
    Font(R.font.source_code_pro_medium, FontWeight.Medium),
)

/** Type ramp: Garamond for Display/Title/Intent, Source Sans 3 for UI, Source Code Pro for figures. */
object Type {
    val display = TextStyle(fontFamily = Garamond, fontWeight = FontWeight.Medium, fontSize = 44.sp, lineHeight = 48.sp, letterSpacing = (-0.01).em)
    val title = TextStyle(fontFamily = Garamond, fontWeight = FontWeight.Medium, fontSize = 34.sp, lineHeight = 38.sp)
    val intent = TextStyle(fontFamily = Garamond, fontWeight = FontWeight.Medium, fontSize = 34.sp, lineHeight = 40.sp)
    val heading = TextStyle(fontFamily = SourceSans, fontWeight = FontWeight.SemiBold, fontSize = 20.sp, lineHeight = 28.sp)
    val body = TextStyle(fontFamily = SourceSans, fontWeight = FontWeight.Normal, fontSize = 16.sp, lineHeight = 24.sp)
    val detail = TextStyle(fontFamily = SourceSans, fontWeight = FontWeight.Normal, fontSize = 15.sp, lineHeight = 22.sp)
    val label = TextStyle(fontFamily = SourceSans, fontWeight = FontWeight.Medium, fontSize = 13.sp, lineHeight = 18.sp)
    val eyebrow = TextStyle(fontFamily = SourceSans, fontWeight = FontWeight.SemiBold, fontSize = 12.sp, lineHeight = 16.sp, letterSpacing = 0.12.em)
    val timer = TextStyle(fontFamily = SourceCode, fontWeight = FontWeight.Medium, fontSize = 72.sp, lineHeight = 76.sp, letterSpacing = (-0.03).em)
    val figure = TextStyle(fontFamily = SourceCode, fontWeight = FontWeight.Medium, fontSize = 15.sp, lineHeight = 22.sp)
}

val LocalColors = staticCompositionLocalOf { Day }

/** Material 3 roles mapped onto the tokens, so stock components pick up the design. */
private fun scheme(c: CloisterColors): ColorScheme {
    val base = if (c.night) darkColorScheme() else lightColorScheme()
    return base.copy(
        primary = if (c.night) c.accent else Depth.d4,
        onPrimary = if (c.night) c.ground else c.onDeep,
        primaryContainer = Depth.d1,
        onPrimaryContainer = Depth.d5,
        secondary = c.brass,
        onSecondary = c.surface,
        secondaryContainer = c.brassTint,
        onSecondaryContainer = c.ink,
        tertiary = Depth.d3,
        onTertiary = c.onDeep,
        background = c.ground,
        onBackground = c.ink,
        surface = c.surface,
        onSurface = c.ink,
        surfaceVariant = c.sunk,
        onSurfaceVariant = c.ink2,
        surfaceContainer = c.surface,
        surfaceContainerLow = c.surface,
        surfaceContainerHigh = c.sunk,
        surfaceContainerHighest = c.sunk,
        outline = c.line,
        outlineVariant = c.line,
        // No red anywhere: "error" roles reuse the brass record colour.
        error = c.brass,
        onError = c.surface,
        errorContainer = c.brassTint,
        onErrorContainer = c.ink,
    )
}

/**
 * Corner radii: soft containers, no pills or circles (ADR 0009), the same as the desktop's.
 * Something nested inside a card takes the next radius down.
 */
object Radius {
    /** Check boxes, tags and other small square controls, so they stay squares. */
    val small = 4.dp
    /** Buttons, fields, notices, and anything nested inside a card. */
    val control = 8.dp
    /** Cards, panels and list containers. */
    val card = 16.dp
}

/**
 * Motion, matching the desktop's `theme::motion` (#55): a screen, tab or notice arrives as it
 * fades in and rises [RISE]; a button sinks [PRESS_DEPTH] under the finger and springs back.
 * Under the system's reduce-motion setting only colour and opacity change.
 */
object Motion {
    /** Strong ease-out, the desktop's ease-out quint. */
    val EaseOut = CubicBezierEasing(0.23f, 1f, 0.32f, 1f)
    /** A screen, tab or notice arriving, ms. */
    const val ARRIVE = 220
    /** Whatever is leaving, ms: faster than arriving. */
    const val LEAVE = 150
    /** How far an arriving piece rises. */
    val RISE = 6.dp
    /** How far a pressed button sinks: a key going down. */
    val PRESS_DEPTH = 1.5.dp
    /** A check box's fill and inner square, on or off, ms. */
    const val CHECK = 140
}

val SmallShape = RoundedCornerShape(Radius.small)
val ControlShape = RoundedCornerShape(Radius.control)
val CardShape = RoundedCornerShape(Radius.card)

private val shapes = Shapes(
    extraSmall = SmallShape,
    small = ControlShape,
    medium = CardShape,
    large = CardShape,
    extraLarge = CardShape,
)

@Composable
fun CloisterTheme(night: Boolean = false, content: @Composable () -> Unit) {
    val colors = if (night) Night else Day
    CompositionLocalProvider(LocalColors provides colors) {
        MaterialTheme(
            colorScheme = scheme(colors),
            shapes = shapes,
            typography = Typography(
                displayLarge = Type.display, headlineLarge = Type.title, titleLarge = Type.heading,
                bodyLarge = Type.body, bodyMedium = Type.detail, labelLarge = Type.label, labelSmall = Type.eyebrow,
            ),
            content = content,
        )
    }
}
