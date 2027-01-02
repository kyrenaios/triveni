package io.kyrenaios.triveni

import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.ColorScheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color

/**
 * The three rivers that meet at Prayāga: the clear Gaṅgā, the dark Yamunā, and
 * the Sarasvatī, which nobody sees. In each colour runs a language; English is
 * the bank, from which they are looked at.
 */
class Rivers(val sanskrit: Color, val tibetan: Color, val chinese: Color, val english: Color) {
    fun of(lang: String) = when (lang) { "sa" -> sanskrit; "bo" -> tibetan; "zh" -> chinese; else -> english }
}

private val ByDay = Rivers(Color(0xff0b4f5c), Color(0xffb81458), Color(0xffa8741a), Color(0xff9fadb0))
private val ByNight = Rivers(Color(0xff86c5cb), Color(0xffff8db2), Color(0xffe3ba6c), Color(0xff61727a))

/** The covers, which are the same by day and by night. */
object Water {
    val deep = Color(0xff0b4f5c)
    val foam = Color(0xfff3fafa)
    val waves = listOf(Color(0xff86c5cb), Color(0xffff8db2), Color(0xffe3ba6c))
}

val LocalRivers = staticCompositionLocalOf { ByDay }

/** By day the sand of the bank, with the river for what can be touched and the lotus for what was noted. */
val Day: ColorScheme = lightColorScheme(
    primary = Color(0xff0b4f5c), onPrimary = Color(0xffffffff),
    primaryContainer = Color(0xffcfe9ec), onPrimaryContainer = Color(0xff02272e),
    inversePrimary = Color(0xff86c5cb),
    secondary = Color(0xff4d646a), onSecondary = Color(0xffffffff),
    secondaryContainer = Color(0xfff2d5cf), onSecondaryContainer = Color(0xff3c1b18),
    tertiary = Color(0xffb81458), onTertiary = Color(0xffffffff),
    tertiaryContainer = Color(0xfffbdde7), onTertiaryContainer = Color(0xff45001d),
    error = Color(0xffa32a00), onError = Color(0xffffffff),
    errorContainer = Color(0xffffdbcf), onErrorContainer = Color(0xff3a0a00),
    background = Color(0xfffefdfd), onBackground = Color(0xff172326),
    surface = Color(0xfffefdfd), onSurface = Color(0xff172326),
    surfaceVariant = Color(0xfff5e4e0), onSurfaceVariant = Color(0xff55666a),
    surfaceTint = Color(0xff0b4f5c),
    inverseSurface = Color(0xff22343a), inverseOnSurface = Color(0xfff0f6f7),
    outline = Color(0xff7d8c90), outlineVariant = Color(0xffdfd3d0),
    surfaceBright = Color(0xfffefdfd), surfaceDim = Color(0xffe6dcda),
    surfaceContainerLowest = Color(0xffffffff), surfaceContainerLow = Color(0xfffcf6f4),
    surfaceContainer = Color(0xfffbf0ed), surfaceContainerHigh = Color(0xfff7e9e5), surfaceContainerHighest = Color(0xfff2dfda),
)

/** By night the water. */
val Night: ColorScheme = darkColorScheme(
    primary = Color(0xff86c5cb), onPrimary = Color(0xff00363e),
    primaryContainer = Color(0xff14505b), onPrimaryContainer = Color(0xffcdeef2),
    inversePrimary = Color(0xff0b4f5c),
    secondary = Color(0xffb3c6ca), onSecondary = Color(0xff1e3338),
    secondaryContainer = Color(0xff43303a), onSecondaryContainer = Color(0xfff7dde4),
    tertiary = Color(0xffff8db2), onTertiary = Color(0xff5c0029),
    tertiaryContainer = Color(0xff5a2640), onTertiaryContainer = Color(0xffffd9e4),
    error = Color(0xffffb59c), onError = Color(0xff5b1a00),
    errorContainer = Color(0xff7c2b0c), onErrorContainer = Color(0xffffdbcf),
    background = Color(0xff12191b), onBackground = Color(0xffe3eaeb),
    surface = Color(0xff12191b), onSurface = Color(0xffe3eaeb),
    surfaceVariant = Color(0xff3a3038), onSurfaceVariant = Color(0xffaebcbf),
    surfaceTint = Color(0xff86c5cb),
    inverseSurface = Color(0xffe3eaeb), inverseOnSurface = Color(0xff22343a),
    outline = Color(0xff7f8f93), outlineVariant = Color(0xff3c3d44),
    surfaceBright = Color(0xff39404a), surfaceDim = Color(0xff12191b),
    surfaceContainerLowest = Color(0xff0c1214), surfaceContainerLow = Color(0xff191e22),
    surfaceContainer = Color(0xff211a1f), surfaceContainerHigh = Color(0xff2b2229), surfaceContainerHighest = Color(0xff372b34),
)

@Composable
fun Theme(content: @Composable () -> Unit) {
    val dark = isSystemInDarkTheme()
    androidx.compose.runtime.CompositionLocalProvider(LocalRivers provides if (dark) ByNight else ByDay) {
        MaterialTheme(if (dark) Night else Day, typography = Letters, content = content)
    }
}
