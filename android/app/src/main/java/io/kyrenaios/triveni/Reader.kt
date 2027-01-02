package io.kyrenaios.triveni

import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.activity.compose.BackHandler
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.animateContentSize
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.ui.graphics.Brush
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.grid.*
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.em
import androidx.compose.foundation.selection.toggleable
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.LinkAnnotation
import androidx.compose.ui.text.TextLinkStyles
import androidx.compose.ui.text.withLink
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import io.kyrenaios.triveni.core.*
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

private enum class Sheet { Appearance, Versions, Passages, Companion, Write }

@Composable
fun look(desk: Desk, view: View = desk.settings.view): Look {
    val s = desk.settings
    fun family(role: Role) = desk.faces.of(s.face(role), role).family
    return Look(
        family(if (view.devanagari) Role.Devanagari else Role.Latin), view.devanagari, family(Role.Latin), family(Role.Tibetan), view.wylie, family(Role.Chinese),
        s.sanskrit, s.translation, s.tibetan, s.chinese, s.spacing,
    )
}

@Composable
fun ReaderScreen(desk: Desk) {
    val reading = desk.reading
    if (reading == null) {
        Box(Modifier.fillMaxSize(), Alignment.Center) { CircularProgressIndicator() }
        return
    }
    val settings = desk.settings
    val look = look(desk, reading.view)
    LaunchedEffect(settings.view) { desk.rewrite() }
    var turned by remember(reading) { mutableStateOf(false) }
    var chosen by remember(reading) { mutableStateOf<Choice?>(null) }
    var held by remember(reading) { mutableStateOf(false) }
    /** Of the word that the dictionary shows, which may be longer than what was touched. */
    var place by remember(reading, chosen) { mutableStateOf<Choice?>(null) }
    var sheet by remember { mutableStateOf<Sheet?>(null) }
    var tab by remember { mutableIntStateOf(0) }
    /** Ask about words: at once if that can be done. */
    fun explain(c: Choice) {
        chosen = null
        tab = 0
        sheet = Sheet.Companion
        if (settings.service in desk.connected) desk.ask(explaining(c)) else reading.talk.draft = explaining(c)
    }
    val word = chosen?.takeIf { !held && !it.whole && reading.lang(it.side.toInt()) in setOf("sa", "bo") }

    val flips = settings.flips && reading.shown.isNotEmpty()
    BackHandler(chosen != null || (flips && turned)) { if (chosen != null) chosen = null else turned = false }

    BoxWithConstraints {
    // Wide: what is a sheet on a phone stands beside the page. Broad or low: one bar for all
    val wide = maxWidth >= 840.dp && maxHeight >= 480.dp
    val oneBar = maxWidth >= 600.dp
    BackHandler(wide && sheet != null && sheet != Sheet.Write) { sheet = null }

    val passages = @Composable { modifier: Modifier ->
        Row(modifier, verticalAlignment = Alignment.CenterVertically) {
            IconButton({ desk.turn(-1) }, enabled = reading.at > 0) { Icon(Icons.left, "Previous passage") }
            TextButton({ sheet = Sheet.Passages }, Modifier.weight(1f, false)) {
                Text(shownName(reading.label), color = MaterialTheme.colorScheme.onSurface, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f, false))
                Icon(Icons.down, "Choose a passage", Modifier.padding(start = 4.dp).size(18.dp), MaterialTheme.colorScheme.onSurface)
            }
            IconButton({ desk.turn(1) }, enabled = reading.at in 0 until reading.names.lastIndex) { Icon(Icons.right, "Next passage") }
        }
    }
    val companions = @Composable {
        // The other side of the leaf has the colour of the other bank
        val colours = MaterialTheme.colorScheme
        if (flips) FilledIconButton(
            { chosen = null; turned = !turned },
            colors = if (turned) IconButtonDefaults.filledIconButtonColors(colours.tertiary, colours.onTertiary) else IconButtonDefaults.filledIconButtonColors(colours.primary, colours.onPrimary),
        ) {
            Icon(Icons.flip, if (turned) "Show the Sanskrit" else "Show the versions")
        }
        // In the pane these close it again
        fun open(which: Int) { if (wide && sheet == Sheet.Companion && tab == which) sheet = null else { tab = which; sheet = Sheet.Companion } }
        IconButton({ open(1) }) { Icon(Icons.notes, "Notes") }
        IconButton({ open(0) }, Modifier.padding(end = if (oneBar) 0.dp else 8.dp)) { Icon(Icons.ask, "Ask") }
    }

    CompositionLocalProvider(LocalPane provides wide) {
    Row {
    Scaffold(
        Modifier.weight(1f),
        topBar = {
            val title = @Composable {
                if (oneBar) passages(Modifier)
                // What is read, once the heading is out of sight
                else AnimatedVisibility(settings.row > 0, enter = fadeIn(), exit = fadeOut()) { Text(reading.title, maxLines = 1, overflow = TextOverflow.Ellipsis) }
            }
            val library = @Composable { IconButton({ desk.screens.add(Screen.Shelves) }) { Icon(Icons.books, "Library") } }
            val actions: @Composable RowScope.() -> Unit = {
                if (oneBar) companions()
                if (reading.versions.isNotEmpty()) TextButton({ sheet = if (wide && sheet == Sheet.Versions) null else Sheet.Versions }) {
                    Text("अ ཀ 文", Modifier.semantics { contentDescription = "Versions" }, fontSize = 15.sp, color = MaterialTheme.colorScheme.onSurface)
                }
                TextButton({ sheet = if (wide && sheet == Sheet.Appearance) null else Sheet.Appearance }) {
                    Text("Aa", Modifier.semantics { contentDescription = "Appearance" }, fontFamily = Serif, fontSize = 22.sp, color = MaterialTheme.colorScheme.onSurface)
                }
            }
            Column {
                if (oneBar) TopAppBar(title, navigationIcon = library, actions = actions) else CenterAlignedTopAppBar(title, navigationIcon = library, actions = actions)
                // How far into the work this is
                if (reading.names.size > 1) Box(Modifier.fillMaxWidth().height(2.dp).background(MaterialTheme.colorScheme.surfaceContainerHigh)) {
                    val far by animateFloatAsState((reading.at + 1f) / reading.names.size, label = "far")
                    Box(Modifier.fillMaxWidth(far).fillMaxHeight().background(MaterialTheme.colorScheme.primary.copy(alpha = .7f)))
                }
            }
        },
    ) { inside ->
        Box(Modifier.padding(top = inside.calculateTopPadding()).fillMaxSize()) {
            key(reading) {
                Leaf(
                    reading, look, reading.entries.flatMap { it.marks }, settings.row to settings.offset,
                    { row, offset -> settings.row = row; settings.offset = offset },
                    flips, turned, { turned = it }, place ?: chosen, { c, h -> chosen = c; held = h },
                    Modifier.fillMaxSize(),
                )
            }
            // The text fades out under the toolbar, which floats
            val ground = MaterialTheme.colorScheme.surface
            val c = chosen
            val choosing = c != null && word == null
            Column(
                Modifier.align(Alignment.BottomCenter).fillMaxWidth()
                    .then(if (oneBar && !choosing) Modifier else Modifier.background(Brush.verticalGradient(0f to Color.Transparent, .3f to ground.copy(alpha = .9f), .55f to ground)))
                    .navigationBarsPadding().padding(start = 12.dp, top = 28.dp, end = 12.dp, bottom = 10.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                Incoming(desk)
                if (c != null && choosing) Floating {
                    if (!c.whole) Glance(desk, reading, c, look) { held = false }
                    ChoiceBar(
                        onUnderline = { desk.addNote(c, ""); chosen = null },
                        onNote = { sheet = Sheet.Write },
                        onAsk = { reading.talk.draft = "About “${c.text.replace('\n', ' ')}” (${c.place}): "; chosen = null; tab = 0; sheet = Sheet.Companion },
                        onClear = { chosen = null },
                    )
                } else if (!oneBar) Floating {
                    Row(Modifier.height(60.dp).padding(horizontal = 6.dp), verticalAlignment = Alignment.CenterVertically) { passages(Modifier.weight(1f)); companions() }
                }
            }
        }
    }

    if (word != null) WordSheet(
        desk, reading, word, look, { place = it }, onNote = { chosen = place ?: word; held = true; sheet = Sheet.Write }, onAsk = { explain(it) }, onClose = { chosen = null },
    )
    else when (sheet) {
        Sheet.Appearance -> AppearanceSheet(desk) { sheet = null }
        Sheet.Versions -> VersionsSheet(desk, reading) { sheet = null }
        Sheet.Passages -> PassageSheet(desk, reading) { sheet = null }
        Sheet.Companion -> CompanionSheet(desk, reading, look, tab, { tab = it }, { reading.jump = it; turned = false; if (!wide) sheet = null }) { sheet = null }
        Sheet.Write -> WriteSheet(chosen, chosen?.let { look.family(reading.lang(it.side.toInt())) },  "", { sheet = null }) { desk.addNote(chosen, it); chosen = null; sheet = null }
        null -> {}
    }
    }
    }
    }
}

/** Whether there is room for a pane beside the page. */
private val LocalPane = staticCompositionLocalOf { false }

/** A sheet from below, or on a wide screen a pane at the side. */
@Composable
private fun Drawer(onClose: () -> Unit, scrim: Color = BottomSheetDefaults.ScrimColor, whole: Boolean = false, content: @Composable ColumnScope.() -> Unit) {
    if (!LocalPane.current) return ModalBottomSheet(onClose, sheetState = rememberModalBottomSheetState(whole), scrimColor = scrim, content = content)
    Surface(Modifier.width(400.dp).fillMaxHeight(), color = MaterialTheme.colorScheme.surfaceContainerLow) {
        Column(Modifier.windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.Vertical + WindowInsetsSides.End))) {
            IconButton(onClose, Modifier.align(Alignment.End).padding(end = 8.dp)) { Icon(Icons.close, "Close") }
            content()
        }
    }
}

/** What floats over the foot of the page. */
@Composable
private fun Floating(content: @Composable ColumnScope.() -> Unit) = Surface(
    Modifier.widthIn(max = 560.dp).fillMaxWidth(), RoundedCornerShape(30.dp), MaterialTheme.colorScheme.surfaceContainerHigh, shadowElevation = 6.dp,
) { Column(Modifier.animateContentSize(), content = content) }

/** The lexicon's answer for a word: null while it is looked for, or if there is no dictionary for it. */
@Composable
private fun looked(desk: Desk, reading: Reading, word: Choice): Pair<Boolean, Looked?> {
    val lexicon = desk.lexicon
    return produceState<Pair<Boolean, Looked?>>(false to null, word, lexicon) {
        value = false to null
        value = (lexicon != null) to lexicon?.let { withContext(Dispatchers.IO) { runCatching { it.look(reading.passage, word) }.getOrNull() } }
    }.value
}

/** Tibetan in Wylie's letters and as it is said, small: an aid for learners. */
@Composable
private fun Aid(wylie: String, phonetics: String, look: Look) = Text(
    buildAnnotatedString {
        if (!look.wylie) append(wylie)
        if (phonetics.isNotEmpty()) {
            if (length > 0) append("  ·  ")
            withStyle(SpanStyle(fontStyle = FontStyle.Italic)) { append(phonetics) }
        }
    },
    color = MaterialTheme.colorScheme.onSurfaceVariant, fontFamily = look.latin, fontSize = 15.sp, maxLines = 2, overflow = TextOverflow.Ellipsis,
)

/** What a word is, in short. The dictionary opens at a touch, and until then the handles are free. */
@Composable
private fun Glance(desk: Desk, reading: Reading, word: Choice, look: Look, onOpen: () -> Unit) {
    val (_, looked) = looked(desk, reading, word)
    val first = looked?.words?.getOrNull(looked.first.toInt()) ?: return
    val quiet = MaterialTheme.colorScheme.onSurfaceVariant
    Row(
        Modifier.fillMaxWidth().clickable(onClickLabel = "Open the dictionary", onClick = onOpen).padding(start = 20.dp, top = 12.dp, end = 16.dp, bottom = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(Modifier.weight(1f)) {
            if (looked.tibetan) {
                Text(first.form, fontFamily = look.family("bo"), fontSize = 21.sp, lineHeight = 34.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                Aid(first.wylie, first.phonetics, look)
            } else {
                Text(looked.words.joinToString(" ") { it.form }, fontFamily = look.latin, fontSize = 21.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                Text(first.grammar.ifEmpty { "Look it up" }, color = quiet, style = MaterialTheme.typography.bodyMedium, maxLines = 1, overflow = TextOverflow.Ellipsis)
            }
        }
        Icon(Icons.right, null, Modifier.size(20.dp), quiet)
    }
    HorizontalDivider(Modifier.padding(horizontal = 20.dp), color = MaterialTheme.colorScheme.outlineVariant)
}

/** What can be done with the words that were chosen. */
@Composable
private fun ChoiceBar(onUnderline: () -> Unit, onNote: () -> Unit, onAsk: () -> Unit, onClear: () -> Unit) = Row(
    Modifier.height(60.dp).padding(horizontal = 6.dp), verticalAlignment = Alignment.CenterVertically,
) {
    @Composable
    fun action(name: String, icon: androidx.compose.ui.graphics.vector.ImageVector, act: () -> Unit) = TextButton(act, contentPadding = PaddingValues(horizontal = 10.dp)) {
        Icon(icon, null, Modifier.size(20.dp))
        Text(name, Modifier.padding(start = 6.dp), maxLines = 1)
    }
    action("Underline", Icons.underline, onUnderline)
    action("Note", Icons.note, onNote)
    action("Ask", Icons.ask, onAsk)
    Spacer(Modifier.weight(1f))
    IconButton(onClear) { Icon(Icons.close, "Clear the choice") }
}

/** A run of an entry, where a page that it leads to can be opened. */
@Composable
fun spelled(spans: List<Span>): AnnotatedString {
    val colours = MaterialTheme.colorScheme
    return buildAnnotatedString {
        for (s in spans) {
            val style = SpanStyle(
                color = if (s.link != null) colours.primary else if (s.aside) colours.onSurfaceVariant else Color.Unspecified,
                fontSize = if (s.aside) .88.em else TextUnit.Unspecified,
                fontWeight = if (s.bold) FontWeight.Bold else null,
                fontStyle = if (s.italic) FontStyle.Italic else null,
            )
            val link = s.link
            if (link != null) withLink(LinkAnnotation.Url(link, TextLinkStyles(style))) { append(s.text) } else withStyle(style) { append(s.text) }
        }
    }
}

/** What the dictionaries say of a word. */
@Composable
private fun WordSheet(
    desk: Desk, reading: Reading, word: Choice, look: Look,
    /** Mark the word that is shown, if it is longer than what was touched. */
    onPlace: (Choice?) -> Unit,
    onNote: () -> Unit, onAsk: (Choice) -> Unit, onClose: () -> Unit,
) {
    val (ready, looked) = looked(desk, reading, word)
    val tibetan = reading.lang(word.side.toInt()) == "bo"
    var at by remember(looked) { mutableIntStateOf(looked?.first?.toInt() ?: 0) }
    val now = looked?.words?.getOrNull(at)
    val here = now?.place ?: word
    LaunchedEffect(now) { onPlace(now?.place) }
    val quiet = MaterialTheme.colorScheme.onSurfaceVariant
    Drawer(onClose, Color.Transparent) {
        Column(Modifier.padding(horizontal = 20.dp).fillMaxWidth().then(if (LocalPane.current) Modifier else Modifier.heightIn(max = 480.dp))) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Column(Modifier.weight(1f)) {
                    Text(
                        here.text, fontFamily = look.family(if (tibetan) "bo" else "sa"),
                        fontSize = if (here.text.length > 22) 22.sp else 29.sp, lineHeight = if (tibetan && !look.wylie) 48.sp else 42.sp,
                    )
                    if (looked?.tibetan == true) Aid(now?.wylie ?: looked.wylie, now?.phonetics ?: looked.phonetics, look)
                    // In Devanagari its letters are an aid as well
                    else if (look.devanagari) Text(word.quote, color = quiet, fontFamily = look.latin, fontSize = 16.sp)
                }
                IconButton({ desk.addNote(here, ""); onClose() }) { Icon(Icons.underline, "Underline") }
                IconButton(onNote) { Icon(Icons.note, "Write a note") }
            }
            // What the reader wrote about it
            val row = word.fromRow
            for (e in reading.entries.filter { e -> e.body.isNotEmpty() && e.marks.any { it.side == word.side && it.row == row && it.start < word.to && it.end > word.from } }) {
                Text(e.body, Modifier.padding(vertical = 5.dp), fontFamily = look.latin, fontSize = 17.sp, maxLines = 6, overflow = TextOverflow.Ellipsis)
            }
            for (other in looked?.readings.orEmpty()) Text(other, Modifier.padding(vertical = 3.dp), MaterialTheme.colorScheme.tertiary, fontFamily = look.latin, fontSize = 16.sp)
            // The words that it is made of, or those that it may be part of
            val only = looked?.words?.singleOrNull()
            if (only != null && !tibetan && only.form == word.quote) { if (only.grammar.isNotEmpty()) Box(Modifier.padding(bottom = 10.dp)) { Pill(only.grammar + if (only.checked) " ✓" else "") } }
            else if (looked != null && looked.words.isNotEmpty() && (looked.words.size > 1 || !tibetan)) FlowRow(
                Modifier.padding(vertical = 8.dp), horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp),
            ) { looked.words.forEachIndexed { i, w -> Part(w, i == at, look, tibetan) { at = i } } }
            now?.other?.let { Text("Or $it, with “not”: the text has no sign of which.", Modifier.padding(bottom = 6.dp), quiet, style = MaterialTheme.typography.bodyMedium) }
            FilledTonalButton({ onAsk(here) }, Modifier.fillMaxWidth()) { Icon(Icons.ask, null, Modifier.size(20.dp)); Text("Explain here", Modifier.padding(start = 8.dp)) }
            when {
                desk.lexicon == null || !ready -> LinearProgressIndicator(Modifier.fillMaxWidth().padding(vertical = 16.dp))
                looked == null -> Text("This is more than a word. Touch one, to look it up.", Modifier.padding(vertical = 16.dp))
                now == null -> Text("The dictionaries have no entry for it.", Modifier.padding(vertical = 16.dp))
                else -> Entries(desk.lexicon!!, tibetan, now, looked.parsed, look)
            }
        }
    }
}

/** One of the words, to see its entries. */
@Composable
private fun Part(w: Meant, here: Boolean, look: Look, tibetan: Boolean, onOpen: () -> Unit) {
    val colours = MaterialTheme.colorScheme
    Surface(
        onOpen, Modifier.semantics { selected = here }, shape = MaterialTheme.shapes.medium,
        color = if (here) colours.primaryContainer else colours.surfaceContainerHighest, contentColor = if (here) colours.onPrimaryContainer else colours.onSurface,
    ) {
        Column(Modifier.padding(horizontal = 12.dp, vertical = 7.dp)) {
            Text(w.form, fontFamily = look.family(if (tibetan) "bo" else "en"), fontSize = if (tibetan && !look.wylie) 17.sp else 19.sp, lineHeight = if (tibetan && !look.wylie) 28.sp else 23.sp)
            if (tibetan) { if (w.phonetics.isNotEmpty()) Text(w.phonetics, fontFamily = look.latin, fontStyle = FontStyle.Italic, fontSize = 14.sp) }
            else if (w.grammar.isNotEmpty()) Text(w.grammar + if (w.checked) " ✓" else "", style = MaterialTheme.typography.bodySmall)
        }
    }
}

@Composable
private fun ColumnScope.Entries(lexicon: Lexicon, tibetan: Boolean, word: Meant, parsed: Boolean, look: Look) {
    val books by produceState<List<Book>?>(null, lexicon, tibetan, word.key) {
        value = null
        value = withContext(Dispatchers.IO) { runCatching { lexicon.entries(tibetan, word.key) }.getOrDefault(emptyList()) }
    }
    val quiet = MaterialTheme.colorScheme.onSurfaceVariant
    val all = books ?: return LinearProgressIndicator(Modifier.fillMaxWidth().padding(vertical = 16.dp))
    LazyColumn(Modifier.weight(1f, false), contentPadding = PaddingValues(top = 6.dp, bottom = 24.dp)) {
        if (all.isEmpty()) item { Text("No entry for ${word.key}.", Modifier.padding(vertical = 10.dp)) }
        for (book in all) {
            if (book.under != null) item { Text("Under ${book.under}:", Modifier.padding(top = 8.dp), quiet) }
            items(book.entries) { entry ->
                Column(Modifier.padding(top = 10.dp), verticalArrangement = Arrangement.spacedBy(5.dp)) {
                    // Hopkins has the word itself there, which stands above already; the others have what it means
                    if (entry.head.isNotEmpty() && !(tibetan && entry.head == word.key)) Text(entry.head, fontFamily = look.latin, fontSize = 20.sp, fontWeight = FontWeight.Bold)
                    for (sense in entry.senses) Text(spelled(sense), fontFamily = look.latin, fontSize = 17.sp, lineHeight = 23.sp)
                }
            }
            item { Text(spelled(book.credit), Modifier.padding(top = 8.dp, bottom = 4.dp), quiet, style = MaterialTheme.typography.bodySmall) }
        }
        if (parsed && !tibetan) item {
            Text("The words were split and parsed by a program, which is sometimes wrong. ✓ marks those that were corrected.", Modifier.padding(top = 8.dp), quiet, style = MaterialTheme.typography.bodySmall)
        }
    }
}

/** Which translations, and which texts of other canons, are shown. */
@Composable
private fun VersionsSheet(desk: Desk, reading: Reading, onClose: () -> Unit) = Drawer(onClose, Color.Transparent) {
    val s = desk.settings
    val rivers = LocalRivers.current
    Column(Modifier.verticalScroll(rememberScrollState()).padding(bottom = 24.dp)) {
        Text("Beside the Sanskrit", Modifier.padding(horizontal = 20.dp), style = MaterialTheme.typography.titleLarge)
        for (v in reading.versions) {
            val on = v.name in reading.shown
            ListItem(
                { Text(v.name) },
                Modifier.toggleable(on, role = androidx.compose.ui.semantics.Role.Checkbox) { desk.toggle(v.name) },
                supportingContent = {
                    Column {
                        if (v.filled < .995) Text("Has ${Math.round(v.filled * 100)}% of the rows")
                        Text(v.origin, maxLines = 3, overflow = TextOverflow.Ellipsis)
                    }
                },
                leadingContent = { Box(Modifier.size(4.dp, 36.dp).background(rivers.of(v.lang), RoundedCornerShape(2.dp))) },
                trailingContent = { Checkbox(on, null) },
                colors = ListItemDefaults.colors(Color.Transparent),
            )
        }
        HorizontalDivider(Modifier.padding(vertical = 8.dp))
        Letters(s)
    }
}

/** In which letters the texts are written. */
@Composable
private fun Letters(s: Settings) {
    Switched("Sanskrit in Devanagari", "बुद्धः, and not buddhaḥ", s.devanagari) { s.devanagari = it }
    Switched("Tibetan in Wylie’s letters", "sangs rgyas, and not སངས་རྒྱས་", s.wylie) { s.wylie = it }
    Switched("Added sandhi", "AI joined the words where an edition leaves them apart", s.sandhi) { s.sandhi = it }
}

@Composable
private fun Switched(title: String, about: String, on: Boolean, set: (Boolean) -> Unit) = ListItem(
    { Text(title) }, Modifier.toggleable(on, role = androidx.compose.ui.semantics.Role.Switch, onValueChange = set),
    supportingContent = { Text(about) }, trailingContent = { Switch(on, null) }, colors = ListItemDefaults.colors(Color.Transparent),
)

@Composable
private fun AppearanceSheet(desk: Desk, onClose: () -> Unit) = Drawer(onClose, Color.Transparent) {
    val s = desk.settings
    Column(Modifier.verticalScroll(rememberScrollState()).padding(bottom = 24.dp)) {
        Column(Modifier.padding(horizontal = 20.dp)) {
            SingleChoiceSegmentedButtonRow(Modifier.fillMaxWidth().padding(bottom = 8.dp)) {
                SegmentedButton(!s.flips, { s.flips = false }, SegmentedButtonDefaults.itemShape(0, 2)) { Text("Row by row") }
                SegmentedButton(s.flips, { s.flips = true }, SegmentedButtonDefaults.itemShape(1, 2)) { Text("Sanskrit only") }
            }
            if (s.flips) Text("Swipe sideways to turn the page over to the versions.", Modifier.padding(bottom = 8.dp), MaterialTheme.colorScheme.onSurfaceVariant, style = MaterialTheme.typography.bodyMedium)
            Measure("Sanskrit", s.sanskrit, 14f..36f, "%.0f") { s.sanskrit = Math.round(it).toFloat() }
            Measure("English", s.translation, 12f..32f, "%.0f") { s.translation = Math.round(it).toFloat() }
            Measure("Tibetan", s.tibetan, 12f..36f, "%.0f") { s.tibetan = Math.round(it).toFloat() }
            Measure("Chinese", s.chinese, 12f..32f, "%.0f") { s.chinese = Math.round(it).toFloat() }
            Measure("Spacing", s.spacing, 1.1f..2f, "%.2f") { s.spacing = Math.round(it * 20) / 20f }
        }
        HorizontalDivider(Modifier.padding(vertical = 8.dp))
        Letters(s)
        HorizontalDivider(Modifier.padding(vertical = 8.dp))
        for (role in Role.entries) {
            val face = desk.faces.of(s.face(role), role)
            Row(
                Modifier.fillMaxWidth().clickable { desk.choosing = role; desk.screens.add(Screen.Face); onClose() }.padding(horizontal = 20.dp, vertical = 14.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(role.title, Modifier.weight(1f))
                Text(face.name, color = MaterialTheme.colorScheme.onSurfaceVariant, maxLines = 1)
                Icon(Icons.right, null, Modifier.padding(start = 8.dp).size(18.dp))
            }
        }
    }
}

@Composable
private fun Measure(name: String, value: Float, range: ClosedFloatingPointRange<Float>, format: String, set: (Float) -> Unit) = Row(verticalAlignment = Alignment.CenterVertically) {
    Text(name, Modifier.width(96.dp))
    Slider(value, set, Modifier.weight(1f), valueRange = range)
    Text(format.format(java.util.Locale.ROOT, value), Modifier.padding(start = 12.dp).width(36.dp))
}

/** The passages of the work, and a field for a reference. */
@Composable
private fun PassageSheet(desk: Desk, reading: Reading, onClose: () -> Unit) = Drawer(onClose) {
    val scope = rememberCoroutineScope()
    var wanted by remember { mutableStateOf("") }
    var missing by remember { mutableStateOf(false) }
    fun go() { if (wanted.isNotBlank()) scope.launch { if (desk.goTo(wanted)) onClose() else missing = true } }
    Column(Modifier.padding(horizontal = 20.dp)) {
        Text(reading.title, style = MaterialTheme.typography.titleLarge)
        OutlinedTextField(
            wanted, { wanted = it; missing = false }, Modifier.fillMaxWidth().padding(vertical = 12.dp),
            label = { Text("Go to a row, such as ${reading.lines.first().reference}") },
            isError = missing, supportingText = if (missing) ({ Text("There is no such row in this text.") }) else null,
            singleLine = true, keyboardOptions = KeyboardOptions(imeAction = ImeAction.Go), keyboardActions = KeyboardActions(onGo = { go() }),
            trailingIcon = { IconButton({ go() }) { Icon(Icons.right, "Go") } },
        )
        LazyVerticalGrid(
            GridCells.Adaptive(132.dp), state = rememberLazyGridState((reading.at - 4).coerceAtLeast(0)), contentPadding = PaddingValues(bottom = 24.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp),
        ) { items(reading.names.size) { i -> Place(shownName(reading.names[i]), i == reading.at) { desk.openFrom(reading.file, i); onClose() } } }
    }
}

/** Questions; the reader's notes, those that came with the text, and where it is from. */
@Composable
private fun CompanionSheet(
    desk: Desk, reading: Reading, look: Look, tab: Int, onTab: (Int) -> Unit, onPlace: (Int) -> Unit, onClose: () -> Unit,
) = Drawer(onClose, whole = tab == 0) {
    var writing by remember { mutableStateOf<Jotting?>(null) }
    var fresh by remember { mutableStateOf(false) }
    val remarks = remember(reading) { reading.passage.remarks() }
    PrimaryTabRow(tab, containerColor = Color.Transparent) {
        listOf("Ask", "Notes", "Source").forEachIndexed { i, name -> Tab(tab == i, { onTab(i) }, text = { Text(name) }) }
    }
    val quiet = MaterialTheme.colorScheme.onSurfaceVariant
    if (tab == 0) {
        LaunchedEffect(desk.settings.service) { if (desk.models.isEmpty() && desk.settings.service in desk.connected) desk.listModels() }
        AskTab(desk, reading, look, onPlace) { onClose(); desk.screens.add(Screen.Connect) }
    } else if (tab == 1) LazyColumn(Modifier.fillMaxWidth(), contentPadding = PaddingValues(20.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        item { FilledTonalButton({ fresh = true }) { Text("Write about the passage") } }
        if (reading.entries.isNotEmpty()) item { Text("Yours", color = quiet) }
        items(reading.entries, { it.id }) { e ->
            val first = e.marks.firstOrNull()
            Card(Modifier.fillMaxWidth().clickable(first != null, "Show in the text") { first?.let { onPlace(it.row.toInt()) } }) {
                Row(Modifier.padding(start = 16.dp, top = 4.dp), verticalAlignment = Alignment.CenterVertically) {
                    Text(if (e.place.isEmpty()) "The passage" else e.place, Modifier.weight(1f), MaterialTheme.colorScheme.secondary)
                    IconButton({ writing = e }) { Icon(Icons.note, "Edit", Modifier.size(20.dp)) }
                    IconButton({ desk.deleteNote(e.id) }) { Icon(Icons.bin, "Delete", Modifier.size(20.dp)) }
                }
                Column(Modifier.padding(start = 16.dp, end = 16.dp, bottom = 14.dp)) {
                    if (e.quote.isNotEmpty()) Text(e.quote, fontFamily = look.copy(wylie = false).family(e.lang), fontSize = 18.sp, lineHeight = if (e.lang == "bo") 31.sp else 25.sp, maxLines = 6, overflow = TextOverflow.Ellipsis)
                    if (e.lost) Text("These words are not in the text any more.", color = quiet, style = MaterialTheme.typography.bodySmall)
                    if (e.body.isNotEmpty()) Text(e.body, fontFamily = look.latin, fontSize = 17.sp)
                    if (e.model.isNotEmpty()) Text("By ${e.model}", color = quiet, style = MaterialTheme.typography.bodySmall)
                }
            }
        }
        if (remarks.isNotEmpty()) item { Text("Other editions", color = quiet) }
        items(remarks) { r ->
            Card(Modifier.fillMaxWidth(), colors = CardDefaults.outlinedCardColors(), border = CardDefaults.outlinedCardBorder()) {
                Column(Modifier.padding(16.dp)) {
                    Text(r.place, color = MaterialTheme.colorScheme.secondary)
                    Text(r.body, fontFamily = look.latin, fontSize = 17.sp)
                }
            }
        }
    } else {
        val uris = androidx.compose.ui.platform.LocalUriHandler.current
        val about = remember(reading) { reading.passage.about() }
        val note = remember(reading) { reading.passage.editionNote() }
        Column(Modifier.verticalScroll(rememberScrollState()).padding(20.dp), verticalArrangement = Arrangement.spacedBy(14.dp)) {
            if (about.summary.isNotEmpty()) Text(about.summary, fontFamily = look.latin, fontSize = 17.sp, lineHeight = 23.sp)
            @Composable
            fun field(name: String, value: String) {
                if (value.isNotEmpty()) Column { Text(name, color = quiet, style = MaterialTheme.typography.labelMedium); Text(value, style = MaterialTheme.typography.bodyMedium) }
            }
            field("How much is here", about.coverage)
            field("Edition", about.edition)
            field("Electronic text", about.etext)
            field("What is marked", note)
            field("Source", about.source)
            field("Terms", about.terms)
            if (reading.passage.parsed()) field("Words", "Split and parsed by a program, for DharmaNexus, and sometimes wrong. Words marked ✓ were corrected after a check.")
            for (v in reading.versions) field("${v.name} · ${Math.round(v.filled * 100)}% of the rows", v.origin)
            if (about.summary.isNotEmpty()) field("About the description", "By DharmaNexus, written in part by AI.")
            if (about.link.startsWith("http")) TextButton({ runCatching { uris.openUri(about.link) } }) { Text("Open the source in the browser") }
        }
    }
    writing?.let { e -> WriteSheet(null, null, e.body, { writing = null }) { desk.rewriteNote(e.id, it); writing = null } }
    if (fresh) WriteSheet(null, null, "", { fresh = false }) { desk.addNote(null, it); fresh = false }
}

@Composable
private fun WriteSheet(on: Choice?, family: androidx.compose.ui.text.font.FontFamily?, first: String, onClose: () -> Unit, onKeep: (String) -> Unit) = ModalBottomSheet(onClose, sheetState = rememberModalBottomSheetState(true)) {
    var body by remember { mutableStateOf(first) }
    Column(Modifier.padding(horizontal = 20.dp).padding(bottom = 20.dp).imePadding()) {
        if (on != null) Text(on.text, fontFamily = family, fontSize = 20.sp, lineHeight = 32.sp, maxLines = 4, overflow = TextOverflow.Ellipsis)
        OutlinedTextField(body, { body = it }, Modifier.fillMaxWidth().padding(vertical = 12.dp), label = { Text("Note") }, minLines = 3, maxLines = 10)
        Button({ onKeep(body.trim()) }, Modifier.align(Alignment.End), enabled = body.isNotBlank()) { Text("Keep") }
    }
}
