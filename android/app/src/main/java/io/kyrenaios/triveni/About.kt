package io.kyrenaios.triveni

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalUriHandler
import androidx.compose.ui.unit.dp
import io.kyrenaios.triveni.core.tibetanCredits
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

private const val SOURCE = "https://github.com/kyrenaios/triveni"

@Composable
fun AboutScreen(desk: Desk) {
    val context = LocalContext.current
    val uris = LocalUriHandler.current
    val version = remember { context.packageManager.getPackageInfo(context.packageName, 0).versionName.orEmpty() }
    Scaffold(topBar = { Bar("About Triveṇī", desk) }) { inside ->
        Column(Modifier.padding(inside).fillMaxSize().verticalScroll(rememberScrollState()).padding(horizontal = 20.dp).padding(bottom = 32.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
            Text("Version $version. Free software, under the MIT licence.")
            Text(SOURCE, Modifier.clickable { runCatching { uris.openUri(SOURCE) } }, MaterialTheme.colorScheme.primary)
            Credit("Texts", "From GRETIL, DharmaNexus and others. Each keeps the terms of its source, which “Source” beside it names. Many are CC BY-NC-SA: the library as a whole may be passed on only without charge, with credit and under the same terms.")
            Credit("Tibetan and Chinese", "The Derge canon and CBETA’s texts, matched with the Sanskrit by a program: MITRA-parallel by Dharmamitra, CC BY-NC-SA 4.0.")
            Credit("English", "Most is by AI: DharmaNexus’s translations by Dharmamitra, and ours, which are CC0. Nobody has reviewed them.")
            Credit("Sanskrit dictionary", "Monier-Williams, 1899, from the Cologne Digital Sanskrit Dictionaries.")
            Text("Tibetan dictionaries", Modifier.padding(top = 12.dp), style = MaterialTheme.typography.titleMedium)
            for (book in remember { tibetanCredits() }) Text(spelled(book), style = MaterialTheme.typography.bodyMedium)
            Credit("Typefaces", "Tiro Devanagari Sanskrit by Tiro Typeworks, Noto Serif Devanagari and Noto Serif Tibetan by Google, and EB Garamond by Georg Duffner and Octavio Pardo. SIL Open Font License 1.1.")
            Text("None of them has a part in Triveṇī or endorses it.", color = MaterialTheme.colorScheme.onSurfaceVariant)
            OutlinedButton({ desk.screens.add(Screen.Licences) }, Modifier.padding(top = 8.dp)) { Text("Licences of typefaces and libraries") }
        }
    }
}

@Composable
private fun Credit(title: String, credits: String) {
    Text(title, Modifier.padding(top = 12.dp), style = MaterialTheme.typography.titleMedium)
    SelectionContainer { Text(credits) }
}

@Composable
fun LicencesScreen(desk: Desk) {
    val context = LocalContext.current
    val parts by produceState(emptyList<String>()) {
        value = withContext(Dispatchers.IO) { context.assets.open("licences.txt").bufferedReader().use { it.readText() }.split(Regex("\n{2,}")) }
    }
    Scaffold(topBar = { Bar("Licences", desk) }) { inside ->
        LazyColumn(Modifier.padding(inside).fillMaxSize(), contentPadding = PaddingValues(20.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
            items(parts) { Text(it.trim('=', '\n'), style = MaterialTheme.typography.bodySmall) }
        }
    }
}
