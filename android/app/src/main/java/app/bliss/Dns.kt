package app.bliss

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.verticalScroll
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.toggleable
import androidx.compose.runtime.*
import androidx.compose.material3.Text
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.unit.sp
import java.time.Instant
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import androidx.compose.ui.unit.dp
import org.json.JSONObject

private val providers = listOf("cloudflare" to "Cloudflare", "quad9" to "Quad9",
    "google" to "Google", "adguard" to "AdGuard", "auto" to "Авто", "custom" to "Свой")

@Composable
private fun dnsHealth(frame: Frame): Pair<String, androidx.compose.ui.graphics.Color> {
    val enabled = remember(frame.doh) { JSONObject(frame.doh).optBoolean("enabled") }
    val available = remember(frame.dnsStatus) { JSONObject(frame.dnsStatus).opt("available") }
    return when {
        !frame.connected -> "Защита DNS · ожидание" to C.N400
        !enabled -> "Защита DNS · выкл." to C.N400
        frame.state != "on" -> "Защита DNS · ожидание" to C.N400
        available == true -> "DNS защищён" to C.Good
        available == false -> "Ошибка DNS" to C.BlockText
        else -> "Защита DNS · ожидание" to C.N400
    }
}

@Composable
internal fun DnsLink(frame: Frame, open: () -> Unit, modifier: Modifier = Modifier) {
    val (text, tint) = dnsHealth(frame)
    Row(modifier.padding(top = 4.dp).clip(S.pill).clickable(role = Role.Button, onClick = open)
        .heightIn(min = 48.dp).padding(horizontal = 12.dp),
        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
        Ico(Icons.Globe, tint, 17.dp)
        Text(text, style = T.small.copy(color = tint))
        Ico(Icons.Right, C.N500, 16.dp)
    }
}

private enum class DnsPane(val title: String) {
    Servers("Серверы"), Domains("Домены"), Log("Журнал")
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun DnsScreen(frame: Frame, c: Commands, back: () -> Unit) {
    // Keep credentials and query history out of Android's saved instance state.
    var draft by remember(frame.doh) { mutableStateOf(frame.doh) }
    val cfg = remember(draft) { JSONObject(draft) }
    val saved = remember(frame.doh) { JSONObject(frame.doh) }
    val status = remember(frame.dnsStatus) { JSONObject(frame.dnsStatus) }
    var pane by androidx.compose.runtime.saveable.rememberSaveable { mutableStateOf(DnsPane.Servers) }
    val changed = draft != frame.doh
    val enabled = cfg.optBoolean("enabled")
    val running = frame.connected && frame.state == "on" && frame.dnsLine.isNotBlank()
    val ready = running && !changed && saved.optBoolean("enabled")
    val (health, tint) = dnsHealth(frame)

    fun update(key: String, value: Any) { draft = JSONObject(draft).put(key, value).toString() }

    @Composable
    fun field(key: String, label: String, hint: String) {
        Text(label, style = T.small, modifier = Modifier.padding(top = 6.dp))
        Search(cfg.optString(key), hint, Modifier.semantics { contentDescription = label }) { update(key, it) }
    }

    @Composable
    fun option(key: String, title: String) {
        val on = cfg.optBoolean(key)
        Row(Modifier.fillMaxWidth().heightIn(min = 48.dp).toggleable(on, role = Role.Switch,
            onValueChange = { update(key, it) }), verticalAlignment = Alignment.CenterVertically) {
            Text(title, style = T.body, modifier = Modifier.weight(1f).padding(end = 8.dp))
            Toggle(on) { update(key, it) }
        }
    }

    Column(Modifier.fillMaxSize().statusBarsPadding().navigationBarsPadding().imePadding()) {
        Row(Modifier.padding(horizontal = 4.dp).heightIn(min = 56.dp), verticalAlignment = Alignment.CenterVertically) {
            IconBtn(Icons.Back, C.N300, "Назад", onClick = back)
            Text("Защита DNS", style = T.title.copy(fontSize = 22.sp))
        }
        Column(Modifier.weight(1f).verticalScroll(rememberScrollState()).padding(horizontal = 16.dp, vertical = 8.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp)) {
            Column(Modifier.fillMaxWidth().card().padding(16.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    Ico(Icons.Shield, tint)
                    Text(health, style = T.body.copy(color = tint))
                }
                if (frame.connected && frame.doh != "{}") {
                    option("enabled", "DNS через HTTPS (DoH)")
                    if (saved.optBoolean("enabled")) {
                        if (running) {
                            Text(frame.dnsLine + " · В кеше " + status.optInt("cached"), style = T.small)
                            if (status.optString("results").isNotBlank()) Text(status.optString("results"), style = T.tiny)
                        } else {
                            val provider = providers.firstOrNull { it.first == saved.optString("provider") }
                            provider?.let { Text("Провайдер · " + it.second, style = T.small) }
                            Text("Для проверки подключитесь к серверу", style = T.tiny)
                        }
                        val testing = status.optBoolean("testing")
                        Btn(if (testing) "Проверяю…" else "Проверить DNS", enabled = ready && !testing,
                            modifier = Modifier.fillMaxWidth()) { c("probe_dns") }
                    } else if (!enabled) {
                        Text("Включите DoH, чтобы шифровать DNS-запросы внутри VPN и блокировать домены.", style = T.tiny)
                    }
                } else {
                    Text("Ожидание подключения к движку Bliss…", style = T.tiny)
                }
            }
            if (enabled && frame.connected) {
                FlowRow(Modifier.fillMaxWidth().selectableGroup(), horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                    for (item in DnsPane.entries) {
                        val selected = pane == item
                        Box(Modifier.clip(S.pill).background(if (selected) C.Accent.copy(alpha = 0.14f) else C.Tint)
                            .selectable(selected, role = Role.Tab) { pane = item }
                            .heightIn(min = 48.dp).padding(horizontal = 12.dp), contentAlignment = Alignment.Center) {
                            Text(item.title, style = T.small.copy(color = if (selected) C.Accent else C.N300))
                        }
                    }
                }
                Column(Modifier.fillMaxWidth().card().padding(16.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                    when (pane) {
                        DnsPane.Servers -> {
                            val provider = cfg.optString("provider")
                            FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp),
                                verticalArrangement = Arrangement.spacedBy(6.dp)) {
                                for ((key, name) in providers) Chip(name, provider == key) { update("provider", key) }
                            }
                            when (provider) {
                                "custom" -> {
                                    field("custom", "Адрес DoH", "https://dns.example.net/dns-query")
                                    field("ip", "IPv4 сервера", "203.0.113.1")
                                }
                                "auto" -> Text("При подключении и проверке Bliss выбирает самый быстрый из трёх серверов — Cloudflare, Quad9 и Google.", style = T.tiny)
                                "adguard" -> Text("AdGuard блокирует рекламу и трекеры. Резервный Cloudflare их не фильтрует.", style = T.tiny)
                            }
                            option("proxy", "Через выбранный прокси")
                            val backup = when (provider) {
                                "cloudflare" -> "Quad9"
                                "auto" -> "следующий по скорости"
                                else -> "Cloudflare"
                            }
                            option("fallback", "Резервный DoH · $backup")
                            Text("Bliss перехватывает DNS на порту 53 внутри VPN. Это не затрагивает приложения вне VPN и их собственный защищённый DNS. При ошибке обычный DNS не используется.", style = T.tiny)
                        }
                        DnsPane.Domains -> {
                            field("blocked", "Блокировать с поддоменами", "ads.example.net, tracker.example.net")
                            field("local_domains", "Локальные домены", "lan, home.arpa")
                            Text("Разделяйте домены запятыми. Локальные имена не уходят в публичный DNS. Для них укажите отдельный DoH.", style = T.tiny)
                            if (cfg.optString("local_domains").isNotBlank()) {
                                field("local_url", "Локальный DoH · напрямую", "https://dns.example.net/dns-query")
                                field("local_ip", "IPv4 сервера", "192.168.1.2")
                            }
                        }
                        DnsPane.Log -> {
                            option("log", "Вести журнал запросов")
                            Text("Последние 20 запросов хранятся только в памяти.", style = T.tiny)
                            Btn("Очистить кеш и журнал", accent = false, enabled = ready,
                                modifier = Modifier.fillMaxWidth()) { c("clear_dns") }
                            if (cfg.optBoolean("log") && saved.optBoolean("log")) DnsJournal(status)
                        }
                    }
                }
            }
        }
        if (changed && frame.connected) {
            FlowRow(Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 6.dp),
                horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.End)) {
                Btn("Отменить", accent = false) { draft = frame.doh }
                Btn("Применить") { c("set_doh", "config" to cfg) }
            }
        }
    }
}

@Composable
private fun DnsJournal(status: JSONObject) {
    var query by remember { mutableStateOf("") }
    Search(query, "Поиск по домену или типу") { query = it }
    val rows = status.optJSONArray("log")
    val formatter = remember { DateTimeFormatter.ofPattern("HH:mm:ss").withZone(ZoneId.systemDefault()) }
    val term = query.trim()
    var shown = 0
    if (rows != null) for (i in 0 until rows.length()) {
        val row = rows.optJSONObject(i) ?: continue
        val name = row.optString("domain")
        val kind = row.optString("kind")
        if (!name.contains(term, true) && !kind.contains(term, true)) continue
        shown++
        Row(Modifier.fillMaxWidth().padding(vertical = 6.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Column(Modifier.weight(1f)) {
                Text(name, style = T.body)
                Text(formatter.format(Instant.ofEpochSecond(row.optLong("at"))), style = T.tiny)
            }
            Text(kind, style = T.small.copy(color = C.Accent))
        }
    }
    if (shown == 0) Text(if (rows == null || rows.length() == 0) "Запросов пока нет" else "Ничего не найдено", style = T.tiny)
}
