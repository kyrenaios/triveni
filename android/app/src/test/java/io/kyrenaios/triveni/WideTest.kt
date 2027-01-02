package io.kyrenaios.triveni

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

/** A tablet, and a phone on its side. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [35], qualifiers = "w1280dp-h800dp-mdpi")
class WideTest {
    @get:Rule
    val rule = createAndroidComposeRule<MainActivity>()

    private val desk get() = (rule.activity.application as App).desk

    @Before
    fun begin() {
        rule.runOnUiThread { desk.settings.welcomed = true }
        rule.waitUntil(20_000) { desk.reading != null && desk.lexicon != null }
    }

    private fun line(text: String) = rule.onAllNodesWithText(text, substring = true).onFirst()

    @Test
    fun theVersionsStandBesideEachOtherAndThePaneBesideThem() {
        val all = listOf("evaṃ mayā śrutam", "Thus have I heard", "འདི་སྐད་བདག", "如是我聞").map { line(it).getBoundsInRoot() }
        for ((a, b) in all.zipWithNext()) assertTrue("$all", b.left > a.right && b.top < a.bottom)
        rule.shoot("wide")
        rule.onNodeWithContentDescription("Notes").performClick()
        rule.onNodeWithText("Write about the passage").assertExists()
        rule.shoot("wide-notes")
        // With less room the versions stand one below the other, still beside the Sanskrit
        val now = listOf("evaṃ mayā śrutam", "Thus have I heard", "འདི་སྐད་བདག").map { line(it).getBoundsInRoot() }
        assertTrue("$now", now[1].left > now[0].right && now[2].top >= now[1].bottom)
        rule.shoot("wide-notes")
        rule.onNodeWithContentDescription("Close").performClick()
        line("འདི་སྐད་བདག").performTouchInput { click(topLeft + androidx.compose.ui.geometry.Offset(40f, 20f)) }
        rule.onNodeWithText("Explain here").assertExists()
        rule.waitForIdle()
        rule.shoot("wide-word")
    }

    @Test
    @Config(qualifiers = "w844dp-h390dp-night-xhdpi")
    fun aPhoneOnItsSideHasOneBar() {
        rule.onNodeWithContentDescription("Next passage").assertExists()
        rule.shoot("low")
    }
}
