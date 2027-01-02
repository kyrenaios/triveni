package io.kyrenaios.triveni

import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import org.junit.Assert.*
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [35], qualifiers = PHONE)
class ScreensTest {
    @get:Rule
    val rule = createAndroidComposeRule<MainActivity>()

    private val desk get() = (rule.activity.application as App).desk

    @Before
    fun begin() {
        rule.runOnUiThread { desk.settings.welcomed = true }
        rule.waitUntil(20_000) { desk.reading != null }
    }

    private fun read(file: String, at: Int = 0) {
        rule.runOnUiThread { desk.openFrom(file, at) }
        rule.waitUntil(5_000) { desk.reading!!.run { this.file == file && this.at == at } }
        rule.waitForIdle()
    }

    @Test
    fun itBeginsWithTheDiamondSutraAndGoesOn() {
        assertEquals(SUTRA to "1–77", desk.reading!!.run { file to label })
        assertEquals(listOf("English, ours", "Tibetan, D16", "Chinese, T235"), desk.reading!!.shown)
        rule.shoot("parallel")
        rule.onNodeWithContentDescription("Previous passage").assertIsNotEnabled()
        rule.onNodeWithContentDescription("Next passage").performClick()
        rule.waitUntil(5_000) { desk.reading!!.label == "78–155" }
    }

    @Test
    @Config(qualifiers = "+night")
    fun byNight() = rule.shoot("night")

    @Test
    fun versionsAreChosenAndKept() {
        rule.onNodeWithContentDescription("Versions").performClick()
        rule.shoot("versions")
        rule.onNodeWithText("Chinese, T235").performScrollTo().performClick()
        rule.onNodeWithText("Chinese, T220h").performScrollTo().performClick()
        assertEquals(listOf("English, ours", "Tibetan, D16", "Chinese, T220h"), desk.reading!!.shown)
        read("SA_K06_bsu053_u")
        read(SUTRA)
        assertEquals(listOf("English, ours", "Tibetan, D16", "Chinese, T220h"), desk.reading!!.shown)
        // None at all is a choice as well
        rule.runOnUiThread { desk.reading!!.shown.forEach(desk::toggle) }
        read(SUTRA, 1)
        assertEquals(emptyList<String>(), desk.reading!!.shown)
    }

    @Test
    fun theLettersChangeWhereverOneIs() {
        rule.runOnUiThread { desk.settings.row = 3; desk.settings.devanagari = true; desk.settings.wylie = true }
        rule.waitUntil(5_000) { desk.reading!!.view.devanagari && desk.reading!!.view.wylie }
        assertEquals(3, desk.settings.row)
        assertTrue(desk.reading!!.lines[1].sides[0].text.startsWith("अथ खलु"))
        rule.onAllNodesWithText("bcom ldan 'das", substring = true).onFirst().assertExists()
        rule.shoot("devanagari")
        rule.runOnUiThread { desk.openFrom("SA_GK19_kmeghdpu", 0) }
        rule.waitUntil(5_000) { desk.reading!!.verse }
        rule.shoot("verse")
    }

    @Test
    fun theLibraryOpensAText() {
        rule.onNodeWithContentDescription("Library").performClick()
        rule.shoot("library")
        rule.onNode(hasSetTextAction()).performTextInput("meghaduta")
        rule.waitUntil(5_000) { rule.onAllNodesWithText("Kālidāsa", substring = true).fetchSemanticsNodes().isNotEmpty() }
        rule.onNodeWithText("Meghadūta").performClick()
        rule.waitUntil(5_000) { rule.onAllNodesWithText("messenger", substring = true, ignoreCase = true).fetchSemanticsNodes().isNotEmpty() }
        rule.shoot("work")
        rule.onNodeWithContentDescription("Favourite").performClick()
        rule.onNodeWithText("Read from the beginning").performClick()
        rule.waitUntil(5_000) { desk.reading!!.title == "Meghadūta" && desk.screens.isEmpty() }
        assertEquals(listOf("SA_GK19_kmeghdpu", SUTRA), desk.recent().map { it.file })
        rule.onNodeWithContentDescription("Library").performClick()
        rule.onNodeWithText("Favourites").assertExists()
        rule.runOnUiThread { desk.favour("SA_GK19_kmeghdpu") }
    }

    /** As with the whole library, whose shelves have categories in groups. */
    @Test
    fun aShelfHasItsCategories() {
        rule.runOnUiThread { desk.shelf = "Buddhist scriptures"; desk.screens.add(Screen.Shelves); desk.screens.add(Screen.Shelf) }
        rule.onNodeWithText("Prajñāpāramitā").assertExists()
        rule.onNodeWithText("Shorter sūtras").performClick()
        rule.onNodeWithText("Prajñāpāramitāhṛdayasūtra").assertExists()
        rule.shoot("shelf")
        rule.onNodeWithText("Prajñāpāramitāhṛdayasūtra").performClick()
        rule.onNodeWithText("Read from the beginning").assertExists()
    }

    @Test
    fun aReferenceOpensItsPassageAtTheRow() {
        rule.onNode(hasText("1 – 77") and hasClickAction()).performClick()
        rule.onNode(hasSetTextAction()).performTextInput("100")
        rule.onNode(hasSetTextAction()).performImeAction()
        rule.waitUntil(5_000) { desk.reading!!.label == "78–155" }
        rule.waitForIdle()
        val line = desk.reading!!.lines[desk.reading!!.passage.find("100")!!.toInt()]
        assertEquals("100", line.reference)
        rule.onNodeWithText(line.sides[0].text.substringBefore(" |"), substring = true).assertIsDisplayed()
        assertEquals(2, seek(listOf("1.1–1.9", "1.10–1.20", "2.1–2.9"), "2.5"))
        assertNull(seek(listOf("3–4"), "1"))
    }

    @Test
    fun aNoteIsKeptShownAndDeleted() {
        rule.onNodeWithContentDescription("Notes").performClick()
        rule.onNodeWithText("Write about the passage").performClick()
        rule.onNode(hasSetTextAction()).performTextInput("The beginning")
        rule.onNodeWithText("Keep").performClick()
        rule.waitUntil(5_000) { desk.reading!!.entries.size == 1 }
        rule.runOnUiThread { desk.addNote(desk.reading!!.passage.choose(0u, 1u, 0u, 1u, 9u), "On these words") }
        rule.waitUntil(5_000) { desk.reading!!.entries.size == 2 }
        rule.onNodeWithText("On these words").assertExists()
        rule.shoot("notes")
        // In the other letters it is at the same words
        rule.runOnUiThread { desk.settings.devanagari = true }
        rule.waitUntil(5_000) { desk.reading!!.view.devanagari }
        assertTrue(desk.reading!!.entries.any { it.quote.startsWith("अथ") && it.marks.size == 1 })
        rule.runOnUiThread { desk.reading!!.entries.forEach { desk.deleteNote(it.id) } }
        rule.waitUntil(5_000) { desk.reading!!.entries.isEmpty() }
    }

    @Test
    fun theSourceSaysWhereItIsFrom() {
        rule.onNodeWithContentDescription("Notes").performClick()
        rule.onNodeWithText("Source").performClick()
        rule.onAllNodesWithText("Vaidya", substring = true).onFirst().assertExists()
        rule.onNodeWithText("CC BY-NC-SA 4.0").assertExists()
        rule.onAllNodesWithText("Translated by AI", substring = true).assertCountEquals(2)
        rule.shoot("source")
    }

    @Test
    fun theAppearanceChangesAndStays() {
        rule.onNodeWithText("Aa").performClick()
        rule.shoot("appearance")
        rule.onNodeWithText("Sanskrit only").performClick()
        assertTrue(desk.settings.flips)
        rule.onNodeWithText("Tiro Devanagari Sanskrit").performScrollTo().performClick()
        rule.onNodeWithText("Noto Serif Devanagari").performClick()
        rule.shoot("faces")
        assertEquals("noto_devanagari", Settings(rule.activity.getSharedPreferences("triveni", 0)).devanagariFace)
        // One without Tibetan is not offered for it
        rule.runOnUiThread { desk.choosing = Role.Tibetan }
        rule.onNodeWithText("Noto Serif Devanagari").assertDoesNotExist()
    }

    @Test
    fun aFontFileIsJudgedAddedAndRemoved() {
        fun bytes(id: Int) = rule.activity.resources.openRawResource(id).use { it.readBytes() }
        val tiro = judge("tiro.ttf", bytes(R.font.tiro_sanskrit), rule.activity.cacheDir)
        assertEquals(setOf(Role.Devanagari, Role.Latin), tiro.report.roles)
        assertEquals(setOf(Role.Latin), judge("g.otf", bytes(R.font.eb_garamond), rule.activity.cacheDir).report.roles)
        assertEquals(setOf(Role.Tibetan), judge("t.ttf", bytes(R.font.noto_tibetan), rule.activity.cacheDir).report.roles)
        assertTrue(runCatching { judge("x.txt", "not a font".toByteArray(), rule.activity.cacheDir) }.isFailure)
        rule.runOnUiThread {
            val id = desk.faces.add(tiro, null, null)
            assertEquals(id, desk.faces.of(id, Role.Latin).id)
            desk.settings.latinFace = id
        }
        rule.waitForIdle()
        rule.runOnUiThread { desk.faces.remove(desk.faces.own.single()) }
        // And without it, the first that comes with the app
        assertEquals("eb_garamond", desk.faces.of(desk.settings.latinFace, Role.Latin).id)
    }

    @Test
    fun theLicencesAreThere() {
        rule.runOnUiThread { desk.screens.add(Screen.About) }
        rule.onNodeWithText("84000", substring = true).assertExists()
        rule.shoot("about")
        rule.onNodeWithText("Licences of typefaces and libraries").performScrollTo().performClick()
        rule.waitUntil(5_000) { rule.onAllNodesWithText("Triveni is built with these libraries.").fetchSemanticsNodes().isNotEmpty() }
        val all = rule.activity.assets.open("licences.txt").bufferedReader().readText()
        for (it in listOf("Tiro", "EB Garamond", "Noto", "uniffi ", "JNA", "AndroidX", "SIL OPEN FONT LICENSE", "Mozilla Public License")) assertTrue(it, it in all)
    }

    /** Android refuses more than 32 actions, with a crash. The tests do not ask Android. */
    @Test
    fun aScreenReaderCanDoWhatAFingerDoes() {
        val all = rule.onAllNodes(SemanticsMatcher.keyIsDefined(SemanticsActions.CustomActions)).fetchSemanticsNodes().map { it.config[SemanticsActions.CustomActions] }
        assertTrue(all.isNotEmpty() && all.all { it.size <= 32 })
        rule.runOnUiThread { assertTrue(all.flatten().first { it.label == "Choose this row" }.action()) }
        rule.onNodeWithText("Underline").assertExists()
    }
}
