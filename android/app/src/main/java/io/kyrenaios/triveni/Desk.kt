package io.kyrenaios.triveni

import android.app.Application
import android.content.Context
import android.net.Uri
import androidx.compose.runtime.*
import io.kyrenaios.triveni.core.*
import java.io.File
import kotlinx.coroutines.*
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.first

class App : Application() {
    val desk by lazy { Desk(this) }
}

/** The texts there are: all of them, or those that come with the app. */
class Shelves(val library: Texts, val shelves: List<Shelf>, val whole: Boolean) {
    val works = shelves.flatMap { shelf -> shelf.categories.flatMap { it.works } }
    private val byFile = works.associateBy { it.file }
    fun work(file: String) = byFile[file]
}

/** The passage being read. */
class Reading(
    val passage: Passage,
    /** The names of all passages of the text. */
    val names: List<String>,
    val view: View,
    chosen: List<String>?,
    val talk: Talk = Talk(),
) {
    val file = passage.file()
    val at = passage.number().toInt()
    val label = passage.label()
    val title = passage.title()
    val author = passage.author()
    val verse = passage.verse()
    val lines = passage.lines()
    val versions = passage.versions()
    /** The names of the versions shown, in their order. */
    var shown by mutableStateOf(chosen?.filter { name -> versions.any { it.name == name } }?.takeIf { it.isNotEmpty() || chosen.isEmpty() } ?: passage.usual())
    /** Their sides, of which the Sanskrit is 0. */
    val sides get() = shown.map { name -> versions.indexOfFirst { it.name == name } + 1 }
    var entries by mutableStateOf(emptyList<Jotting>())
    /** A line to show. */
    var jump by mutableStateOf<Int?>(null)

    fun lang(side: Int) = if (side == 0) "sa" else versions[side - 1].lang
}

data class Recent(val file: String, val at: Int, val label: String, val author: String, val title: String)

enum class Screen { Shelves, Shelf, Work, Face, AddFace, Files, Help, Connect, About, Licences }

/** All that the app holds, for as long as it runs: the screens only show it. */
class Desk(val context: Context) {
    val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)
    val settings = Settings(context.getSharedPreferences("triveni", Context.MODE_PRIVATE))
    val faces = Faces(File(context.filesDir, "fonts"))

    // Large, and to be had again: not for the backup, which would be too big
    val libraryFile = File(context.noBackupFilesDir, "library.sqlite")
    private val supplies = Supplies(context)

    var shelves by mutableStateOf<Shelves?>(null)
        private set
    var lexicon by mutableStateOf<Lexicon?>(null)
        private set
    var reading by mutableStateOf<Reading?>(null)
        private set
    /** Something that went wrong, to be said once. */
    var trouble by mutableStateOf<String?>(null)

    /** The screens over the reader. */
    val screens = mutableStateListOf<Screen>()
    /** Whose passages are listed. */
    var listed by mutableStateOf<Work?>(null)
    /** The shelf that is looked at. */
    var shelf by mutableStateOf<String?>(null)
    /** Which typeface is being chosen. */
    var choosing by mutableStateOf(Role.Devanagari)

    val net = watchNet(context)
    val texts = Load(this, "library", "The whole library", "2,443 texts", libraryFile, 1_081_040_896)
    val loads = listOf(texts)
    /** How much of a file that is being taken is here, and its size if that is known. */
    var taking by mutableStateOf<Pair<Long, Long>?>(null)
        private set
    /** What was found when looking for a newer library. */
    var news by mutableStateOf<String?>(null)
        private set

    private val notebook by lazy { Notebook.open(File(context.filesDir, "notes.sqlite").path) }
    private val starting = scope.launch { open() }

    suspend fun ready() = starting.join()

    /** Open the files that are there, and the passage read last. */
    private suspend fun open() {
        openLibrary()
        val last = recent().firstOrNull()
        if (last == null || !read(last.file, last.at, settings.row, settings.offset)) begin()
        loads.filter { it.wanted }.forEach { it.start() }
        // Last, as at the first start they take a moment to unpack
        lexicon = withContext(Dispatchers.IO) { runCatching { Lexicon.open(supplies.dictionaries().path) }.onFailure { say(it) }.getOrNull() }
    }

    /** The beginning of the Vajracchedikā. */
    private suspend fun begin() {
        val works = shelves?.works.orEmpty()
        val first = works.firstOrNull { it.file == "SA_K06_bsu051_u" } ?: works.firstOrNull() ?: return
        read(first.file, 0)
    }

    /** Wait until something may be fetched. */
    suspend fun allowed() {
        net.combine(snapshotFlow { settings.onlyWifi }) { net, only -> net.trouble(only) }.first { it == null }
    }

    /** Take a file that the reader has, and say how that went. */
    fun import(uri: Uri) {
        if (taking != null) return
        taking = 0L to 0L
        scope.launch {
            try {
                take(this@Desk, uri) { there, size -> scope.launch { if (taking != null) taking = there to size } }
                say("The whole library is on the phone now.")
            } catch (e: Exception) {
                say(e)
            } finally {
                taking = null
            }
        }
    }

    fun lookForNewer() {
        news = "Looking…"
        scope.launch {
            val found = runCatching { texts.newer(shelves?.library?.release().orEmpty()) }.getOrElse { news = it.message; return@launch }
            newer = found != null
            news = if (found == null) "This is the latest" else "There is a newer one, $found"
        }
    }

    /** There is a newer library. */
    var newer by mutableStateOf(false)

    suspend fun openLibrary() {
        shelves = withContext(Dispatchers.IO) {
            runCatching {
                val ours = supplies.translations().path
                val whole = if (libraryFile.exists()) runCatching { Texts.open(libraryFile.path, ours) }.onFailure { say(it) }.getOrNull() else null
                val library = whole ?: Texts.open(supplies.starter().path, ours)
                Shelves(library, library.shelves(), whole != null)
            }.onFailure { say(it) }.getOrNull()
        }
    }

    /** Open a passage of a text by its number. False if it is not there. */
    suspend fun read(file: String, at: Int, row: Int = 0, offset: Int = 0, talk: Talk? = null): Boolean {
        val library = shelves?.library ?: return false
        val view = settings.view
        val got = withContext(Dispatchers.IO) {
            runCatching {
                val passage = library.passage(file, at.toUInt(), view) ?: return@runCatching null
                Reading(passage, library.passages(file), view, settings.versions(file), talk ?: Talk()).also {
                    it.entries = notebook.on(passage, library)
                    it.talk.saved = notebook.saved(passage)
                }
            }.onFailure { say(it) }.getOrNull()
        } ?: return false
        if (talk == null) reading?.talk?.stop()
        settings.row = row
        settings.offset = offset
        reading = got
        val now = Recent(got.file, got.at, got.label, got.author, got.title)
        settings.recent = (listOf(now) + recent().filter { it.file != now.file }).take(8)
            .joinToString("\n") { "${it.file}\t${it.at}\t${it.label}\t${it.author}\t${it.title}" }
        return true
    }

    /** The same passage, once it is to be written otherwise. */
    fun rewrite() {
        val r = reading ?: return
        if (r.view != settings.view) scope.launch { read(r.file, r.at, settings.row, settings.offset, r.talk) }
    }

    /** Show or hide a version of the text that is read. */
    fun toggle(version: String) {
        val r = reading ?: return
        val now = if (version in r.shown) r.shown - version else r.shown + version
        // In the order of the library, whenever they were chosen
        r.shown = r.versions.map { it.name }.filter { it in now }
        settings.keepVersions(r.file, r.shown)
    }

    fun recent() = settings.recent.lines().mapNotNull { line ->
        line.split('\t').takeIf { it.size == 5 }?.let { Recent(it[0], it[1].toIntOrNull() ?: 0, it[2], it[3], it[4]) }
    }

    /** Go on or back by so many passages. */
    fun turn(by: Int) {
        val r = reading ?: return
        if (r.at + by in r.names.indices) scope.launch { read(r.file, r.at + by) }
    }

    /** Open from a list, and show the reader. */
    fun openFrom(file: String, at: Int) {
        scope.launch { if (read(file, at)) screens.clear() else say("This text is not in the library on this phone.") }
    }

    /** Go to a row in the text that is being read. False if there is none. */
    suspend fun goTo(reference: String): Boolean {
        val r = reading ?: return false
        val wanted = reference.trim()
        r.passage.find(wanted)?.let { return read(r.file, r.at, it.toInt() + 1) }
        val at = r.names.indexOf(wanted).takeIf { it >= 0 } ?: seek(r.names, wanted) ?: return false
        if (!read(r.file, at)) return false
        reading?.passage?.find(wanted)?.let { read(r.file, at, it.toInt() + 1) }
        return true
    }

    fun favourites() = settings.favourites.lines().filter { it.isNotEmpty() }.toSet()

    fun favour(key: String) {
        val now = favourites()
        settings.favourites = (if (key in now) now - key else now + key).joinToString("\n")
    }

    /** Something with the notes, and then what they are now. */
    private fun note(what: Notebook.(Reading, Texts) -> Unit) {
        val r = reading ?: return
        val library = shelves?.library ?: return
        scope.launch {
            r.entries = withContext(Dispatchers.IO) {
                runCatching { notebook.what(r, library) }.onFailure { say(it) }
                runCatching { notebook.on(r.passage, library) }.getOrDefault(r.entries)
            }
        }
    }

    fun addNote(on: Choice?, body: String, model: String = "") = note { r, _ -> add(r.passage, on, body, model) }
    fun rewriteNote(id: Long, body: String) = note { r, library -> rewrite(r.passage, library, id, body) }
    fun deleteNote(id: Long) = note { _, _ -> delete(id) }

    // The AI

    val keys = Keys(context.noBackupFilesDir)
    var connected by mutableStateOf(Service.entries.filter { keys.has(it) }.toSet())
        private set
    /** Those of the service that is asked, as far as is known. */
    var models by mutableStateOf(emptyList<Model>())
        private set
    /** Other addresses of the services, for tests. */
    var services: (Service) -> String? = { null }

    /** The model that is asked. */
    val model: Model? get() {
        val id = if (settings.service == Service.GEMINI) settings.geminiModel else settings.claudeModel
        return models.firstOrNull { it.id == id } ?: id.takeIf { it.isNotEmpty() }?.let { Model(it, it) } ?: models.firstOrNull()
    }

    fun use(model: Model) = if (settings.service == Service.GEMINI) settings.geminiModel = model.id else settings.claudeModel = model.id

    fun choose(service: Service) {
        settings.service = service
        models = emptyList()
        if (service in connected) scope.launch { listModels() }
    }

    /** Ask the service which models there are now. */
    suspend fun listModels() {
        val service = settings.service
        val got = withContext(Dispatchers.IO) { runCatching { models(service, keys.get(service)!!, services(service)) }.getOrNull() } ?: return
        if (service == settings.service) models = got
    }

    /** Try a key, and keep it if it works. Otherwise says why it does not. */
    suspend fun connect(service: Service, key: String): String? {
        val got = withContext(Dispatchers.IO) { runCatching { models(service, key, services(service)).also { keys.put(service, key) } } }
        val all = got.getOrElse { return it.message ?: it.toString() }
        connected = connected + service
        if (service == settings.service) models = all
        return null
    }

    fun disconnect(service: Service) {
        keys.forget(service)
        connected = connected - service
        models = emptyList()
    }

    /** Ask about the passage; or once more, in place of an answer. */
    fun ask(question: String, again: Exchange? = null) {
        val r = reading ?: return
        val talk = r.talk
        if (question.isBlank() || talk.pending != null) return
        talk.pending = question
        talk.trouble = null
        val service = settings.service
        val mode = settings.mode
        talk.job = scope.launch {
            val got = withContext(Dispatchers.IO) {
                runCatching {
                    val key = keys.get(service) ?: error("The key cannot be read any more. Please enter it again.")
                    if (model == null) withContext(Dispatchers.Main) { listModels() }
                    val with = model ?: error("The service does not say which models it has. Is there a connection?")
                    val prompt = r.passage.prompt(r.shown, mode.toUInt(), talk.exchanges.filter { it != again }, question)
                    val answer = async { ask(service, key, with.id, prompt.system, prompt.input, services(service)) }
                    Exchange(question, answer.await(), with.name, modes()[mode])
                }
            }
            // Stopped meanwhile, or the passage was left
            if (!isActive) return@launch
            got.onSuccess { e ->
                val at = talk.exchanges.indexOf(again)
                if (at >= 0) talk.exchanges[at] = e else talk.exchanges.add(e)
            }.onFailure { talk.trouble = it.message; talk.draft = talk.draft.ifEmpty { question } }
            talk.pending = null
        }
    }

    /** Save an answer with its question, or forget it. */
    fun keep(e: Exchange, saved: Boolean) {
        val r = reading ?: return
        scope.launch {
            r.talk.saved = withContext(Dispatchers.IO) {
                runCatching { if (saved) notebook.save(r.passage, e) else notebook.forget(r.passage, e.question) }.onFailure { say(it) }
                runCatching { notebook.saved(r.passage) }.getOrDefault(r.talk.saved)
            }
        }
    }

    fun say(what: String) { scope.launch { trouble = what } }
    private fun say(what: Throwable) {
        android.util.Log.w("triveni", what)
        say(what.message ?: what.toString())
    }
}

/**
 * The number of the passage that a reference is in, by its numbers: the last that
 * does not begin after it. None if it is before the first or has no number.
 */
fun seek(names: List<String>, reference: String): Int? {
    fun numbers(s: String) = Regex("\\d+").findAll(s).map { it.value.toLong() }.toList()
    fun before(a: List<Long>, b: List<Long>): Boolean {
        for (i in 0 until minOf(a.size, b.size)) if (a[i] != b[i]) return a[i] < b[i]
        return true
    }
    val wanted = numbers(reference.substringBefore('-').substringBefore('–'))
    if (wanted.isEmpty()) return null
    return names.indices.lastOrNull { i -> numbers(names[i].substringBefore('–')).let { it.isNotEmpty() && before(it, wanted) } }
}

/** A name of a passage for the screen: 1 – 77. */
fun shownName(name: String) = name.replace("–", " – ")
