package io.kyrenaios.triveni

import android.Manifest
import android.app.Activity
import android.content.Intent
import android.net.Uri
import android.content.pm.PackageManager
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import java.io.File
import org.junit.Assert.*
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config

/** The first start: what the welcome screen asks of Android is answered when that screen is gone. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = PHONE)
class FirstTest {
    @get:Rule
    val rule = createAndroidComposeRule<MainActivity>()

    private val desk get() = (rule.activity.application as App).desk

    @Before
    fun begin() = rule.waitUntil(20_000) { desk.reading != null }

    @Test
    fun theFileThatWasPickedIsTaken() {
        rule.onNodeWithText("I have the file").performClick()
        rule.waitForIdle()
        rule.onNodeWithText("Texts on this phone").assertExists()
        val asked = shadowOf(rule.activity).nextStartedActivityForResult
        assertEquals(Intent.ACTION_OPEN_DOCUMENT, asked.intent.action)
        val file = File(rule.activity.cacheDir, "other.sqlite").apply { writeText("not one of ours") }
        rule.runOnUiThread { shadowOf(rule.activity).receiveResult(asked.intent, Activity.RESULT_OK, Intent().setData(Uri.fromFile(file))) }
        // It was looked at, and refused
        rule.waitUntil(5_000) { desk.trouble != null }
    }

    @Test
    fun theDownloadStartsAfterTheQuestionAboutNotifications() {
        rule.onNodeWithText("Download in the background").performClick()
        rule.waitForIdle()
        assertTrue(desk.settings.wanted.isEmpty())
        val asked = shadowOf(rule.activity).lastRequestedPermission
        rule.runOnUiThread {
            rule.activity.onRequestPermissionsResult(asked.requestCode, arrayOf(Manifest.permission.POST_NOTIFICATIONS), intArrayOf(PackageManager.PERMISSION_DENIED))
        }
        rule.waitForIdle()
        assertEquals(setOf("library"), desk.settings.wanted)
    }
}
