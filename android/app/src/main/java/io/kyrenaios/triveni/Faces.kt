package io.kyrenaios.triveni

import android.content.ContentResolver
import android.graphics.Typeface
import android.net.Uri
import android.provider.OpenableColumns
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import io.kyrenaios.triveni.core.FontReport
import io.kyrenaios.triveni.core.readFont
import java.io.File
import java.nio.ByteBuffer
import java.util.Properties

/** What a typeface is for. */
enum class Role(val title: String, val first: String) {
    Devanagari("Devanagari typeface", "tiro_sanskrit"),
    Latin("Roman letters and English", "eb_garamond"),
    Tibetan("Tibetan typeface", "noto_tibetan"),
    Chinese("Chinese typeface", "system"),
}

class Face(
    val id: String,
    val name: String,
    val family: FontFamily,
    val roles: Set<Role>,
    /** Where the reader's own are kept. */
    val folder: File? = null,
) {
    fun serves(role: Role) = role in roles
}

private fun family(regular: Int, italic: Int? = null, bold: Int? = null) = FontFamily(
    listOfNotNull(
        Font(regular),
        italic?.let { Font(it, style = FontStyle.Italic) },
        bold?.let { Font(it, FontWeight.Bold) },
    ),
)

private val included = listOf(
    Face("tiro_sanskrit", "Tiro Devanagari Sanskrit", family(R.font.tiro_sanskrit, R.font.tiro_sanskrit_italic), setOf(Role.Devanagari, Role.Latin)),
    Face("noto_devanagari", "Noto Serif Devanagari", family(R.font.noto_devanagari, bold = R.font.noto_devanagari_bold), setOf(Role.Devanagari)),
    Face("eb_garamond", "EB Garamond", Serif, setOf(Role.Latin)),
    Face("noto_tibetan", "Noto Serif Tibetan", family(R.font.noto_tibetan), setOf(Role.Tibetan)),
    // Android has one, and it is large
    Face("system", "The phone’s own", FontFamily.Serif, setOf(Role.Chinese)),
)

/** What a font that was brought can be used for. */
val FontReport.roles get() = setOfNotNull(
    Role.Devanagari.takeIf { devanagari }, Role.Latin.takeIf { roman }, Role.Tibetan.takeIf { tibetan }, Role.Chinese.takeIf { chinese },
)

/** A font file that was picked, before it is added. */
class Picked(val file: String, val bytes: ByteArray, val report: FontReport)

/** The typefaces that come with the app, and those of the reader. */
class Faces(private val folder: File) {
    var own by mutableStateOf(load())
        private set

    val all get() = own + included

    fun of(id: String, role: Role): Face = all.firstOrNull { it.id == id && it.serves(role) } ?: included.first { it.id == role.first }

    private fun load() = folder.listFiles { f -> f.isDirectory }.orEmpty().sortedBy { it.name }.mapNotNull { runCatching { read(it) }.getOrNull() }

    private fun read(at: File): Face {
        val about = Properties().apply { File(at, "about").reader().use { load(it) } }
        fun style(name: String, weight: FontWeight, style: FontStyle) = File(at, name).takeIf { it.exists() }?.let { Font(it, weight, style) }
        val fonts = listOfNotNull(
            style("regular", FontWeight.Normal, FontStyle.Normal),
            style("italic", FontWeight.Normal, FontStyle.Italic),
            style("bold", FontWeight.Bold, FontStyle.Normal),
        )
        val roles = about.getProperty("roles").split(' ').mapNotNull { name -> Role.entries.firstOrNull { it.name == name } }
        return Face("own:${at.name}", about.getProperty("name"), FontFamily(fonts), roles.toSet(), at)
    }

    /** Keep a font with the other styles of it, and give its id. */
    fun add(regular: Picked, italic: Picked?, bold: Picked?): String {
        val at = File(folder, System.currentTimeMillis().toString()).apply { mkdirs() }
        try {
            for ((name, font) in listOf("regular" to regular, "italic" to italic, "bold" to bold)) {
                if (font != null) File(at, name).writeBytes(font.bytes)
            }
            val about = Properties().apply {
                setProperty("name", regular.report.name.ifEmpty { regular.file })
                setProperty("roles", regular.report.roles.joinToString(" ") { it.name })
            }
            File(at, "about").writer().use { about.store(it, null) }
        } catch (e: Exception) {
            at.deleteRecursively()
            throw e
        }
        own = load()
        return "own:${at.name}"
    }

    fun remove(face: Face) {
        face.folder?.deleteRecursively()
        own = load()
    }
}

/** Read a file that the reader picked. Throws, with words for them, if it is no font. */
fun pick(resolver: ContentResolver, uri: Uri, scratch: File): Picked {
    val name = resolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)
        ?.use { if (it.moveToFirst()) it.getString(0) else null } ?: "This file"
    val bytes = resolver.openInputStream(uri)?.use { from ->
        val out = java.io.ByteArrayOutputStream()
        val buffer = ByteArray(1 shl 16)
        while (true) {
            val n = from.read(buffer)
            if (n < 0) break
            out.write(buffer, 0, n)
            require(out.size() <= 40 shl 20) { "$name is too large for a font." }
        }
        out.toByteArray()
    } ?: error("$name cannot be read.")
    return judge(name, bytes, scratch)
}

fun judge(name: String, bytes: ByteArray, scratch: File): Picked {
    val report = readFont(ByteBuffer.allocateDirect(bytes.size).apply { put(bytes); flip() })
    requireNotNull(report) { "$name is not a font that Android can show. It takes .ttf and .otf files." }
    // Android has the last word on whether it can draw it
    val file = File.createTempFile("font", null, scratch)
    try {
        file.writeBytes(bytes)
        runCatching { Typeface.Builder(file).build()!! }.getOrElse { error("Android cannot show $name.") }
    } finally {
        file.delete()
    }
    return Picked(name, bytes, report)
}
