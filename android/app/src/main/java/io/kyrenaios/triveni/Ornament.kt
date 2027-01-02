package io.kyrenaios.triveni

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.*
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.sin

/** The app's own serif, for headings; what is read is in the reader's choice. */
val Serif = FontFamily(
    Font(R.font.eb_garamond), Font(R.font.eb_garamond_italic, style = FontStyle.Italic), Font(R.font.eb_garamond_bold, FontWeight.Bold),
)

/** Android's sizes for what is small, and the serif for what is a heading. */
val Letters = Typography().run {
    fun serif(size: Int, line: Int) = TextStyle(fontFamily = Serif, fontSize = size.sp, lineHeight = line.sp)
    copy(
        headlineLarge = serif(36, 42), headlineMedium = serif(32, 38), headlineSmall = serif(28, 34),
        titleLarge = serif(25, 30), titleMedium = serif(21, 27), titleSmall = serif(18, 24),
    )
}

/** The title of a work, as large as its longest word allows. */
@Composable
fun Heading(title: String, face: FontFamily, largest: Int) = BoxWithConstraints(contentAlignment = Alignment.Center) {
    fun style(size: Float) = TextStyle(fontFamily = face, fontSize = size.sp, lineHeight = (size * 1.2f).sp, textAlign = TextAlign.Center)
    val measurer = rememberTextMeasurer()
    val room = constraints.maxWidth
    val size = remember(title, face, largest, room, LocalDensity.current) {
        var size = when { title.length > 60 -> largest * .65f; title.length > 30 -> largest * .8f; else -> largest.toFloat() }
        while (size > 12 && title.split(' ').any { measurer.measure(it, style(size), softWrap = false).size.width > room }) size -= 1
        size
    }
    Text(title, style = style(size))
}

/**
 * Three strands that are braided, or run into one another: each crosses over
 * and under in turn, and [ground] keeps the upper clear of the lower.
 */
fun DrawScope.braid(colours: List<Color>, ground: Color, at: Offset, size: Size, turns: Int, width: Float) {
    val steps = turns * 36
    // As the plaits of a braid: once across for twice up and down, so that no strand meets two
    fun y(strand: Int, t: Double) = at.y + size.height / 2 + (size.height / 2 * sin(t + strand * 2 * PI / 3)).toFloat()
    fun depth(strand: Int, t: Double) = cos(2 * (t + strand * 2 * PI / 3) - PI / 2)
    val whole = turns * 2 * PI
    fun x(t: Double) = at.x + (size.width * t / whole).toFloat()
    for (i in 0 until steps) {
        val (a, b) = whole * i / steps to whole * (i + 1) / steps
        for (strand in (0..2).sortedBy { depth(it, (a + b) / 2) }) {
            val (from, to) = Offset(x(a), y(strand, a)) to Offset(x(b), y(strand, b))
            drawLine(ground, from, to, width * 2.2f)
            drawLine(colours[strand], from, to, width, StrokeCap.Round)
        }
    }
}

/** The three rivers as a braid. */
@Composable
fun Ornament(modifier: Modifier = Modifier, turns: Int = 4) {
    val rivers = LocalRivers.current
    val ground = MaterialTheme.colorScheme.surface
    Canvas(modifier.width(168.dp).height(14.dp)) {
        val w = 2.dp.toPx()
        braid(listOf(rivers.sanskrit, rivers.tibetan, rivers.chinese), ground, Offset(w, w), Size(size.width - 2 * w, size.height - 2 * w), turns, w)
    }
}

/** Three streams that come together towards the right, over the foot of a cover. */
fun DrawScope.streams(seed: Int) {
    val shift = (seed and 0xff) / 255f * 2 * PI.toFloat()
    Water.waves.forEachIndexed { i, colour ->
        val path = Path()
        for (step in 0..40) {
            val t = step / 40f
            val apart = (i - 1) * size.height * .15f * (1 - t) * (1 - t)
            val y = size.height * .79f + apart + size.height * .045f * sin(t * 7f + shift + i * 2.1f * (1 - t))
            if (step == 0) path.moveTo(0f, y) else path.lineTo(size.width * t, y)
        }
        drawPath(path, colour, .9f, Stroke(2.2.dp.toPx(), cap = StrokeCap.Round))
    }
}

/** The form of a word, such as “nom. sg. f.”. */
@Composable
fun Pill(text: String) = Surface(shape = CircleShape, color = MaterialTheme.colorScheme.secondaryContainer) {
    Text(text, Modifier.padding(horizontal = 10.dp, vertical = 3.dp), MaterialTheme.colorScheme.onSecondaryContainer, style = MaterialTheme.typography.bodySmall)
}
