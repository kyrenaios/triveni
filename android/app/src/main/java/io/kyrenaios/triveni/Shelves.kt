package io.kyrenaios.triveni

import androidx.compose.animation.animateContentSize
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import io.kyrenaios.triveni.core.About
import io.kyrenaios.triveni.core.English
import io.kyrenaios.triveni.core.Shelf
import io.kyrenaios.triveni.core.Work
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

private val FILTERS = listOf("All", "With English", "By people, or us")

private fun passes(work: Work, filter: Int) = when (filter) {
    1 -> work.english != English.NONE
    // And ours, which are few
    2 -> work.english == English.HUMAN || work.english == English.OURS
    else -> true
}

private fun english(work: Work) = when (work.english) {
    English.OURS -> "English, ours"
    English.HUMAN -> "English"
    English.NEXUS -> "AI English"
    English.NONE -> "Sanskrit only"
}

fun texts(n: Int) = if (n == 1) "1 text" else String.format(java.util.Locale.ENGLISH, "%,d texts", n)

@Composable
fun ShelvesScreen(desk: Desk) {
    val shelves = desk.shelves
    var wanted by rememberSaveable { mutableStateOf("") }
    var filter by rememberSaveable { mutableIntStateOf(0) }
    val found by produceState<List<Work>?>(null, shelves, wanted) {
        value = if (wanted.isBlank()) null else withContext(Dispatchers.IO) { shelves?.library?.find(wanted).orEmpty() }
    }
    val favourites = desk.favourites()

    Scaffold(topBar = { Bar("Library", desk) { IconButton({ desk.screens.add(Screen.Files) }) { Icon(Icons.download, "Texts on this phone") } } }) { inside ->
        LazyColumn(Modifier.padding(inside).fillMaxSize().imePadding(), contentPadding = PaddingValues(bottom = 32.dp)) {
            item {
                Column(Modifier.padding(horizontal = 16.dp)) {
                    OutlinedTextField(
                        wanted, { wanted = it }, Modifier.fillMaxWidth(), placeholder = { Text("Title or author, in any letters") }, singleLine = true,
                        leadingIcon = { Icon(Icons.search, null) }, shape = MaterialTheme.shapes.extraLarge,
                        trailingIcon = if (wanted.isEmpty()) null else ({ IconButton({ wanted = "" }) { Icon(Icons.close, "Clear") } }),
                    )
                    SingleChoiceSegmentedButtonRow(Modifier.fillMaxWidth().padding(vertical = 12.dp)) {
                        FILTERS.forEachIndexed { i, name ->
                            SegmentedButton(filter == i, { filter = i }, SegmentedButtonDefaults.itemShape(i, FILTERS.size)) { Text(name, maxLines = 1) }
                        }
                    }
                }
            }
            found?.let { all ->
                val some = all.filter { passes(it, filter) }
                if (some.isEmpty()) item { Text("Nothing by that name.", Modifier.padding(16.dp)) }
                items(some) { WorkRow(desk, it) }
                return@LazyColumn
            }
            val recent = desk.recent()
            if (recent.isNotEmpty()) {
                item { Label("Continue reading") }
                item {
                    LazyRow(contentPadding = PaddingValues(horizontal = 16.dp), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                        items(recent) { r -> Cover(r) { if (r.file == desk.reading?.file) desk.screens.clear() else desk.openFrom(r.file, r.at) } }
                    }
                }
            }
            if (shelves == null) return@LazyColumn
            group(desk, "Favourites", shelves.works.filter { it.file in favourites })
            if (!shelves.whole) {
                item {
                    Card({ desk.screens.add(Screen.Files) }, Modifier.fillMaxWidth().padding(16.dp)) {
                        Column(Modifier.padding(16.dp)) {
                            Text("Get the whole library", style = MaterialTheme.typography.titleMedium)
                            Text("${desk.texts.about}, to read without a connection")
                        }
                    }
                }
                group(desk, "Come with the app", shelves.works.filter { passes(it, filter) })
            } else {
                group(desk, "Translated for Triveṇī", shelves.works.filter { it.english == English.OURS })
                item { Label("All texts") }
                for (shelf in shelves.shelves) {
                    val count = shelf.categories.sumOf { c -> c.works.count { passes(it, filter) } }
                    if (count > 0) item { Leading(shelf.name, texts(count)) { desk.shelf = shelf.name; desk.screens.add(Screen.Shelf) } }
                }
            }
            item { ListItem({ Text("About Triveṇī") }, Modifier.padding(top = 16.dp).clickable { desk.screens.add(Screen.About) }, supportingContent = { Text("Credits and licences") }) }
        }
    }
}

private fun LazyListScope.group(desk: Desk, title: String, all: List<Work>) {
    if (all.isEmpty()) return
    item { Label(title) }
    items(all) { WorkRow(desk, it) }
}

/** A row that leads further in. */
@Composable
private fun Leading(title: String, about: String, onOpen: () -> Unit) = ListItem(
    { Text(title, style = MaterialTheme.typography.titleMedium) }, Modifier.clickable(onClick = onOpen),
    supportingContent = { Text(about) }, trailingContent = { Icon(Icons.right, null, Modifier.size(20.dp)) },
)

/** The categories of a shelf, and those that are parts of the same under one heading. Their texts open below them. */
@Composable
fun ShelfScreen(desk: Desk) {
    val shelf: Shelf = desk.shelves?.shelves?.firstOrNull { it.name == desk.shelf } ?: return
    var open by rememberSaveable { mutableStateOf(shelf.categories.singleOrNull()?.name) }
    Scaffold(topBar = { Bar(shelf.name, desk) }) { inside ->
        LazyColumn(Modifier.padding(inside).fillMaxSize(), contentPadding = PaddingValues(bottom = 32.dp)) {
            var whole = ""
            for (c in shelf.categories) {
                val group = c.name.substringBefore('/', "")
                if (group != whole && group.isNotEmpty()) item { Label(group) }
                whole = group
                item(c.name) {
                    ListItem(
                        { Text(c.name.substringAfter('/'), style = MaterialTheme.typography.titleMedium) },
                        Modifier.clickable(onClickLabel = if (open == c.name) "Close" else "Show its texts") { open = if (open == c.name) null else c.name },
                        supportingContent = { Text(texts(c.works.size)) },
                        trailingContent = { Icon(if (open == c.name) Icons.down else Icons.right, null, Modifier.size(20.dp)) },
                    )
                }
                if (open == c.name) items(c.works) { WorkRow(desk, it, under = true) }
            }
        }
    }
}

@Composable
private fun Label(text: String) = Text(text, Modifier.padding(start = 16.dp, top = 22.dp, bottom = 8.dp), MaterialTheme.colorScheme.primary, style = MaterialTheme.typography.titleSmall)

/** A text that was read last, with the rivers running under its name. */
@Composable
private fun Cover(r: Recent, onOpen: () -> Unit) = Surface(onOpen, Modifier.size(216.dp, 168.dp), shape = MaterialTheme.shapes.extraLarge, color = Water.deep) {
    Column(Modifier.drawBehind { streams(r.file.hashCode()) }.padding(20.dp, 16.dp).fillMaxSize()) {
        if (r.author.isNotEmpty()) Text(r.author, color = Water.foam.copy(alpha = .8f), fontFamily = Serif, fontStyle = FontStyle.Italic, fontSize = 16.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
        Text(r.title, color = Water.foam, style = MaterialTheme.typography.titleMedium, maxLines = 2, overflow = TextOverflow.Ellipsis)
        Text(shownName(r.label), Modifier.padding(top = 2.dp), Water.foam.copy(alpha = .8f), fontFamily = Serif, fontSize = 16.sp, maxLines = 1)
    }
}

@Composable
private fun Star(favourite: Boolean, onStar: () -> Unit) = IconButton(onStar) {
    Icon(if (favourite) Icons.starred else Icons.star, if (favourite) "Not a favourite" else "Favourite", tint = MaterialTheme.colorScheme.tertiary)
}

@Composable
private fun WorkRow(desk: Desk, work: Work, under: Boolean = false) = ListItem(
    { Text(work.title, style = MaterialTheme.typography.titleSmall) },
    Modifier.clickable { desk.listed = work; desk.screens.add(Screen.Work) }.padding(start = if (under) 16.dp else 0.dp),
    supportingContent = { Text(listOf(work.author, english(work)).filter { it.isNotEmpty() }.joinToString(" · "), maxLines = 1, overflow = TextOverflow.Ellipsis) },
)

/** What a text is, and its passages. */
@Composable
fun WorkScreen(desk: Desk) {
    val work = desk.listed ?: return
    val about by produceState<Pair<About, List<String>>?>(null, work) {
        value = withContext(Dispatchers.IO) { runCatching { desk.shelves!!.library.run { about(work.file) to passages(work.file) } }.getOrNull() }
    }
    val look = look(desk)
    Scaffold(topBar = { Bar("", desk) { Star(work.file in desk.favourites()) { desk.favour(work.file) } } }) { inside ->
        LazyVerticalGrid(
            GridCells.Adaptive(132.dp), Modifier.padding(inside).fillMaxSize(), contentPadding = PaddingValues(16.dp, 0.dp, 16.dp, 32.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            item(span = { GridItemSpan(maxLineSpan) }) {
                val quiet = MaterialTheme.colorScheme.onSurfaceVariant
                Column(Modifier.padding(horizontal = 8.dp), Arrangement.spacedBy(8.dp), Alignment.CenterHorizontally) {
                    if (work.author.isNotEmpty()) Text(work.author, color = quiet, fontFamily = Serif, fontStyle = FontStyle.Italic, fontSize = 20.sp)
                    Heading(work.title, look.latin, 36)
                    Text(
                        inDevanagari(work.title, desk.faces.of(desk.settings.devanagariFace, Role.Devanagari).family, look.latin),
                        color = quiet, fontSize = 21.sp, lineHeight = 32.sp, textAlign = TextAlign.Center,
                    )
                    Ornament(Modifier.padding(top = 4.dp))
                    Button({ desk.openFrom(work.file, 0) }, Modifier.padding(top = 14.dp).widthIn(min = 260.dp).height(52.dp)) { Text("Read from the beginning") }
                    var whole by rememberSaveable { mutableStateOf(false) }
                    val summary = about?.first?.summary.orEmpty()
                    if (summary.isNotEmpty()) Text(
                        summary,
                        Modifier.widthIn(max = 620.dp).padding(vertical = 10.dp).clickable(onClickLabel = if (whole) "Show less" else "Show all") { whole = !whole }.animateContentSize(),
                        fontFamily = Serif, fontSize = 18.sp, lineHeight = 26.sp, maxLines = if (whole) Int.MAX_VALUE else 5, overflow = TextOverflow.Ellipsis,
                    ) else Spacer(Modifier.height(10.dp))
                }
            }
            val names = about?.second.orEmpty()
            items(names.size) { i -> Place(shownName(names[i]), i == desk.reading?.at && work.file == desk.reading?.file) { desk.openFrom(work.file, i) } }
        }
    }
}

/** A passage to choose. */
@Composable
fun Place(name: String, here: Boolean, onOpen: () -> Unit) {
    val colours = MaterialTheme.colorScheme
    Surface(onOpen, shape = MaterialTheme.shapes.medium, color = if (here) colours.primaryContainer else colours.surfaceContainer) {
        Text(
            name, Modifier.padding(horizontal = 8.dp, vertical = 13.dp), if (here) colours.onPrimaryContainer else colours.onSurface,
            fontFamily = Serif, fontSize = 18.sp, textAlign = TextAlign.Center, maxLines = 1, overflow = TextOverflow.Ellipsis,
        )
    }
}
