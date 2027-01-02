package io.kyrenaios.triveni

import android.content.SharedPreferences
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import io.kyrenaios.triveni.core.View
import kotlin.properties.ReadWriteProperty
import kotlin.reflect.KProperty

/** What the reader has chosen, kept as it changes. */
class Settings(private val kept: SharedPreferences) {
    /** The Sanskrit alone, with the versions on the other side of the leaf. */
    var flips by bool("flips", false)
    var sanskrit by float("sanskrit", 21f)
    var translation by float("translation", 17f)
    var tibetan by float("tibetan", 19f)
    var chinese by float("chinese", 18f)
    var spacing by float("spacing", 1.45f)
    var devanagariFace by text("face-devanagari", "tiro_sanskrit")
    var latinFace by text("face-latin", "eb_garamond")
    var tibetanFace by text("face-tibetan", "noto_tibetan")
    var chineseFace by text("face-chinese", "system")

    /** How the texts are written. */
    var devanagari by bool("devanagari", false)
    var wylie by bool("wylie", false)
    /** With the sandhi that AI added where an edition has none. */
    var sandhi by bool("sandhi", true)
    val view get() = View(devanagari, wylie, sandhi)

    /** The names of the versions shown of a text, if they were chosen. */
    fun versions(file: String): List<String>? = kept.getString("versions:$file", null)?.lines()?.filter { it.isNotEmpty() }
    fun keepVersions(file: String, names: List<String>) = kept.edit().putString("versions:$file", names.joinToString("\n")).apply()

    var welcomed by bool("welcomed", false)
    /** The files that are to be fetched, until they are here. */
    var wanted: Set<String>
        get() = files.split(' ').filter { it.isNotEmpty() }.toSet()
        set(value) { files = value.joinToString(" ") }
    private var files by text("wanted", "")
    var onlyWifi by bool("only-wifi", true)

    /** Which AI is asked, and how. */
    var service: io.kyrenaios.triveni.core.Service
        get() = io.kyrenaios.triveni.core.Service.entries.firstOrNull { it.name == asked } ?: io.kyrenaios.triveni.core.Service.GEMINI
        set(value) { asked = value.name }
    private var asked by text("service", "")
    var geminiModel by text("model-gemini", "")
    var claudeModel by text("model-claude", "")
    var mode by int("mode", 0)

    /** The passages read last, newest first: a text, its number and name there, the author and the title to a line. */
    var recent by text("recent", "")
    /** The line at the top of the last, and how far it is scrolled. */
    var row by int("row", 0)
    var offset by int("offset", 0)
    /** The keys of the favourite texts, one to a line. */
    var favourites by text("favourites", "")

    private fun bool(key: String, first: Boolean) = Kept(kept.getBoolean(key, first)) { putBoolean(key, it) }
    private fun float(key: String, first: Float) = Kept(kept.getFloat(key, first)) { putFloat(key, it) }
    private fun int(key: String, first: Int) = Kept(kept.getInt(key, first)) { putInt(key, it) }
    private fun text(key: String, first: String) = Kept(kept.getString(key, first)!!) { putString(key, it) }

    private inner class Kept<T>(first: T, val put: SharedPreferences.Editor.(T) -> Unit) : ReadWriteProperty<Any, T> {
        private var value by mutableStateOf(first)
        override fun getValue(thisRef: Any, property: KProperty<*>) = value
        override fun setValue(thisRef: Any, property: KProperty<*>, value: T) {
            if (value == this.value) return
            this.value = value
            kept.edit().apply { put(value) }.apply()
        }
    }
}
