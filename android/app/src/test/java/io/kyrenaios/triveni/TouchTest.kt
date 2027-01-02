package io.kyrenaios.triveni

import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.text.TextLayoutResult
import org.junit.Assert.*
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/** What fingers do on the page. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [35], qualifiers = PHONE)
class TouchTest {
    @get:Rule
    val rule = createAndroidComposeRule<MainActivity>()

    private val desk get() = (rule.activity.application as App).desk

    @Before
    fun begin() {
        rule.runOnUiThread { desk.settings.welcomed = true }
        rule.waitUntil(20_000) { desk.reading != null && desk.lexicon != null }
        rule.waitForIdle()
    }

    private fun flip() {
        rule.runOnUiThread { desk.settings.flips = true }
        rule.waitForIdle()
    }

    /** What is marked as chosen on the page that is seen. */
    private fun marked() = rule.onAllNodes(hasAnyAncestor(hasTestTag("sanskrit") or hasTestTag("versions") or hasTestTag("parallel"))).fetchSemanticsNodes().mapNotNull { node ->
        val text = node.config.getOrNull(SemanticsProperties.Text)?.firstOrNull() ?: return@mapNotNull null
        text.getStringAnnotations("chosen", 0, text.length).lastOrNull()?.let { text.text.substring(it.start, it.end) }
    }

    private fun line(start: String) = rule.onAllNodes(hasText(start, substring = true) and hasAnyAncestor(hasTestTag("sanskrit") or hasTestTag("versions") or hasTestTag("parallel"))).onFirst()

    /** Where a word of a line is, on the screen. */
    private fun at(start: String, word: String): Offset {
        val node = line(start).fetchSemanticsNode()
        val got = mutableListOf<TextLayoutResult>()
        node.config[SemanticsActions.GetTextLayoutResult].action!!(got)
        val from = got[0].layoutInput.text.text.indexOf(word)
        assertTrue("$word in $start", from >= 0)
        return node.positionInRoot + got[0].getBoundingBox(from + word.length / 2).center
    }

    private fun touch(block: TouchInjectionScope.() -> Unit) {
        rule.onRoot().performTouchInput(block)
        rule.waitForIdle()
    }

    private fun scrollTo(text: String) {
        val row = desk.reading!!.lines.indexOfFirst { l -> l.sides.any { text in it.text } }
        rule.runOnUiThread { desk.reading!!.jump = row }
        rule.waitUntil(5_000) { desk.reading!!.jump == null && rule.onAllNodesWithText(text, substring = true).fetchSemanticsNodes().isNotEmpty() }
        rule.waitForIdle()
    }

    private fun top(tag: String) = rule.onNodeWithTag(tag).fetchSemanticsNode().config[SemanticsProperties.VerticalScrollAxisRange].value()
    private fun flipped() = rule.onAllNodesWithContentDescription("Show the Sanskrit").fetchSemanticsNodes().isNotEmpty()

    @Test
    fun aTapOnSanskritOpensTheDictionary() {
        scrollTo("atha khalu bhagavān pūrvāhṇa")
        touch { click(at("atha khalu bhagavān pūrvāhṇa", "bhagavān")) }
        assertEquals(listOf("bhagavān"), marked())
        rule.waitUntil(5_000) { rule.onAllNodesWithText("bhaga", substring = true).fetchSemanticsNodes().isNotEmpty() && rule.onAllNodesWithText("nom.", substring = true).fetchSemanticsNodes().isNotEmpty() }
        rule.shoot("word-sanskrit")
        androidx.test.espresso.Espresso.pressBack()
        rule.waitForIdle()
        assertEquals(emptyList<String>(), marked())
    }

    @Test
    fun aTapOnTibetanGivesTheWholeWordWithWylieAndPhonetics() {
        scrollTo("འདི་སྐད་བདག་གིས་ཐོས་པ")
        touch { click(at("བཅོམ་ལྡན་འདས་མཉན", "ལྡན")) }
        rule.waitUntil(5_000) { rule.onAllNodesWithText("bcom ldan", substring = true).fetchSemanticsNodes().isNotEmpty() }
        rule.onAllNodesWithText("chomden", substring = true).onFirst().assertExists()
        // All of the word is marked, and not the syllable that was touched
        assertEquals(1, marked().size)
        assertTrue("${marked()}", marked()[0].startsWith("བཅོམ་ལྡན་འདས"))
        rule.shoot("word-tibetan")
    }

    /** In 84000 the meaning is what the entry is headed with. */
    @Test
    fun aTibetanEntrySaysWhatTheWordMeans() {
        scrollTo("འདི་སྐད་བདག་གིས་ཐོས་པ")
        touch { click(at("འདི་སྐད་བདག་གིས་ཐོས་པ", "འཕགས")) }
        rule.waitUntil(5_000) { rule.onAllNodesWithText("Phakpa Sherab", substring = true).fetchSemanticsNodes().isNotEmpty() }
        rule.shoot("word-84000")
    }

    @Test
    fun aTapOnEnglishOffersWhatCanBeDone() {
        scrollTo("Therefore, Subhūti, listen")
        touch { click(at("Therefore, Subhūti, listen", "listen")) }
        assertEquals(listOf("listen"), marked())
        rule.onNodeWithText("Underline").assertExists()
    }

    @Test
    fun holdAndDragChoosesWholeWordsAndRows() {
        flip()
        val line = "atha khalu bhagavān pūrvāhṇa"
        val (a, b) = at(line, "khalu") to at(line, "nivāsya")
        touch { down(a); advanceEventTime(700); moveTo((a + b) / 2f); moveTo(b); up() }
        assertEquals(listOf("khalu bhagavān pūrvāhṇakālasamaye nivāsya"), marked())
        rule.shoot("held")
        rule.onNodeWithContentDescription("Clear the choice").performClick()
        // Into the next row, it is rows
        val c = at("atha khalu bhagavān śrāvastīṃ", "caritvā")
        touch { down(a); advanceEventTime(700); moveTo((a + c) / 2f); moveTo(c); up() }
        assertEquals(2, marked().size)
        assertTrue(marked()[0].startsWith("atha khalu bhagavān pūrvāhṇa") && marked()[1].endsWith("|"))
        rule.shoot("rows")
    }

    @Test
    fun aHeldWordShowsWhatItIsAndOpensTheDictionary() {
        flip()
        val a = at("atha khalu bhagavān pūrvāhṇa", "bhagavān")
        touch { down(a); advanceEventTime(700); up() }
        assertEquals(listOf("bhagavān"), marked())
        rule.waitUntil(5_000) { rule.onAllNodesWithText("nom.", substring = true).fetchSemanticsNodes().isNotEmpty() }
        rule.shoot("glance")
        rule.onAllNodesWithText("nom.", substring = true).onFirst().performClick()
        rule.waitUntil(5_000) { rule.onAllNodesWithText("Explain here").fetchSemanticsNodes().isNotEmpty() }
    }

    @Test
    fun aDragToTheEdgeScrollsOn() {
        flip()
        val a = at("evaṃ mayā śrutam", "mayā")
        val page = rule.onNodeWithTag("sanskrit").fetchSemanticsNode()
        val low = Offset(a.x, page.positionInRoot.y + page.size.height - 20f)
        rule.onRoot().performTouchInput { down(a); advanceEventTime(700); moveTo((a + low) / 2f); moveTo(low) }
        rule.mainClock.advanceTimeBy(1500)
        rule.onRoot().performTouchInput { up() }
        rule.waitForIdle()
        assertTrue(top("sanskrit") > 0f)
        assertTrue("${marked().size}", marked().size > 2)
    }

    @Test
    fun aSwipeTurnsTheLeafAndBack() {
        flip()
        touch { swipe(Offset(400f, 1200f), Offset(400f, 500f), 900) }
        val place = top("sanskrit")
        assertTrue(place > 0f)
        assertEquals(emptyList<String>(), marked())
        touch { swipe(Offset(650f, 700f), Offset(150f, 710f), 300) }
        assertTrue(flipped())
        rule.shoot("flipped")
        assertTrue(rule.onAllNodes(hasText("bhagavān", substring = true) and hasAnyAncestor(hasTestTag("versions"))).fetchSemanticsNodes().isEmpty())
        touch { swipe(Offset(150f, 700f), Offset(650f, 690f), 300) }
        assertFalse(flipped())
        assertEquals(place, top("sanskrit"), 0f)
        // A scroll along the arc of a thumb turns nothing
        touch { swipe(Offset(400f, 1200f), Offset(620f, 800f), 250) }
        assertFalse(flipped())
    }
}
