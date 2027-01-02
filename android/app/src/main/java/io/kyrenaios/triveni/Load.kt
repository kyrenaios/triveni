package io.kyrenaios.triveni

import android.app.*
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.net.ConnectivityManager
import android.net.Network
import android.net.NetworkCapabilities
import android.net.Uri
import android.os.Build
import android.os.IBinder
import android.provider.OpenableColumns
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import io.kyrenaios.triveni.core.Hitch
import io.kyrenaios.triveni.core.Loader
import io.kyrenaios.triveni.core.Watcher
import java.io.File
import java.util.Locale
import kotlinx.coroutines.*
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.first

/** What becomes of a file that is being fetched. */
sealed interface Stage {
    data object Idle : Stage
    /** There is no connection, or only one that costs. */
    data class Waiting(val why: String) : Stage
    data class Running(val there: Long, val size: Long) : Stage
    data object Checking : Stage
    data class Paused(val there: Long, val size: Long) : Stage
    data class Failed(val why: String) : Stage

    /** Goes on by itself. */
    val busy get() = this is Waiting || this is Running || this is Checking
}

fun megabytes(bytes: Long) =
    if (bytes >= 999_500_000) String.format(Locale.ROOT, "%.2f GB", bytes / 1e9) else String.format(Locale.ROOT, "%d MB", Math.round(bytes / 1e6))

/** A file to download. */
class Load(private val desk: Desk, private val name: String, val title: String, val about: String, val file: File, val usual: Long) {
    private val loader = Loader(file.path)
    private var job: Job? = null
    /** From elsewhere, in tests. */
    var address: String? = null

    var stage by mutableStateOf<Stage>(Stage.Idle)
        private set
    var here by mutableStateOf(file.exists())
        private set

    /** It is to be fetched, as soon as it can be. */
    val wanted get() = name in desk.settings.wanted

    /** Fetch it, or go on with it, now and whenever the app starts until it is here. */
    fun start() {
        if (job?.isActive == true) return
        desk.settings.wanted += name
        stage = Stage.Waiting("Starting…")
        LoadService.start(desk.context)
        job = desk.scope.launch {
            var pause = 2_000L
            while (true) {
                desk.net.value.trouble(desk.settings.onlyWifi)?.let { stage = Stage.Waiting(it) }
                desk.allowed()
                try {
                    val before = (stage as? Stage.Running)?.there ?: 0
                    fetch()
                    desk.settings.wanted -= name
                    here = true
                    stage = Stage.Idle
                    desk.openLibrary()
                    return@launch
                } catch (e: Hitch.Offline) {
                    stage = Stage.Waiting("No answer from the server. Trying again soon.")
                    delay(pause)
                    pause = (pause * 2).coerceAtMost(120_000)
                } catch (e: Hitch.Stopped) {
                    // The connection is not the one wanted any more
                } catch (e: Hitch.Failed) {
                    desk.settings.wanted -= name
                    stage = Stage.Failed(e.message ?: "It did not work.")
                    return@launch
                }
            }
        }
    }

    private suspend fun fetch() = coroutineScope {
        val release = withContext(Dispatchers.IO) { loader.latest(address) }
        val size = release.size.toLong()
        val there = withContext(Dispatchers.IO) { loader.begun(release).toLong() }
        room(size - there)
        stage = Stage.Running(there, size)
        // Stops when the phone leaves the Wi-Fi
        val watch = launch { desk.net.first { it.trouble(desk.settings.onlyWifi) != null }; loader.stop() }
        try {
            // It cannot be interrupted, only told to stop
            withContext(Dispatchers.IO + NonCancellable) {
                var last = 0L
                loader.download(release, object : Watcher {
                    override fun there(bytes: ULong) {
                        val now = System.nanoTime()
                        if (bytes.toLong() < size && now - last < 200_000_000) return
                        last = now
                        desk.scope.launch { if (stage is Stage.Running) stage = if (bytes.toLong() >= size) Stage.Checking else Stage.Running(bytes.toLong(), size) }
                    }
                })
            }
        } finally {
            watch.cancel()
        }
    }

    private fun room(needed: Long) {
        val free = file.parentFile!!.usableSpace
        if (free < needed + (20 shl 20)) throw Hitch.Failed("There is not enough room on the phone: it needs ${megabytes(needed)}, and ${megabytes(free)} are free.")
    }

    fun pause() {
        val now = stage
        job?.cancel()
        loader.stop()
        desk.settings.wanted -= name
        stage = if (now is Stage.Running) Stage.Paused(now.there, now.size) else Stage.Idle
    }

    /** Forget what was fetched so far. */
    fun cancel() {
        val old = job
        pause()
        desk.scope.launch {
            old?.join()
            withContext(Dispatchers.IO) { loader.discard() }
            stage = Stage.Idle
        }
    }

    /** Free its room on the phone. */
    suspend fun remove() {
        withContext(Dispatchers.IO) { file.delete() }
        here = false
        desk.openLibrary()
    }

    /** Take a copy of a file as this, if it is one. */
    suspend fun settle(copy: File) {
        withContext(Dispatchers.IO) { loader.settle(copy.path) }
        if (job?.isActive == true) cancel()
        here = true
        stage = Stage.Idle
        desk.openLibrary()
    }

    /** The name of the latest release, if it is not this one. */
    suspend fun newer(than: String): String? = withContext(Dispatchers.IO) { loader.latest(address) }.tag.takeIf { it != than }
}

/** The connection that the phone has. */
data class Net(val connected: Boolean, val metered: Boolean) {
    /** Why nothing can be fetched now. */
    fun trouble(onlyWifi: Boolean) = when {
        !connected -> "Waiting for a connection"
        metered && onlyWifi -> "Waiting for Wi-Fi"
        else -> null
    }
}

fun watchNet(context: Context): MutableStateFlow<Net> {
    val manager = context.getSystemService(ConnectivityManager::class.java)
    fun of(c: NetworkCapabilities?) = Net(
        c?.hasCapability(NetworkCapabilities.NET_CAPABILITY_INTERNET) == true,
        c?.hasCapability(NetworkCapabilities.NET_CAPABILITY_NOT_METERED) != true,
    )
    val now = MutableStateFlow(of(manager.getNetworkCapabilities(manager.activeNetwork)))
    manager.registerDefaultNetworkCallback(object : ConnectivityManager.NetworkCallback() {
        override fun onCapabilitiesChanged(network: Network, capabilities: NetworkCapabilities) { now.value = of(capabilities) }
        override fun onLost(network: Network) { now.value = Net(false, true) }
    })
    return now
}

/**
 * Take the library that the reader picked or sent to the app. Throws, with words
 * for them, if it is none.
 */
suspend fun take(desk: Desk, uri: Uri, say: (Long, Long) -> Unit) {
    val resolver = desk.context.contentResolver
    val copy = File(desk.libraryFile.parentFile, "taken.copy")
    try {
        withContext(Dispatchers.IO) {
            val size = resolver.query(uri, arrayOf(OpenableColumns.SIZE), null, null, null)
                ?.use { if (it.moveToFirst() && !it.isNull(0)) it.getLong(0) else null } ?: 0
            val free = copy.parentFile!!.usableSpace
            check(free > size + (20 shl 20)) { "There is not enough room on the phone: it needs ${megabytes(size)}, and ${megabytes(free)} are free." }
            val from = resolver.openInputStream(uri) ?: error("The file cannot be read.")
            from.use { copy.outputStream().use { to ->
                val buffer = ByteArray(1 shl 18)
                var there = 0L
                while (true) {
                    ensureActive()
                    val n = from.read(buffer)
                    if (n < 0) break
                    // Nothing else need be copied whole to see that it is not ours
                    if (there == 0L) check(n >= 15 && String(buffer, 0, 15, Charsets.US_ASCII) == "SQLite format 3") { "This is not a library of Triveṇī." }
                    to.write(buffer, 0, n)
                    there += n
                    say(there, size)
                }
            } }
        }
        desk.texts.settle(copy)
    } finally {
        withContext(NonCancellable + Dispatchers.IO) { copy.delete() }
    }
}

/** Keeps the app alive while it fetches, and shows how far it is. */
class LoadService : Service() {
    private val scope = MainScope()
    private val desk get() = (application as App).desk

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        if (intent?.action == PAUSE) desk.loads.filter { it.stage.busy }.forEach { it.pause() }
        show(notification())
        scope.coroutineContext.cancelChildren()
        scope.launch {
            snapshotFlow { desk.loads.map { it.stage } }.collect { stages ->
                if (stages.none { it.busy }) {
                    stopForeground(STOP_FOREGROUND_REMOVE)
                    stopSelf()
                } else {
                    getSystemService(NotificationManager::class.java).notify(ID, notification())
                    delay(500)
                }
            }
        }
        return START_NOT_STICKY
    }

    private fun show(n: Notification) {
        if (Build.VERSION.SDK_INT >= 29) startForeground(ID, n, ServiceInfo.FOREGROUND_SERVICE_TYPE_DATA_SYNC) else startForeground(ID, n)
    }

    /** Android gives it six hours in a day; it goes on when the app is opened again. */
    override fun onTimeout(startId: Int, fgsType: Int) = stopSelf()

    override fun onDestroy() = scope.cancel()

    private fun notification(): Notification {
        val channel = NotificationChannel(CHANNEL, "Downloads", NotificationManager.IMPORTANCE_LOW)
        getSystemService(NotificationManager::class.java).createNotificationChannel(channel)
        val load = desk.loads.firstOrNull { it.stage is Stage.Running } ?: desk.loads.firstOrNull { it.stage.busy }
        val flags = PendingIntent.FLAG_IMMUTABLE
        val builder = Notification.Builder(this, CHANNEL)
            .setSmallIcon(R.drawable.ic_download)
            .setColor(0xff0b4f5c.toInt())
            .setContentTitle(load?.title ?: "Triveṇī")
            .setOngoing(true)
            .setOnlyAlertOnce(true)
            .setContentIntent(PendingIntent.getActivity(this, 0, Intent(this, MainActivity::class.java), flags))
            .addAction(Notification.Action.Builder(null, "Pause", PendingIntent.getService(this, 1, Intent(this, LoadService::class.java).setAction(PAUSE), flags)).build())
        when (val s = load?.stage) {
            is Stage.Running -> builder.setContentText("${megabytes(s.there)} of ${megabytes(s.size)}").setProgress(1000, (s.there * 1000 / s.size).toInt(), false)
            is Stage.Waiting -> builder.setContentText(s.why)
            is Stage.Checking -> builder.setContentText("Checking…").setProgress(0, 0, true)
            else -> {}
        }
        return builder.build()
    }

    companion object {
        private const val CHANNEL = "downloads"
        private const val ID = 1
        private const val PAUSE = "pause"

        fun start(context: Context) {
            // Android refuses when the app is not in front: then it goes on without
            runCatching { context.startForegroundService(Intent(context, LoadService::class.java)) }
        }
    }
}
