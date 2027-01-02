package io.kyrenaios.triveni

import android.content.Context
import java.io.File

/** What comes inside the app. SQLite needs files, which what is in a package is not: so they are copied out, once for each version. */
class Supplies(private val context: Context) {
    private val folder by lazy {
        val made = context.packageManager.getPackageInfo(context.packageName, 0).lastUpdateTime
        val all = File(context.noBackupFilesDir, "supplies")
        // Those of the version before
        all.listFiles { f -> f.name != "$made" }?.forEach { it.deleteRecursively() }
        File(all, "$made").apply { mkdirs() }
    }

    @Synchronized
    private fun get(name: String): File {
        val file = File(folder, name)
        if (!file.exists()) {
            val part = File(folder, "$name.part")
            context.assets.open(name).use { from -> part.outputStream().use { from.copyTo(it, 1 shl 16) } }
            check(part.renameTo(file))
        }
        return file
    }

    /** A few texts to begin with. */
    fun starter() = get("starter.sqlite")

    /** Our own translations, of these texts and of others in the library. */
    fun translations() = get("translations.sqlite")

    /** The folder of the dictionaries. */
    fun dictionaries(): File {
        listOf("dictionary.sqlite", "hopkins.sqlite", "84000.sqlite", "mahavyutpatti.sqlite").forEach(::get)
        return folder
    }
}
