package io.kyrenaios.triveni

import android.net.Uri
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import java.io.File
import java.net.InetAddress
import java.net.ServerSocket
import java.net.Socket
import java.security.MessageDigest
import kotlin.concurrent.thread
import org.junit.After
import org.junit.Assert.*
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/** Downloads from a server on this computer, which has the nine texts as the whole library. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [35], qualifiers = PHONE)
class LoadTest {
    @get:Rule
    val rule = createAndroidComposeRule<MainActivity>()

    private val desk get() = (rule.activity.application as App).desk
    private val starter by lazy { rule.activity.assets.open("starter.sqlite").use { it.readBytes() } }
    private val server = ServerSocket(0, 50, InetAddress.getByName("127.0.0.1"))
    private val ranges = mutableListOf<String?>()
    /** How long the server waits between pieces. */
    @Volatile private var slow = 0L
    @Volatile private var sum: String? = null

    /** One request to a connection. */
    private fun answer(socket: Socket) = socket.use {
        val lines = it.getInputStream().bufferedReader().let { r -> generateSequence { r.readLine()?.takeIf(String::isNotEmpty) }.toList() }
        val out = it.getOutputStream()
        fun head(status: String, size: Int, more: String = "") =
            out.write("HTTP/1.1 $status\r\nContent-Length: $size\r\n${more}Connection: close\r\n\r\n".toByteArray())
        if ("/downloads.json" in lines[0]) {
            val sha = sum ?: MessageDigest.getInstance("SHA-256").digest(starter).joinToString("") { b -> "%02x".format(b) }
            val json = """{"release": {"tag": "texts-9", "at": "http://127.0.0.1:${server.localPort}/", "files": {"library.sqlite": {"size": ${starter.size}, "sha256": "$sha"}}}}""".toByteArray()
            head("200 OK", json.size)
            out.write(json)
            return@use
        }
        val range = lines.firstOrNull { l -> l.startsWith("range:", true) }?.substringAfter("bytes=")
        synchronized(ranges) { ranges += range }
        val from = range?.substringBefore('-')?.toInt() ?: 0
        if (range == null) head("200 OK", starter.size) else head("206 Partial Content", starter.size - from, "Content-Range: bytes $from-${starter.size - 1}/${starter.size}\r\n")
        for (i in from until starter.size step 65536) {
            out.write(starter, i, minOf(65536, starter.size - i))
            if (slow > 0) Thread.sleep(slow)
        }
    }

    @Before
    fun begin() {
        starter
        thread(isDaemon = true) {
            while (!server.isClosed) {
                val socket = runCatching { server.accept() }.getOrNull() ?: break
                thread(isDaemon = true) { runCatching { answer(socket) } }
            }
        }
        rule.waitUntil(20_000) { desk.reading != null }
        rule.runOnUiThread { desk.net.value = Net(true, false); desk.texts.address = "http://127.0.0.1:${server.localPort}/downloads.json" }
    }

    @After
    fun end() {
        rule.runOnUiThread { desk.loads.forEach { it.pause() } }
        server.close()
    }

    @Test
    fun itPausesGoesOnAndOpensWhatCame() {
        rule.shoot("welcome")
        slow = 60
        rule.runOnUiThread { desk.settings.welcomed = true; desk.texts.start() }
        rule.waitUntil(10_000) { (desk.texts.stage as? Stage.Running)?.let { it.there > 300_000 } == true }
        rule.shoot("incoming")
        rule.runOnUiThread { desk.screens.add(Screen.Files) }
        rule.shoot("files")
        rule.onNodeWithContentDescription("Pause the download").performClick()
        assertTrue(desk.texts.stage is Stage.Paused)
        assertEquals(emptySet<String>(), desk.settings.wanted)
        Thread.sleep(400)
        slow = 0
        rule.onNodeWithContentDescription("Go on with the download").assertExists()
        rule.runOnUiThread { desk.texts.start() }
        rule.waitUntil(15_000) { desk.shelves!!.whole }
        assertTrue("$ranges", ranges.last()!!.substringBefore('-').toInt() > 100_000)
        assertTrue(desk.texts.here && desk.libraryFile.length() == starter.size.toLong() && desk.settings.wanted.isEmpty())
        rule.onNodeWithContentDescription("Remove The whole library").performClick()
        rule.onNodeWithText("Remove").performClick()
        rule.waitUntil(5_000) { !desk.shelves!!.whole }
        assertFalse(desk.libraryFile.exists())
    }

    @Test
    fun itWaitsForWifiAndStopsWithoutIt() {
        rule.runOnUiThread { desk.net.value = Net(true, true); desk.texts.start() }
        rule.waitForIdle()
        assertEquals(Stage.Waiting("Waiting for Wi-Fi"), desk.texts.stage)
        assertTrue(ranges.isEmpty())
        slow = 60
        rule.runOnUiThread { desk.net.value = Net(true, false) }
        rule.waitUntil(10_000) { (desk.texts.stage as? Stage.Running)?.let { it.there > 200_000 } == true }
        rule.runOnUiThread { desk.net.value = Net(true, true) }
        rule.waitUntil(5_000) { desk.texts.stage == Stage.Waiting("Waiting for Wi-Fi") }
        slow = 0
        // Or the reader allows any connection
        rule.runOnUiThread { desk.settings.onlyWifi = false }
        rule.waitUntil(15_000) { desk.shelves!!.whole }
        assertEquals(2, ranges.size)
    }

    @Test
    fun aWrongFileIsNotKept() {
        sum = "0".repeat(64)
        rule.runOnUiThread { desk.texts.start() }
        rule.waitUntil(15_000) { desk.texts.stage is Stage.Failed }
        assertFalse(desk.libraryFile.exists() || desk.shelves!!.whole)
    }

    private fun take(bytes: ByteArray): String {
        val uri = Uri.parse("content://elsewhere/file")
        shadowOf(rule.activity.contentResolver).registerInputStream(uri, bytes.inputStream())
        rule.runOnUiThread { desk.trouble = null; desk.settings.welcomed = true; desk.import(uri) }
        rule.waitUntil(15_000) { desk.taking == null && desk.trouble != null }
        return desk.trouble!!
    }

    @Test
    fun aFileOfTheReadersIsTaken() {
        assertEquals("This is not a library of Triveṇī.", take("something else altogether".toByteArray()))
        assertFalse(desk.shelves!!.whole)
        // Cut off in the middle
        assertTrue(take(starter.copyOf(starter.size / 2)).isNotEmpty())
        assertFalse(desk.shelves!!.whole)
        assertEquals("The whole library is on the phone now.", take(starter))
        rule.waitUntil(5_000) { desk.shelves!!.whole }
        assertFalse(File(desk.libraryFile.parentFile, "taken.copy").exists())
        rule.runOnUiThread { desk.screens.add(Screen.Help) }
        rule.shoot("help")
    }
}
