package io.kyrenaios.triveni

import android.view.View
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import io.kyrenaios.triveni.core.Service
import java.io.File
import java.net.InetAddress
import java.net.ServerSocket
import javax.crypto.KeyGenerator
import kotlin.concurrent.thread
import org.junit.After
import org.junit.Assert.*
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/** Against a service on this computer that answers like Claude's. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [35], qualifiers = PHONE)
class AskTest {
    @get:Rule
    val rule = createAndroidComposeRule<MainActivity>()

    private val desk get() = (rule.activity.application as App).desk
    private val server = ServerSocket(0, 50, InetAddress.getByName("127.0.0.1"))
    @Volatile private var wait = 0L
    private val bodies = mutableListOf<String>()

    private val answer = "The word is `evaṃ` [1], the **first** of the sūtra; not so in [999].\\n\\n" +
        "```notes\\n[{\\\"place\\\": \\\"1\\\", \\\"quote\\\": \\\"evaṃ\\\", \\\"note\\\": \\\"The theme\\\"}]\\n```"

    @Before
    fun begin() {
        thread(isDaemon = true) {
            while (!server.isClosed) {
                val socket = runCatching { server.accept() }.getOrNull() ?: break
                thread(isDaemon = true) { runCatching { socket.use {
                    val input = it.getInputStream()
                    val head = StringBuilder()
                    while (!head.endsWith("\r\n\r\n")) head.append(input.read().toChar())
                    val length = Regex("content-length: (\\d+)", RegexOption.IGNORE_CASE).find(head)?.groupValues?.get(1)?.toInt() ?: 0
                    val body = String(input.readNBytes(length))
                    if (length > 0) synchronized(bodies) { bodies += body }
                    val (code, json) = when {
                        "good-key" !in head -> 401 to """{"error": {"message": "invalid"}}"""
                        "/v1/models" in head -> 200 to """{"data": [{"id": "claude-haiku-5-5", "display_name": "Claude Haiku 5.5"}, {"id": "claude-opus-5-6", "display_name": "Claude Opus 5.6"}]}"""
                        else -> 200.also { Thread.sleep(wait) } to """{"stop_reason": "end_turn", "content": [{"type": "text", "text": "$answer"}]}"""
                    }
                    val bytes = json.toByteArray()
                    it.getOutputStream().write("HTTP/1.1 $code X\r\nContent-Length: ${bytes.size}\r\nConnection: close\r\n\r\n".toByteArray() + bytes)
                } } }
            }
        }
        rule.runOnUiThread { desk.settings.welcomed = true }
        rule.waitUntil(20_000) { desk.reading != null }
        val lock = KeyGenerator.getInstance("AES").apply { init(256) }.generateKey()
        rule.runOnUiThread {
            desk.keys.lock = { lock }
            desk.services = { "http://127.0.0.1:${server.localPort}" }
            desk.choose(Service.CLAUDE)
        }
    }

    @After
    fun end() = server.close()

    private fun connect() {
        rule.onNodeWithContentDescription("Ask").performClick()
        rule.onNodeWithText("Connect an AI").performClick()
        rule.onNode(hasSetTextAction()).performTextInput("bad-key")
        rule.onNodeWithText("Connect").performClick()
        rule.waitUntil(5_000) { rule.onAllNodesWithText("The service does not accept the key.").fetchSemanticsNodes().isNotEmpty() }
        assertFalse(desk.keys.has(Service.CLAUDE))
        rule.onNode(hasSetTextAction()).performTextReplacement("good-key")
        rule.onNodeWithText("Connect").performClick()
        rule.waitUntil(5_000) { Service.CLAUDE in desk.connected }
        rule.shoot("connect")
        assertEquals("good-key", desk.keys.get(Service.CLAUDE))
        assertFalse("good-key" in String(File(rule.activity.noBackupFilesDir, "key-claude").readBytes(), Charsets.ISO_8859_1))
        assertEquals("claude-opus-5-6", desk.model!!.id)
        rule.onNodeWithContentDescription("Back").performClick()
    }

    @Test
    fun aQuestionIsAnsweredSavedAndItsNoteTaken() {
        connect()
        rule.onNodeWithContentDescription("Ask").performClick()
        rule.shoot("ask")
        rule.onNode(hasSetTextAction()).performTextInput("Why this word?")
        rule.onAllNodesWithContentDescription("Ask").onLast().performClick()
        rule.waitUntil(10_000) { desk.reading!!.talk.exchanges.size == 1 }
        rule.onNodeWithText("not in the passage: 999", substring = true).assertExists()
        assertTrue(bodies.last().contains("Why this word?") && bodies.last().contains("evaṃ mayā"))
        rule.shoot("answer")
        rule.onNodeWithText("Save").performScrollTo().performClick()
        rule.waitUntil(5_000) { desk.reading!!.talk.saved.size == 1 }
        rule.onNodeWithText("Add").performScrollTo().performClick()
        rule.waitUntil(5_000) { desk.reading!!.entries.size == 1 }
        assertEquals("evaṃ" to "Claude Opus 5.6", desk.reading!!.entries[0].run { quote to model })
        // What was said before goes along
        rule.runOnUiThread { desk.ask("And then?") }
        rule.waitUntil(10_000) { desk.reading!!.talk.exchanges.size == 2 }
        assertTrue("Why this word?" in bodies.last() && "And then?" in bodies.last())
        rule.runOnUiThread { desk.keep(desk.reading!!.talk.exchanges[0], false); desk.deleteNote(desk.reading!!.entries[0].id) }
        rule.waitUntil(5_000) { desk.reading!!.talk.saved.isEmpty() && desk.reading!!.entries.isEmpty() }
    }

    @Test
    fun aQuestionCanBeStopped() {
        connect()
        wait = 1500
        rule.runOnUiThread { desk.ask("Slow?") }
        rule.waitUntil(5_000) { bodies.isNotEmpty() }
        rule.runOnUiThread { desk.reading!!.talk.stop() }
        assertEquals("Slow?", desk.reading!!.talk.draft)
        Thread.sleep(1800)
        rule.waitForIdle()
        assertTrue(desk.reading!!.talk.run { exchanges.isEmpty() && pending == null && trouble == null })
    }
}
