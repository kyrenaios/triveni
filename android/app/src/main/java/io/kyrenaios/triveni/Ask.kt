package io.kyrenaios.triveni

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalUriHandler
import androidx.compose.ui.text.*
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import io.kyrenaios.triveni.core.*
import kotlinx.coroutines.*

val Service.title get() = if (this == Service.GEMINI) "Gemini" else "Claude"

/** The questions about a passage, for as long as it is open. */
class Talk {
    val exchanges = mutableStateListOf<Exchange>()
    var saved by mutableStateOf(emptyList<Exchange>())
    /** Waiting for its answer. */
    var pending by mutableStateOf<String?>(null)
    var trouble by mutableStateOf<String?>(null)
    /** Written, but not asked yet. */
    var draft by mutableStateOf("")
    var job: Job? = null

    fun stop() {
        job?.cancel()
        pending?.let { if (draft.isEmpty()) draft = it }
        pending = null
    }
}

fun explaining(c: Choice) = "What does “${c.quote.replace('\n', ' ')}” (${c.place}) mean here? Give its form, its sense in this passage, and any nuance."

@Composable
fun AskTab(desk: Desk, reading: Reading, look: Look, onPlace: (Int) -> Unit, onConnect: () -> Unit) {
    val talk = reading.talk
    val settings = desk.settings
    val ready = desk.connected.contains(settings.service)
    val scroll = rememberScrollState()
    LaunchedEffect(talk.exchanges.size, talk.pending) { if (talk.pending != null) scroll.animateScrollTo(scroll.maxValue) }
    Column(Modifier.fillMaxWidth().imePadding()) {
        Column(Modifier.weight(1f, false).verticalScroll(scroll).padding(horizontal = 20.dp, vertical = 12.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
            val quiet = MaterialTheme.colorScheme.onSurfaceVariant
            if (talk.exchanges.isEmpty() && talk.pending == null) {
                Text("Answers rest on the text in front of you, with its versions, and cite its rows.", color = quiet)
                for (s in talk.saved) SavedRow(s) { talk.exchanges.add(s) }
                for (idea in IDEAS.filter { i -> talk.saved.none { it.question == i } }) {
                    OutlinedButton({ desk.ask(idea) }, Modifier.fillMaxWidth(), enabled = ready) { Text(idea, Modifier.fillMaxWidth()) }
                }
            }
            for (e in talk.exchanges) ExchangeView(desk, reading, e, look, onPlace)
            talk.pending?.let {
                Question(it)
                Row(verticalAlignment = Alignment.CenterVertically) {
                    CircularProgressIndicator(Modifier.size(22.dp), strokeWidth = 2.dp)
                    Text("${desk.model?.name ?: settings.service.title} is reading…", Modifier.weight(1f).padding(start = 12.dp), quiet)
                    TextButton(talk::stop) { Text("Stop") }
                }
            }
            talk.trouble?.let { Text(it, color = MaterialTheme.colorScheme.error) }
            if (talk.exchanges.isNotEmpty() && talk.pending == null) TextButton({ talk.exchanges.clear(); talk.trouble = null }) { Text("Start over") }
        }
        if (!ready) {
            Column(Modifier.padding(20.dp)) {
                Text("To ask, connect an AI service with a key of your own.")
                Button(onConnect, Modifier.fillMaxWidth().padding(top = 8.dp)) { Text("Connect an AI") }
            }
            return@Column
        }
        Card(Modifier.fillMaxWidth().padding(12.dp)) {
            TextField(
                talk.draft, { talk.draft = it }, Modifier.fillMaxWidth(), placeholder = { Text("Ask about this passage") }, maxLines = 6,
                colors = TextFieldDefaults.colors(
                    focusedContainerColor = Color.Transparent, unfocusedContainerColor = Color.Transparent,
                    focusedIndicatorColor = Color.Transparent, unfocusedIndicatorColor = Color.Transparent,
                ),
            )
            Row(Modifier.padding(start = 4.dp, end = 8.dp, bottom = 4.dp), verticalAlignment = Alignment.CenterVertically) {
                val modes = remember { modes() }
                Choose(modes[settings.mode.coerceIn(modes.indices)], modes) { settings.mode = it }
                val offered = desk.models
                Box(Modifier.weight(1f)) { Choose(desk.model?.name ?: settings.service.title, offered.map { it.name } + "Service and key…") { if (it < offered.size) desk.use(offered[it]) else onConnect() } }
                FilledIconButton({ desk.ask(talk.draft.trim()); talk.draft = "" }, enabled = talk.draft.isNotBlank() && talk.pending == null) { Icon(Icons.up, "Ask") }
            }
        }
    }
}

private val IDEAS = listOf("What happens here, and why does it matter?", "Walk me through the hardest sentence", "Which words carry the most weight?")

@Composable
private fun Choose(now: String, all: List<String>, choose: (Int) -> Unit) = Box {
    var open by remember { mutableStateOf(false) }
    TextButton({ open = true }) {
        Text(now, Modifier.weight(1f, false), maxLines = 1, overflow = TextOverflow.Ellipsis)
        Icon(Icons.down, null, Modifier.padding(start = 4.dp).size(16.dp))
    }
    DropdownMenu(open, { open = false }) { all.forEachIndexed { i, name -> DropdownMenuItem({ Text(name) }, { open = false; choose(i) }) } }
}

@Composable
private fun SavedRow(e: Exchange, onOpen: () -> Unit) = Card(onOpen, Modifier.fillMaxWidth()) {
    Column(Modifier.padding(14.dp)) {
        Text(e.question, maxLines = 3, overflow = TextOverflow.Ellipsis)
        Text("Saved · ${e.model}", color = MaterialTheme.colorScheme.onSurfaceVariant, style = MaterialTheme.typography.bodySmall)
    }
}

@Composable
private fun Question(text: String) = Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.End) {
    Surface(Modifier.padding(start = 40.dp), MaterialTheme.shapes.large, MaterialTheme.colorScheme.secondaryContainer) { Text(text, Modifier.padding(horizontal = 14.dp, vertical = 10.dp)) }
}

/** The spans of an answer; the places it cites can be tapped. */
@Composable
private fun answered(spans: List<Span>, onPlace: (String) -> Unit): AnnotatedString {
    val colours = MaterialTheme.colorScheme
    return buildAnnotatedString {
        for (s in spans) {
            val style = SpanStyle(
                color = when { s.unknown -> colours.error; s.cites != null -> colours.primary; s.original -> colours.tertiary; else -> Color.Unspecified },
                fontWeight = if (s.bold) FontWeight.Bold else null,
                fontStyle = if (s.italic || s.original) FontStyle.Italic else null,
                textDecoration = if (s.unknown) TextDecoration.LineThrough else null,
            )
            val place = s.cites
            if (place != null && !s.unknown) withLink(LinkAnnotation.Clickable(place, TextLinkStyles(style)) { onPlace(place) }) { append(s.text) }
            else withStyle(style) { append(s.text) }
        }
    }
}

@Composable
private fun ExchangeView(desk: Desk, reading: Reading, e: Exchange, look: Look, onPlace: (Int) -> Unit) {
    val answer = remember(e) { reading.passage.answer(e.answer) }
    val place = { at: String -> reading.passage.find(at)?.let { onPlace(it.toInt()) }; Unit }
    Question(e.question)
    SelectionContainer {
        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            for (b in answer.blocks) {
                val text = answered(b.spans, place)
                when (b.kind) {
                    BlockKind.HEADING -> Text(text, fontFamily = look.latin, fontSize = 20.sp, fontWeight = FontWeight.Bold)
                    BlockKind.ITEM -> Row { Text("•", Modifier.padding(end = 10.dp)); Text(text, fontFamily = look.latin, fontSize = 17.sp, lineHeight = 24.sp) }
                    BlockKind.QUOTE -> Text(text, Modifier.padding(start = 16.dp), fontFamily = look.latin, fontSize = 17.sp, lineHeight = 24.sp)
                    BlockKind.TEXT -> Text(text, fontFamily = look.latin, fontSize = 17.sp, lineHeight = 24.sp)
                }
            }
        }
    }
    val quiet = MaterialTheme.colorScheme.onSurfaceVariant
    val cited = when {
        answer.unknown.isNotEmpty() -> "not in the passage: ${answer.unknown.joinToString(", ")}"
        answer.cited > 0u -> "${answer.cited} citations, all found in the passage"
        else -> "cites no rows"
    }
    Text("${e.model} · $cited", color = if (answer.unknown.isEmpty()) quiet else MaterialTheme.colorScheme.error, style = MaterialTheme.typography.bodySmall)
    for (p in answer.proposals) Proposed(desk, reading, p, e.model, look)
    if (answer.garbled) Text("It also wrote notes that cannot be read.", color = quiet, style = MaterialTheme.typography.bodySmall)
    val saved = reading.talk.saved.any { it.question == e.question && it.answer == e.answer }
    Row {
        TextButton({ desk.keep(e, !saved) }) { Text(if (saved) "Forget" else "Save") }
        TextButton({ desk.addNote(null, e.answer, e.model) }) { Text("Add as note") }
        TextButton({ desk.ask(e.question, again = e) }, enabled = reading.talk.pending == null) { Text("Ask again") }
    }
}

/** A note that the AI wrote, to take or to leave. */
@Composable
private fun Proposed(desk: Desk, reading: Reading, p: Proposal, model: String, look: Look) = Card(Modifier.fillMaxWidth()) {
    val on = p.on
    val taken = reading.entries.any { it.body == p.body }
    Column(Modifier.fillMaxWidth().padding(start = 16.dp, top = 12.dp, end = 16.dp)) {
        Text(on?.place ?: p.place, color = MaterialTheme.colorScheme.secondary)
        if (on != null) Text(on.text, fontFamily = look.family(reading.lang(on.side.toInt())), fontSize = 18.sp)
        else Text("These words are not in the passage.", color = MaterialTheme.colorScheme.error, style = MaterialTheme.typography.bodySmall)
        Text(p.body, fontFamily = look.latin, fontSize = 17.sp)
        TextButton({ desk.addNote(on, p.body, model) }, Modifier.align(Alignment.End), enabled = on != null && !taken) { Text(if (taken) "Added" else "Add") }
    }
}

/** Which service to ask, and the key for it. */
@Composable
fun ConnectScreen(desk: Desk) {
    val settings = desk.settings
    val uris = LocalUriHandler.current
    val scope = rememberCoroutineScope()
    var key by remember(settings.service) { mutableStateOf("") }
    var trouble by remember(settings.service) { mutableStateOf<String?>(null) }
    var trying by remember { mutableStateOf(false) }
    val service = settings.service
    val has = service in desk.connected
    Scaffold(topBar = { Bar("Connect an AI", desk) }) { inside ->
        Column(Modifier.padding(inside).fillMaxSize().imePadding().verticalScroll(rememberScrollState()).padding(20.dp), verticalArrangement = Arrangement.spacedBy(14.dp)) {
            Text("Answers come from a service of your choice, with your own key. You pay the service for what you use; some give a little for free.")
            SingleChoiceSegmentedButtonRow(Modifier.fillMaxWidth()) {
                Service.entries.forEachIndexed { i, s -> SegmentedButton(service == s, { desk.choose(s) }, SegmentedButtonDefaults.itemShape(i, Service.entries.size)) { Text(s.title) } }
            }
            val page = if (service == Service.GEMINI) "https://aistudio.google.com/apikey" else "https://platform.claude.com/settings/keys"
            Text("Make a key on the page of ${if (service == Service.GEMINI) "Google AI Studio" else "the Claude Console"}, and copy it here.")
            OutlinedButton({ runCatching { uris.openUri(page) } }) { Text("Get a key") }
            OutlinedTextField(
                key, { key = it; trouble = null }, Modifier.fillMaxWidth(), label = { Text(if (has) "Another key" else "Your key") }, singleLine = true,
                visualTransformation = PasswordVisualTransformation(), keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Password, autoCorrectEnabled = false),
                isError = trouble != null, supportingText = trouble?.let { { Text(it) } },
            )
            Button({
                trying = true
                scope.launch { trouble = desk.connect(service, key.trim()); trying = false; if (trouble == null) key = "" }
            }, Modifier.fillMaxWidth(), enabled = key.isNotBlank() && !trying) { Text(if (trying) "Trying the key…" else "Connect") }
            if (has) Row(verticalAlignment = Alignment.CenterVertically) {
                Icon(Icons.check, null, tint = MaterialTheme.colorScheme.primary)
                Text("${service.title} is connected", Modifier.weight(1f).padding(start = 12.dp))
                TextButton({ desk.disconnect(service) }) { Text("Remove the key") }
            }
            HorizontalDivider()
            Text(
                "The key is encrypted on this phone, left out of backups, and sent only to that service. The passage, the versions shown and your question go there too, and only when you ask.",
                color = MaterialTheme.colorScheme.onSurfaceVariant, style = MaterialTheme.typography.bodyMedium,
            )
        }
    }
}
