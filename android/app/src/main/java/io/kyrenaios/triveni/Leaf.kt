package io.kyrenaios.triveni

import androidx.compose.material3.TextButton
import androidx.compose.material3.AlertDialog
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.clickable
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.tween
import androidx.compose.foundation.gestures.animateScrollBy
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.*
import androidx.compose.ui.input.pointer.util.VelocityTracker
import androidx.compose.ui.layout.LayoutCoordinates
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.semantics.CustomAccessibilityAction
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.customActions
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextDecoration
import io.kyrenaios.triveni.core.devanagariTitle
import androidx.compose.ui.unit.Dp
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.testTag
import androidx.compose.ui.semantics.testTagsAsResourceId
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.intl.LocaleList
import androidx.compose.ui.text.style.BaselineShift
import androidx.compose.ui.text.style.LineHeightStyle
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextIndent
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import androidx.compose.ui.zIndex
import kotlin.math.abs
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.launch
import io.kyrenaios.triveni.core.Choice
import io.kyrenaios.triveni.core.Passage
import io.kyrenaios.triveni.core.Shown
import io.kyrenaios.triveni.core.State
import io.kyrenaios.triveni.core.Style
import io.kyrenaios.triveni.core.Stretch

/** In which letters and sizes the texts are. */
data class Look(
    val sanskrit: FontFamily,
    /** The Sanskrit is in Devanagari. */
    val devanagari: Boolean,
    val latin: FontFamily,
    val tibetan: FontFamily,
    /** The Tibetan is in Wylie's letters. */
    val wylie: Boolean,
    val chinese: FontFamily,
    val size: Float,
    val small: Float,
    val tibetanSize: Float,
    val chineseSize: Float,
    val spacing: Float,
) {
    fun family(lang: String) = when (lang) { "sa" -> sanskrit; "bo" -> if (wylie) latin else tibetan; "zh" -> chinese; else -> latin }

    /** For a text of this language on the page. */
    fun style(lang: String): TextStyle {
        val (size, line) = when (lang) {
            // Devanagari has marks above and below
            "sa" -> size to size * spacing * if (devanagari) 1.12f else 1f
            // The letters are stacked, up to four high
            "bo" -> if (wylie) small to small * 1.4f else tibetanSize to tibetanSize * 1.85f
            "zh" -> chineseSize to chineseSize * 1.6f
            else -> small to small * 1.33f
        }
        return TextStyle(
            fontFamily = family(lang), fontSize = size.sp, lineHeight = line.sp,
            lineHeightStyle = LineHeightStyle(LineHeightStyle.Alignment.Center, LineHeightStyle.Trim.None),
            localeList = LocaleList(
                when (lang) { "sa" -> if (devanagari) "sa-Deva" else "sa-Latn"; "bo" -> if (wylie) "bo-Latn" else "bo"; "zh" -> "zh-Hant"; else -> "en" },
            ),
        )
    }
}

/** Where a side of a line stands on the screen, to find the word under a finger. */
private class Placed(var at: LayoutCoordinates? = null) {
    var layout by mutableStateOf<TextLayoutResult?>(null)
}

/** How far below the baseline a mark on a letter goes. */
private fun TextLayoutResult.foot(at: Int): Float {
    val size = with(layoutInput.density) { layoutInput.style.fontSize.toPx() }
    return getLineBaseline(getLineForOffset(at)) + size * .34f
}

/** The boxes around some letters, one to each line: close about them, however far apart the lines are. */
private fun TextLayoutResult.boxes(from: Int, to: Int): List<androidx.compose.ui.geometry.Rect> {
    val text = layoutInput.text
    val size = with(layoutInput.density) { layoutInput.style.fontSize.toPx() }
    return (getLineForOffset(from)..getLineForOffset((to - 1).coerceAtLeast(from))).mapNotNull { line ->
        var a = maxOf(from, getLineStart(line))
        var b = minOf(to, getLineEnd(line, true))
        while (a < b && text[a].isWhitespace()) a++
        while (b > a && text[b - 1].isWhitespace()) b--
        if (a >= b) return@mapNotNull null
        val base = getLineBaseline(line)
        androidx.compose.ui.geometry.Rect(getBoundingBox(a).left, base - size * .98f, getBoundingBox(b - 1).right, base + size * .34f)
    }
}

/** A side of a line: 0 for the Sanskrit, or the number of a version and one. */
private data class Spot(val row: Int, val side: Int)

/** A letter: which one, of which line. */
private data class Letter(val row: Int, val at: Int)

/** One face of the leaf: its scroll position, and where its words are. */
private class Page(val list: LazyListState) {
    val placed = HashMap<Spot, Placed>()

    /** How high the lines are. */
    val heights = mutableStateMapOf<Int, Int>()

    /** Moves on when something is laid out anew, so that the handles follow. */
    var moved by mutableIntStateOf(0)

    /** The letter under a finger, if it is on one. */
    fun under(page: LayoutCoordinates, point: Offset): Pair<Int, Letter>? {
        for ((spot, p) in placed) {
            val at = p.at?.takeIf { it.isAttached } ?: continue
            val layout = p.layout ?: continue
            val here = at.localPositionOf(page, point)
            if (here.y < 0 || here.y >= layout.size.height || layout.layoutInput.text.isEmpty()) continue
            val row = layout.getLineForVerticalPosition(here.y)
            val slack = 12 * layout.layoutInput.density.density
            // Beside it may be the other side of the line
            if (here.x < layout.getLineLeft(row) - slack || here.x > layout.getLineRight(row) + slack) continue
            return spot.side to Letter(spot.row, letter(layout, here))
        }
        return null
    }

    /** The letter of this side nearest to a finger, wherever that is; or the first, in a line where this side has nothing. */
    fun nearest(page: LayoutCoordinates, point: Offset, side: Int): Letter? {
        val there = placed.entries.filter { it.value.at?.isAttached == true && it.value.layout != null }
        fun top(p: Placed) = p.at!!.localPositionOf(page, point).y
        val row = there.filter { top(it.value) >= 0 }.maxOfOrNull { it.key.row } ?: there.minOfOrNull { it.key.row } ?: return null
        val p = placed[Spot(row, side)]?.takeIf { it.at?.isAttached == true } ?: return Letter(row, 0)
        val layout = p.layout ?: return Letter(row, 0)
        if (layout.layoutInput.text.isEmpty()) return Letter(row, 0)
        return Letter(row, letter(layout, p.at!!.localPositionOf(page, point)))
    }

    private fun letter(layout: TextLayoutResult, here: Offset): Int {
        val length = layout.layoutInput.text.length
        val row = layout.getLineForVerticalPosition(here.y)
        val caret = layout.getOffsetForPosition(here).coerceIn(0, length)
        // The caret falls on the nearer edge: the letter may be before it
        val before = caret > layout.getLineStart(row) && here.x < layout.getHorizontalPosition(caret, true)
        return (if (before || caret >= layout.getLineEnd(row, true)) caret - 1 else caret).coerceIn(0, length - 1)
    }

    /** The feet of the first and of the last letter chosen, where they are on the page. */
    fun ends(page: LayoutCoordinates, w: Choice): Pair<Offset?, Offset?> {
        fun foot(row: Int, at: Int, right: Boolean): Offset? {
            val p = placed[Spot(row, w.side.toInt())] ?: return null
            val there = p.at?.takeIf { it.isAttached } ?: return null
            val layout = p.layout ?: return null
            if (at !in 0 until layout.layoutInput.text.length) return null
            val box = layout.getBoundingBox(at)
            return page.localPositionOf(there, Offset(if (right) box.right else box.left, layout.foot(at)))
                .takeIf { it.y in 0f..page.size.height.toFloat() }
        }
        return foot(w.fromRow.toInt(), w.from.toInt(), false) to foot(w.toRow.toInt(), w.to.toInt() - 1, true)
    }

    /** Scroll so that the line at this height of [other] is where it is there. */
    suspend fun align(other: Page, height: Float) {
        val info = other.list.layoutInfo
        val y = height + info.viewportStartOffset
        val item = info.visibleItemsInfo.firstOrNull { y < it.offset + it.size } ?: info.visibleItemsInfo.lastOrNull() ?: return
        list.scrollToItem(item.index, -item.offset)
    }

    fun place() = list.firstVisibleItemIndex to list.firstVisibleItemScrollOffset
}

/** What the faces of the leaf show. */
private enum class Shows(val tag: String) { Sanskrit("sanskrit"), Versions("versions"), Both("parallel") }

/**
 * The page. With [flips], the Sanskrit alone, and its versions on the other side
 * of the leaf; otherwise each row with its versions.
 */
@Composable
fun Leaf(
    reading: Reading,
    look: Look,
    /** What the reader has underlined or written about. */
    marks: List<Stretch>,
    /** The line to begin at, and how far it is scrolled. */
    start: Pair<Int, Int>,
    onScroll: (Int, Int) -> Unit,
    flips: Boolean,
    turned: Boolean,
    onTurned: (Boolean) -> Unit,
    chosen: Choice?,
    onChosen: (Choice?, Boolean) -> Unit,
    modifier: Modifier = Modifier,
) {
    val passage = reading.passage
    val front = rememberPage(start)
    val back = rememberPage(start)
    val angle = remember { Animatable(0f) }
    val scope = rememberCoroutineScope()
    val haptics = LocalHapticFeedback.current
    var page by remember { mutableStateOf<LayoutCoordinates?>(null) }
    var aligned by remember { mutableStateOf<Pair<Int, Int>?>(null) }
    val now by rememberUpdatedState(chosen)
    val choose by rememberUpdatedState(onChosen)
    val turn by rememberUpdatedState(onTurned)

    /** Bring the hidden face to the lines of the one that is seen. */
    suspend fun prepare(toBack: Boolean, height: Float) {
        if (toBack) {
            back.align(front, height)
            aligned = back.place()
        } else if (back.place() != aligned) {
            // Nothing moves on the original unless the translation was scrolled
            front.align(back, height)
        }
    }

    LaunchedEffect(flips, turned) {
        val to = if (flips && turned) 180f else 0f
        val middle = (page?.size?.height ?: 0) / 2f
        if (flips && angle.value == 180f - to) prepare(to == 180f, middle)
        angle.animateTo(to, tween((420 * abs(to - angle.value) / 180).toInt().coerceAtLeast(1)))
    }

    val showsBack = !flips || angle.value > 90f
    val face = if (showsBack) back else front
    val seen by rememberUpdatedState(face)
    val onBack by rememberUpdatedState(showsBack)
    val scrolled by rememberUpdatedState(onScroll)
    LaunchedEffect(face) { snapshotFlow { face.place() }.collectLatest { delay(300); scrolled(it.first, it.second) } }
    LaunchedEffect(reading.jump) {
        // After the heading
        reading.jump?.let { face.list.animateScrollToItem(it + 1); reading.jump = null }
    }
    val accent = MaterialTheme.colorScheme.primary

    BoxWithConstraints(
        modifier
            .onGloballyPositioned { page = it }
            .drawWithContent {
                drawContent()
                val c = chosen
                val p = page
                if (c != null && p != null && (!flips || angle.value % 180f == 0f)) {
                    face.moved
                    face.list.firstVisibleItemScrollOffset
                    face.list.firstVisibleItemIndex
                    val (a, b) = face.ends(p, c)
                    val r = 9.dp.toPx()
                    if (a != null) {
                        drawCircle(accent, r, a + Offset(-r, r))
                        drawRect(accent, a + Offset(-r, 0f), Size(r, r))
                    }
                    if (b != null) {
                        drawCircle(accent, r, b + Offset(r, r))
                        drawRect(accent, b, Size(r, r))
                    }
                }
            }
            .pointerInput(passage, flips) {
                val reach = 24.dp.toPx()
                val drop = Offset(0f, 9.dp.toPx())
                val edge = 56.dp.toPx()
                // The toolbar floats over the foot of the page
                val low = 130.dp.toPx()
                awaitEachGesture {
                    val down = awaitFirstDown(requireUnconsumed = false, pass = PointerEventPass.Initial)
                    val at = page ?: return@awaitEachGesture
                    val shown = seen
                    val moving = shown.list.isScrollInProgress

                    fun words(side: Int, a: Letter, b: Letter) =
                        passage.choose(side.toUInt(), a.row.toUInt(), a.at.toUInt(), b.row.toUInt(), b.at.toUInt())

                    /** Follow the finger over the lines, from a letter that stays. */
                    suspend fun AwaitPointerEventScope.extend(side: Int, fixed: Letter, shift: Offset) {
                        var finger = down.position
                        while (true) {
                            // Near an edge the page moves on under a finger at rest
                            val past = when {
                                finger.y < edge -> finger.y - edge
                                finger.y > size.height - low -> finger.y - (size.height - low)
                                else -> 0f
                            }
                            val event = if (past == 0f) awaitPointerEvent(PointerEventPass.Initial)
                                else withTimeoutOrNull(16) { awaitPointerEvent(PointerEventPass.Initial) }
                            if (event != null) {
                                val change = event.changes.firstOrNull { it.id == down.id } ?: break
                                change.consume()
                                if (!change.pressed) break
                                finger = change.position
                            } else shown.list.dispatchRawDelta(past / 5f)
                            val letter = shown.nearest(at, finger + shift, side) ?: continue
                            val words = words(side, fixed, letter) ?: continue
                            if (words != now) {
                                if (words.text != now?.text) haptics.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                                choose(words, true)
                            }
                        }
                    }

                    // A handle goes before everything else
                    now?.let { c ->
                        val (a, b) = shown.ends(at, c)
                        val fromA = a?.let { (down.position - it - drop).getDistance() } ?: Float.MAX_VALUE
                        val fromB = b?.let { (down.position - it - drop).getDistance() } ?: Float.MAX_VALUE
                        if (minOf(fromA, fromB) < reach) {
                            down.consume()
                            val first = fromA < fromB
                            val fixed = if (first) Letter(c.toRow.toInt(), (c.to.toInt() - 1).coerceAtLeast(0)) else Letter(c.fromRow.toInt(), c.from.toInt())
                            // The finger is below the letters that it moves
                            val shift = (if (first) a!! else b!!) - down.position - Offset(0f, 12.dp.toPx())
                            extend(c.side.toInt(), fixed, shift)
                            return@awaitEachGesture
                        }
                    }

                    var end: String? = null
                    withTimeoutOrNull(viewConfiguration.longPressTimeoutMillis) {
                        while (end == null) {
                            // Before the list, which would take a slanting swipe for a scroll
                            val event = awaitPointerEvent(PointerEventPass.Initial)
                            val change = event.changes.firstOrNull { it.id == down.id }
                            val by = change?.let { it.position - down.position } ?: Offset.Zero
                            end = when {
                                change == null || event.changes.size > 1 -> "other"
                                !change.pressed -> if (moving) "other" else "tap"
                                by.getDistance() <= viewConfiguration.touchSlop -> null
                                flips && abs(by.x) > abs(by.y) -> "swipe".also { change.consume() }
                                else -> "other"
                            }
                        }
                    }
                    when (end) {
                        "tap" -> {
                            val (side, letter) = shown.under(at, down.position) ?: return@awaitEachGesture choose(null, false)
                            val words = words(side, letter, letter)
                            choose(words, false)
                            // Above the sheet that is to tell about it
                            val foot = words?.let { shown.ends(at, it).second }?.y ?: 0f
                            if (foot > size.height * .33f) scope.launch { shown.list.animateScrollBy(foot - size.height * .26f) }
                        }
                        // Held: choose the word, and more with a drag
                        null -> {
                            val (side, letter) = shown.under(at, down.position) ?: return@awaitEachGesture
                            val words = words(side, letter, letter) ?: return@awaitEachGesture
                            haptics.performHapticFeedback(HapticFeedbackType.LongPress)
                            choose(words, true)
                            extend(side, letter, Offset.Zero)
                        }
                        "swipe" -> {
                            val from = if (onBack) 180f else 0f
                            choose(null, false)
                            if (angle.value == from) scope.launch { prepare(from == 0f, down.position.y) }
                            val speed = VelocityTracker()
                            var x = 0f
                            while (true) {
                                val change = awaitPointerEvent(PointerEventPass.Initial).changes.firstOrNull { it.id == down.id } ?: break
                                change.consume()
                                speed.addPosition(change.uptimeMillis, change.position)
                                x = change.position.x - down.position.x
                                // Either way turns the leaf, and half the width is all of it
                                val by = (abs(x) / size.width * 360f).coerceAtMost(180f)
                                scope.launch { angle.snapTo(if (from == 0f) by else 180f - by) }
                                if (!change.pressed) break
                            }
                            val fast = speed.calculateVelocity().x
                            // A sixth of the width, or a flick; pulled back, it stays
                            val flick = abs(x) > 16.dp.toPx() && abs(fast) > 150.dp.toPx() && fast * x > 0
                            val away = abs(fast) > 150.dp.toPx() && fast * x < 0
                            val over = flick || (abs(x) > size.width / 6f && !away)
                            val to = (from == 180f) != over
                            turn(to)
                            scope.launch { angle.animateTo(if (to) 180f else 0f, tween(220)) }
                        }
                    }
                }
            },
    ) {
        // With room enough, the versions beside the Sanskrit: each in a column, or all in one
        val sides = reading.sides.size
        val room = (maxWidth - 90.dp).coerceAtMost(1400.dp)
        val columns = when {
            flips || maxWidth < 680.dp || sides == 0 -> Columns.None
            sides == 1 || room / (sides + 1) >= 250.dp -> Columns.Each
            else -> Columns.Two
        }
        val margin = ((maxWidth - when { columns == Columns.None -> 680.dp; columns == Columns.Each && sides > 1 -> 1480.dp; else -> 1160.dp }) / 2).coerceAtLeast(0.dp)
        if (flips) Face(front, null, reading, look, Shows.Sanskrit, columns, margin, !showsBack, choose, marks, chosen.takeIf { !showsBack },
            Modifier.zIndex(if (showsBack) 0f else 1f).graphicsLayer {
                rotationY = -angle.value
                cameraDistance = 16f
                alpha = if (angle.value > 90f) 0f else 1f
            })
        // Rows that are there already would stay as they were
        key(columns) { Face(back, front.takeIf { flips }, reading, look, if (flips) Shows.Versions else Shows.Both, columns, margin, showsBack, choose, marks, chosen.takeIf { showsBack },
            Modifier.zIndex(if (showsBack) 1f else 0f).graphicsLayer {
                rotationY = if (flips) 180f - angle.value else 0f
                cameraDistance = 16f
                alpha = if (showsBack) 1f else 0f
            }) }
    }
}

private enum class Columns { None, Two, Each }

@Composable
private fun rememberPage(start: Pair<Int, Int>): Page {
    val list = androidx.compose.foundation.lazy.rememberLazyListState(start.first, start.second)
    return remember(list) { Page(list) }
}

@Composable
private fun Face(
    face: Page,
    /** The other face, whose lines this one's are to match in height. */
    facing: Page?,
    reading: Reading,
    look: Look,
    shows: Shows,
    columns: Columns,
    margin: Dp,
    /** Whether it is the face that is seen. */
    up: Boolean,
    choose: (Choice?, Boolean) -> Unit,
    marks: List<Stretch>,
    chosen: Choice?,
    modifier: Modifier,
) {
    val colours = MaterialTheme.colorScheme
    val rivers = LocalRivers.current
    val rule = rivers.sanskrit.copy(alpha = .35f)
    val sides = reading.sides
    val styles = remember(look, colours, shows, reading) {
        (0..reading.versions.size).map { side ->
            val style = look.style(reading.lang(side)).copy(color = if (side == 0 || shows == Shows.Versions) colours.onSurface else colours.onSurfaceVariant)
            if (side == 0 && reading.verse) style.copy(textIndent = TextIndent(0.sp, 20.sp)) else style
        }
    }
    LazyColumn(
        modifier.fillMaxSize()
            // The other face is there, but not for a screen reader
            .then(if (up) Modifier.semantics { testTagsAsResourceId = true; testTag = shows.tag } else Modifier.clearAndSetSemantics { }),
        state = face.list,
        contentPadding = PaddingValues(margin, 8.dp, margin, 180.dp),
    ) {
        item { Heading(reading, look) }
        itemsIndexed(reading.lines) { i, line ->
            val least = facing?.heights?.get(i) ?: 0
            @Composable
            fun words(side: Int) = Words(face, Spot(i, side), line.sides[side], styles[side], marks, chosen, reading, choose)

            /** A version, with a strand in the colour of its language beside it. */
            @Composable
            fun version(side: Int, modifier: Modifier) {
                val colour = rivers.of(reading.lang(side))
                // By DharmaNexus, in place of ours
                val dashes = if (line.sides[side].state == State.NEXUS) PathEffect.dashPathEffect(floatArrayOf(6f, 9f)) else null
                Box(modifier.drawBehind {
                    drawLine(colour, Offset(0f, 5.dp.toPx()), Offset(0f, size.height - 3.dp.toPx()), 2.dp.toPx(), StrokeCap.Round, dashes)
                }.padding(start = 11.dp)) { words(side) }
            }
            Row(
                Modifier.fillMaxWidth()
                    .onSizeChanged { if (facing == null) face.heights[i] = it.height }
                    .heightIn(min = with(LocalDensity.current) { least.toDp() })
                    .drawBehind {
                        val x = 51.dp.toPx()
                        drawLine(rule, Offset(x, 0f), Offset(x, size.height), 1.dp.toPx())
                    }
                    .padding(end = 16.dp, bottom = if (shows == Shows.Both && sides.isNotEmpty()) 16.dp else 8.dp),
            ) {
                Text(
                    line.number,
                    Modifier.width(44.dp).alignByBaseline(),
                    color = colours.secondary,
                    fontFamily = look.latin,
                    fontSize = when { line.number.length > 7 -> 10.sp; line.number.length > 5 -> 12.sp; else -> 15.sp },
                    textAlign = TextAlign.End,
                    maxLines = 1,
                    softWrap = false,
                )
                Spacer(Modifier.width(18.dp))
                // What has nothing here takes no room, but for its column
                val filled = sides.filter { line.sides[it].text.isNotEmpty() }
                val apart = Arrangement.spacedBy(7.dp)
                when {
                    columns == Columns.Each -> {
                        Box(Modifier.weight(1f).padding(end = 20.dp).alignByBaseline()) { words(0) }
                        for (side in sides) {
                            if (side in filled) version(side, Modifier.weight(1f).padding(end = 16.dp).alignByBaseline())
                            else Absent(line.sides[side].state, Modifier.weight(1f).padding(start = 11.dp))
                        }
                    }
                    columns == Columns.Two -> {
                        Box(Modifier.weight(1f).padding(end = 28.dp).alignByBaseline()) { words(0) }
                        Column(Modifier.weight(1f).alignByBaseline(), apart) { for (side in filled) version(side, Modifier) }
                    }
                    else -> Column(Modifier.weight(1f).alignByBaseline(), apart) {
                        if (shows != Shows.Versions) words(0)
                        if (shows != Shows.Sanskrit) for (side in filled) version(side, Modifier)
                        if (shows == Shows.Versions && filled.isEmpty()) Absent(State.UNALIGNED, Modifier)
                    }
                }
            }
        }
        item {
            // Most of the English is by AI, and nobody has reviewed it
            if (reading.versions.any { it.ai && it.name in reading.shown }) Text(
                "The English is by AI, and nobody has reviewed it.",
                Modifier.fillMaxWidth().padding(top = 28.dp, start = 24.dp, end = 24.dp),
                color = colours.onSurfaceVariant,
                style = MaterialTheme.typography.bodySmall,
                textAlign = TextAlign.Center,
            )
        }
    }
}

/** Where a version has nothing of its own at a row. */
@Composable
private fun Absent(state: State, modifier: Modifier) = Text(
    if (state == State.ABOVE) "↑" else "–",
    modifier.semantics { contentDescription = if (state == State.ABOVE) "Goes with the row above" else "Nothing here" },
    MaterialTheme.colorScheme.outline,
)

@Composable
private fun Heading(reading: Reading, look: Look) {
    Column(
        Modifier.fillMaxWidth().padding(start = 24.dp, top = 28.dp, end = 24.dp, bottom = 36.dp),
        horizontalAlignment = androidx.compose.ui.Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        val colours = MaterialTheme.colorScheme
        if (reading.author.isNotEmpty()) Text(reading.author, fontFamily = look.latin, fontSize = 20.sp, color = colours.onSurfaceVariant, fontStyle = androidx.compose.ui.text.font.FontStyle.Italic)
        if (look.devanagari) Text(
            inDevanagari(reading.title, look.sanskrit, look.latin), fontSize = 30.sp, lineHeight = 44.sp, textAlign = TextAlign.Center,
        )
        if (look.devanagari) Text(reading.title, fontFamily = look.latin, fontSize = 19.sp, color = colours.onSurfaceVariant, textAlign = TextAlign.Center)
        else Heading(reading.title, look.latin, 38)
        Ornament(Modifier.padding(top = 4.dp))
        Text(shownName(reading.label), fontFamily = look.latin, fontSize = 18.sp, color = colours.secondary)
    }
}

/** A title with its Sanskrit in Devanagari; what is in another language stays as it is. */
fun inDevanagari(title: String, devanagari: FontFamily, latin: FontFamily) = buildAnnotatedString {
    for (piece in devanagariTitle(title)) {
        val at = length
        append(piece.text)
        addStyle(SpanStyle(fontFamily = if (piece.devanagari) devanagari else latin), at, length)
    }
}

private val WORD = Regex("[\\p{L}\\p{M}’']+")

/** The space before a daṇḍa, in any of the letters, or before the number of a verse between two. */
private val BEFORE_STOP = Regex(" (?=[|/।॥།༎]|[0-9०-९.]+ ?[|/।॥])")

/** The part of a line that is chosen: some words of one side, or all of every side. */
private fun part(w: Choice, spot: Spot, length: Int): IntRange? = when {
    spot.row !in w.fromRow.toInt()..w.toRow.toInt() -> null
    w.whole -> 0..length
    w.side.toInt() != spot.side -> null
    else -> w.from.toInt()..w.to.toInt()
}

@Composable
private fun Words(
    face: Page, spot: Spot, line: Shown, style: TextStyle, marks: List<Stretch>, chosen: Choice?, reading: Reading, choose: (Choice?, Boolean) -> Unit,
) {
    // What a finger does, for those who use a screen reader
    var picking by remember(spot) { mutableStateOf(false) }
    val actions = remember(line, spot) {
        fun take(from: Int, last: Int, held: Boolean): Boolean {
            val row = spot.row.toUInt()
            choose(reading.passage.choose(spot.side.toUInt(), row, from.toUInt(), row, last.toUInt()) ?: return false, held)
            return true
        }
        if (line.text.isEmpty()) emptyList() else buildList {
            add(CustomAccessibilityAction("Choose this row") {
                choose(reading.passage.chooseRows(spot.side.toUInt(), spot.row.toUInt(), spot.row.toUInt()), true); true
            })
            if (spot.side != 0) return@buildList
            val all = WORD.findAll(line.text).toList()
            // Android takes no more than 32 of them, and a section of prose has hundreds of words
            if (all.size > 24) add(CustomAccessibilityAction("Look up a word") { picking = true; true })
            else for (m in all) add(CustomAccessibilityAction("Look up ${m.value}") { take(m.range.first, m.range.first, false) })
        }
    }
    if (picking) AlertDialog(
        { picking = false }, { TextButton({ picking = false }) { Text("Cancel") } }, title = { Text("Look up a word") },
        text = {
            LazyColumn {
                items(WORD.findAll(line.text).toList()) { m ->
                    Text(m.value, Modifier.fillMaxWidth().clickable {
                        picking = false
                        val (row, at) = spot.row.toUInt() to m.range.first.toUInt()
                        choose(reading.passage.choose(spot.side.toUInt(), row, at, row, at), false)
                    }.padding(vertical = 14.dp), style = style)
                }
            }
        },
    )
    val placed = remember(face, spot) { Placed() }
    DisposableEffect(face, spot) {
        face.placed[spot] = placed
        onDispose { if (face.placed[spot] === placed) face.placed.remove(spot) }
    }
    val length = line.text.length
    val words = chosen?.let { part(it, spot, length) }
    val noted = marks.filter { it.row.toInt() == spot.row && it.side.toInt() == spot.side }
    val colours = MaterialTheme.colorScheme
    val shown = remember(line, words, noted, colours) {
        buildAnnotatedString {
            // No line begins with a daṇḍa. Every letter stays where it is
            append(line.text.replace(BEFORE_STOP, "\u00a0"))
            for (s in line.styled) {
                val style = when (s.style) {
                    Style.ITALIC -> SpanStyle(fontStyle = FontStyle.Italic)
                    Style.BOLD -> SpanStyle(fontWeight = FontWeight.Bold)
                    Style.RAISED -> SpanStyle(colours.primary, .65.em, baselineShift = BaselineShift.Superscript)
                    Style.EDITORIAL -> SpanStyle(colours.outline)
                    Style.ADDED -> SpanStyle(colours.tertiary)
                    Style.VARIES -> SpanStyle(textDecoration = TextDecoration.Underline)
                }
                addStyle(style, s.start.toInt(), s.end.toInt())
            }
            // Drawn below, not by the text, which would fill the lines from top to bottom
            for (m in noted) addStringAnnotation("noted", "", m.start.toInt(), m.end.toInt().coerceAtMost(length))
            if (words != null && words.last <= length) addStringAnnotation("chosen", "", words.first, words.last)
        }
    }
    Text(
        shown,
        Modifier.semantics { customActions = actions }.drawBehind {
            val layout = placed.layout?.takeIf { it.layoutInput.text.length == shown.length } ?: return@drawBehind
            val out = 2.dp.toPx()
            fun each(tag: String, draw: (androidx.compose.ui.geometry.Rect) -> Unit) =
                shown.getStringAnnotations(tag, 0, shown.length).forEach { if (it.start < it.end) layout.boxes(it.start, it.end).forEach(draw) }
            val round = CornerRadius(5.dp.toPx())
            each("noted") {
                drawRoundRect(colours.tertiaryContainer.copy(alpha = .5f), it.topLeft - Offset(out, 0f), Size(it.width + 2 * out, it.height), round)
                drawLine(colours.tertiary, it.bottomLeft - Offset(0f, out), it.bottomRight - Offset(0f, out), 1.5.dp.toPx())
            }
            each("chosen") { drawRoundRect(colours.primary.copy(alpha = .24f), it.topLeft - Offset(out, 0f), Size(it.width + 2 * out, it.height), round) }
        }.onGloballyPositioned { placed.at = it; if (words != null) face.moved++ },
        style = style,
        onTextLayout = { placed.layout = it; if (words != null) face.moved++ },
    )
}
