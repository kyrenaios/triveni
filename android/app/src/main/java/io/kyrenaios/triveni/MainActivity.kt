package io.kyrenaios.triveni

import android.content.Intent
import android.net.Uri
import android.os.Build
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.scaleIn
import androidx.compose.animation.togetherWith
import androidx.compose.runtime.saveable.rememberSaveableStateHolder
import androidx.activity.compose.BackHandler
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        // No strip behind the buttons: every screen ends above them
        if (Build.VERSION.SDK_INT >= 29) window.isNavigationBarContrastEnforced = false
        val desk = (application as App).desk
        setContent { Theme { Whole(desk) } }
        // Not once more when the phone is only turned
        if (savedInstanceState == null) receive(intent)
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        receive(intent)
    }

    /** A file that another app sends. */
    private fun receive(intent: Intent) {
        @Suppress("DEPRECATION")
        val uri = when (intent.action) {
            Intent.ACTION_VIEW -> intent.data
            Intent.ACTION_SEND -> intent.getParcelableExtra<Uri>(Intent.EXTRA_STREAM)
            else -> null
        } ?: return
        // Another app could name a file of this one's own
        if (uri.scheme != "content") return
        val desk = (application as App).desk
        desk.settings.welcomed = true
        if (Screen.Files !in desk.screens) desk.screens.add(Screen.Files)
        desk.import(uri)
    }
}

@Composable
fun Whole(desk: Desk) {
    val snack = remember { SnackbarHostState() }
    LaunchedEffect(desk.trouble) {
        desk.trouble?.let { snack.showSnackbar(it); desk.trouble = null }
    }
    BackHandler(desk.screens.isNotEmpty()) { desk.screens.removeAt(desk.screens.lastIndex) }
    CompositionLocalProvider(LocalWays provides rememberWays(desk)) {
    Surface(Modifier.fillMaxSize()) {
        Box {
            // What was searched and how far it was scrolled is there again on the way back
            val kept = rememberSaveableStateHolder()
            val before = remember { mutableSetOf<Screen>() }
            LaunchedEffect(desk.screens.toList()) {
                (before - desk.screens.toSet()).forEach { kept.removeState(it.name) }
                before.clear()
                before += desk.screens
            }
            AnimatedContent(
                desk.screens.lastOrNull(), label = "screen",
                transitionSpec = { (fadeIn(tween(220, 60)) + scaleIn(tween(260, 40), .97f)) togetherWith fadeOut(tween(90)) },
            ) { screen ->
                kept.SaveableStateProvider(screen?.name ?: "reader") {
                    when (screen) {
                        null -> if (!desk.settings.welcomed) WelcomeScreen(desk) else ReaderScreen(desk)
                        Screen.Shelves -> ShelvesScreen(desk)
                        Screen.Shelf -> ShelfScreen(desk)
                        Screen.Work -> WorkScreen(desk)
                        Screen.Face -> FaceScreen(desk)
                        Screen.AddFace -> AddFaceScreen(desk)
                        Screen.Files -> FilesScreen(desk)
                        Screen.Help -> HelpScreen(desk)
                        Screen.Connect -> ConnectScreen(desk)
                        Screen.About -> AboutScreen(desk)
                        Screen.Licences -> LicencesScreen(desk)
                    }
                }
            }
            SnackbarHost(snack, Modifier.align(Alignment.BottomCenter).navigationBarsPadding().padding(bottom = 88.dp))
        }
    }
    }
}

/** The bar of a screen over the reader. */
@Composable
fun Bar(title: String, desk: Desk, actions: @Composable () -> Unit = {}) = TopAppBar(
    title = { Text(title) },
    navigationIcon = { IconButton({ desk.screens.removeLastOrNull() }) { Icon(Icons.back, "Back") } },
    actions = { actions() },
)
