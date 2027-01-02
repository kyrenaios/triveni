package io.kyrenaios.triveni

import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.graphics.vector.addPathNodes
import androidx.compose.ui.unit.dp

/** Drawn with a line, all in one weight. */
object Icons {
    private fun icon(path: String, filled: Boolean = false) = ImageVector.Builder("icon", 24.dp, 24.dp, 24f, 24f).addPath(
        addPathNodes(path),
        fill = if (filled) SolidColor(Color.Black) else null,
        stroke = SolidColor(Color.Black),
        strokeLineWidth = 1.7f,
        strokeLineCap = StrokeCap.Round,
        strokeLineJoin = StrokeJoin.Round,
    ).build()

    private const val STAR = "M12 3.5l2.6 5.4 5.9.8-4.3 4.1 1 5.9-5.2-2.8-5.2 2.8 1-5.9L3.500 9.700l5.9-.8z"

    val back = icon("M20 12H4.500M11 5l-7 7 7 7")
    val left = icon("M14.500 5.500L8 12l6.500 6.500")
    val right = icon("M9.500 5.500L16 12l-6.500 6.500")
    val down = icon("M6 9.500l6 6 6-6")
    val up = icon("M12 19.500V5M5.500 11.500L12 5l6.500 6.500")
    val close = icon("M6 6l12 12M18 6L6 18")
    val check = icon("M5 12.500l4.500 4.500L19 7.500")
    val add = icon("M12 5v14M5 12h14")
    val search = icon("M10.500 4a6.500 6.500 0 1 0 0 13 6.500 6.500 0 1 0 0-13M15.500 15.500L20 20")
    val books = icon("M4 4h4v16H4zM8 4h4v16H8zM13.500 5.200l3.800-1 4 15.400-3.800 1z")
    val star = icon(STAR)
    val starred = icon(STAR, true)
    val flip = icon("M12 3v18M9 6H4v12h5M15 6h5v12h-5")
    val underline = icon("M7 4v7a5 5 0 0 0 10 0V4M5 20h14")
    val note = icon("M4 20l1-4.500L16 4.500l3.500 3.500L8.500 19zM14 6.500l3.500 3.500")
    val ask = icon("M4 5h16v11H10l-4 4v-4H4z")
    val notes = icon("M5 4h14v16H5zM8.500 9h7M8.500 13h7M8.500 17h4")
    val bin = icon("M4.500 7h15M9 7V4.500h6V7M6.500 7l1 13h9l1-13M10 11v5.500M14 11v5.500")
    val pause = icon("M8.500 5.500v13M15.500 5.500v13")
    val download = icon("M12 4v11M7 10.500l5 5 5-5M4.500 20h15")
}
