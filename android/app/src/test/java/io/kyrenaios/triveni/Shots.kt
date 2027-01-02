package io.kyrenaios.triveni

import android.graphics.Bitmap
import android.view.View
import androidx.compose.ui.test.junit4.AndroidComposeTestRule
import java.io.File

const val PHONE = "w390dp-h844dp-xhdpi"
const val SUTRA = "SA_K06_bsu051_u"

/** A picture of what is on top, sheets too: they have windows of their own. */
fun AndroidComposeTestRule<*, MainActivity>.shoot(name: String) {
    waitForIdle()
    runOnUiThread {
        val all = Class.forName("android.view.WindowManagerGlobal").run {
            val it = getMethod("getInstance").invoke(null)
            getDeclaredField("mViews").apply { isAccessible = true }.get(it) as List<*>
        }
        val whole = activity.window.decorView
        val picture = Bitmap.createBitmap(whole.width, whole.height, Bitmap.Config.ARGB_8888)
        val canvas = android.graphics.Canvas(picture)
        for (view in all) (view as View).draw(canvas)
        File(File(System.getProperty("shots")!!).apply { mkdirs() }, "$name.png").outputStream().use { picture.compress(Bitmap.CompressFormat.PNG, 100, it) }
    }
}
