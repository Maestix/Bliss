package app.bliss

import android.content.Context
import android.content.Intent
import android.content.pm.ShortcutInfo
import android.content.pm.ShortcutManager
import android.graphics.drawable.Icon
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Text
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

internal const val OPEN_FAVORITE = "app.bliss.FAVORITE"

// The launcher gets only the display name and the same opaque key used by Select.
@Composable
internal fun FavoriteShortcuts(context: Context, frame: Frame) {
    if (!frame.connected) return
    val favorites = remember(frame.servers) {
        frame.servers.filter { it.favorite && it.key.isNotBlank() }
            .distinctBy { it.key }.map { it.key to it.name }
    }
    LaunchedEffect(favorites) {
        withContext(Dispatchers.IO) {
            runCatching {
                val manager = context.getSystemService(ShortcutManager::class.java) ?: return@runCatching
                val wanted = favorites.take(manager.maxShortcutCountPerActivity)
                val actual = manager.dynamicShortcuts.sortedBy { it.rank }.map { it.id to it.shortLabel.toString() }
                val shortcuts = wanted.mapIndexed { index, (key, name) ->
                    val label = name.ifBlank { "Сервер ${index + 1}" }.take(48)
                    val intent = Intent(context, MainActivity::class.java).setAction(OPEN_FAVORITE)
                        .putExtra("favorite", key).addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP)
                    ShortcutInfo.Builder(context, "favorite-$key").setShortLabel(label)
                        .setRank(index).setIcon(Icon.createWithResource(context, R.mipmap.ic_launcher))
                        .setIntent(intent).build()
                }
                if (actual != shortcuts.map { it.id to it.shortLabel.toString() }) {
                    manager.setDynamicShortcuts(shortcuts)
                }
            }
        }
    }
}

// MainActivity is exported. An incoming intent must never switch a live VPN by itself.
@Composable
internal fun FavoriteSheet(frame: Frame, key: String, c: Commands, close: () -> Unit, start: () -> Unit) {
    val index = frame.servers.indexOfFirst { it.favorite && it.key == key }
    val server = frame.servers.getOrNull(index)
    var waiting by remember(key) { mutableStateOf(false) }
    LaunchedEffect(waiting, frame.current, frame.connected, index) {
        if (waiting && frame.connected && index >= 0 && frame.current == index) {
            waiting = false
            close()
            if (frame.state != "on" && frame.state != "busy") start()
        }
    }
    BlissSheet(close) {
        Column(Modifier.fillMaxWidth().padding(20.dp)) {
            when {
                !frame.connected -> Text("Загрузка…", style = T.body)
                server == null -> Text("Этого сервера больше нет в избранном", style = T.body)
                else -> {
                    Text(server.name, style = T.sheet, modifier = Modifier.padding(bottom = 16.dp))
                    Btn(if (frame.state == "on") "Выбрать сервер" else "Подключиться",
                        modifier = Modifier.fillMaxWidth(), enabled = !waiting) {
                        c("select", "index" to index, "key" to key)
                        if (frame.state == "on" || frame.state == "busy") close() else waiting = true
                    }
                }
            }
        }
    }
}
