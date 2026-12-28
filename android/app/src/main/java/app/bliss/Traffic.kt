package app.bliss

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.TextButton
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

/** Connections and the journal: a screen over the tabs, opened from Главная. */
@Composable
fun Traffic(frame: Frame, c: Commands, back: () -> Unit) {
    var paused by remember { mutableStateOf<List<String>?>(null) }
    var days by remember { mutableStateOf(1) }
    var appQuery by remember { mutableStateOf("") }
    var clear by remember { mutableStateOf(false) }
    var draft by remember { mutableStateOf<String?>(null) }
    draft?.let { RuleEditor(frame, null, c, close = { draft = null }, initial = it) }
    if (clear) AlertDialog(
        onDismissRequest = { clear = false },
        title = { Text("Очистить журнал?") },
        text = { Text("Будут удалены все записи, в том числе скрытые фильтром. Статистика останется.") },
        confirmButton = { TextButton(onClick = {
            paused = null
            c("clear_log")
            clear = false
        }) { Text("Очистить", color = C.BlockText) } },
        dismissButton = { TextButton(onClick = { clear = false }) { Text("Отмена") } },
    )
    var tab by remember { mutableStateOf("conns") }
    var query by remember { mutableStateOf("") }
    var severity by remember { mutableStateOf("Все") }
    var logSearch by remember { mutableStateOf("") }
    val context = androidx.compose.ui.platform.LocalContext.current
    // The table and the log cross the socket only while this screen asks.
    val period = if (tab == "apps") days else 0
    DisposableEffect(tab == "log", period, frame.connected) {
        c("usage", "days" to period)
        c("table", "open" to (tab != "log" && period == 0))
        c("log", "open" to (tab == "log"))
        onDispose { c("usage", "days" to 0); c("table", "open" to false); c("log", "open" to false) }
    }
    Column(Modifier.fillMaxSize().statusBarsPadding().navigationBarsPadding().padding(horizontal = 12.dp)) {
        Row(Modifier.height(56.dp), verticalAlignment = Alignment.CenterVertically) {
            IconBtn(Icons.Back, C.N300, "Назад", onClick = back)
            Column {
                Text("Трафик", style = T.title.copy(fontSize = 22.sp))
                Text("${plural(frame.numbers.active.toLong(), "соединение", "соединения", "соединений")} сейчас · ${frame.numbers.opened} за сессию",
                    style = T.tiny.copy(fontSize = 12.5.sp))
            }
        }
        if (tab != "apps") Column(Modifier.padding(horizontal = 4.dp, vertical = 8.dp).fillMaxWidth().card().padding(16.dp)) {
            Row(verticalAlignment = Alignment.Bottom) {
                Text("↓ ${rate(frame.numbers.downRate)}", style = T.body.copy(fontWeight = FontWeight.Bold, fontSize = 20.sp, color = C.Accent300))
                Spacer(Modifier.width(14.dp))
                Text("↑ ${rate(frame.numbers.upRate)}", style = T.body.copy(color = C.N400))
            }
            RateChart(frame.history, active = true, modifier = Modifier.padding(vertical = 10.dp).fillMaxWidth().height(56.dp))
            Text("за сессию ↓ ${bytes(frame.numbers.downTotal)} · ↑ ${bytes(frame.numbers.upTotal)}" +
                (frame.numbers.latency?.let { " · задержка $it мс" } ?: ""), style = T.tiny.copy(fontSize = 12.5.sp))
        }
        Row(
            Modifier.padding(horizontal = 4.dp, vertical = 4.dp).fillMaxWidth().clip(RoundedCornerShape(24.dp))
                .background(C.Tint).border(1.dp, Color(0x14EFE8F5), RoundedCornerShape(24.dp)).padding(4.dp),
        ) {
            for ((key, label) in listOf("conns" to "Связи", "apps" to "Приложения", "log" to "Журнал")) {
                val on = tab == key
                Box(
                    Modifier.weight(1f).height(40.dp).clip(RoundedCornerShape(20.dp))
                        .background(if (on) C.Accent.copy(alpha = 0.13f) else Color.Transparent).clickable { tab = key },
                    contentAlignment = Alignment.Center,
                ) { Text(label, style = T.body.copy(fontSize = 14.sp, fontWeight = FontWeight.Bold, color = if (on) C.Accent else C.N500)) }
            }
        }
        if (tab != "log") {
            if (period == 0) Search(query, "Приложение или адрес") { query = it }
            val q = query.trim()
            val rows = frame.table.orEmpty().filter { r ->
                q.isEmpty() || r.target.contains(q, true) || r.app?.let {
                    it.contains(q, true) || Apps.label(context, it).contains(q, true)
                } == true
            }
            if (tab == "apps") {
                Row(Modifier.horizontalScroll(rememberScrollState()).padding(vertical = 6.dp),
                    horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    for ((n, label) in listOf(1 to "Сегодня", 7 to "7 дней", 30 to "30 дней", 0 to "В списке")) {
                        Chip(label, n == days) { days = n }
                    }
                }
                if (period != 0) Search(appQuery, "Найти приложение") { appQuery = it }
                val groups = if (period == 0) trafficByApp(rows) else frame.usage.orEmpty().filter { g ->
                    val name = g.pkg?.let { Apps.label(context, it) } ?: "Без приложения"
                    name.contains(appQuery.trim(), true) || g.pkg?.contains(appQuery.trim(), true) == true
                }
                val peak = groups.firstOrNull()?.total?.coerceAtLeast(1L) ?: 1L
                val colors = listOf(C.Accent, C.Violet, C.Good, Color(0xFFFFCB79), Color(0xFF61BFFF), C.N500)
                LazyColumn(Modifier.fillMaxSize()) {
                    item { UsageChart(groups, colors) }
                    if (groups.isEmpty()) item { Text("Нет данных за выбранный период", style = T.small, modifier = Modifier.padding(12.dp)) }
                    itemsIndexed(groups, key = { _, g -> g.pkg.orEmpty() }) { i, g ->
                        val name = g.pkg?.let { Apps.label(context, it) } ?: "Без приложения"
                        Row(Modifier.fillMaxWidth().padding(vertical = 5.dp).card().padding(12.dp),
                            verticalAlignment = Alignment.CenterVertically) {
                            if (g.pkg != null) AppIcon(g.pkg, name) else Ico(Icons.Globe, C.N400, 40.dp)
                            Spacer(Modifier.width(12.dp))
                            Column(Modifier.weight(1f)) {
                                Row {
                                    Text(name, style = T.body, maxLines = 1, modifier = Modifier.weight(1f))
                                    Text(bytes(g.total), style = T.body.copy(color = C.Accent))
                                }
                                Text("↓ ${bytes(g.down)} · ↑ ${bytes(g.up)}" +
                                    if (period == 0) " · ${plural(g.count.toLong(), "связь", "связи", "связей")}" else "", style = T.tiny)
                                Box(Modifier.padding(top = 8.dp).fillMaxWidth().height(4.dp).clip(S.pill).background(C.Hair)) {
                                    Box(Modifier.fillMaxWidth(g.total.toFloat() / peak).height(4.dp).background(colors[i.coerceAtMost(5)]))
                                }
                            }
                        }
                    }
                }
            } else
            LazyColumn(Modifier.fillMaxSize()) {
                if (rows.isEmpty()) item {
                    Text(if (q.isBlank()) "Соединений пока нет" else "Ничего не найдено", style = T.small,
                        modifier = Modifier.padding(16.dp))
                }
                if (rows.isNotEmpty()) item {
                    Text("Удерживайте соединение, чтобы создать правило", style = T.tiny, modifier = Modifier.padding(8.dp))
                }
                items(rows) { r ->
                    Row(
                        Modifier.fillMaxWidth().heightIn(min = 58.dp)
                            .combinedClickable(onLongClickLabel = "Создать правило", onLongClick = {
                                draft = targetCondition(r.target)
                            }, onClick = { draft = targetCondition(r.target) }).padding(horizontal = 12.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Column(Modifier.weight(1f).padding(vertical = 6.dp)) {
                            Text(r.target, style = T.body.copy(color = if (r.closed) C.N500 else C.Text), maxLines = 1)
                            val app = r.app?.let { Apps.label(context, it) }
                            Text(listOfNotNull(app, "↓ ${bytes(r.down)} · ↑ ${bytes(r.up)}", r.rule).joinToString(" · "),
                                style = T.tiny.copy(fontSize = 12.5.sp), maxLines = 1)
                        }
                        Pill(r.route, r.closed)
                    }
                }
            }
        } else {
            val lines = remember(paused, frame.log, severity, logSearch) {
                journalView(paused ?: frame.log.orEmpty(), severity, logSearch)
            }
            Search(logSearch, "Поиск в журнале") { logSearch = it }
            Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                Chip("Очистить", false, color = C.Bad) { clear = true }
                Chip(if (paused == null) "Пауза" else "Продолжить", paused != null) {
                    paused = if (paused == null) frame.log.orEmpty() else null
                }
                for (level in listOf("Все", "Info", "Warn", "Error")) Chip(level, severity == level) { severity = level }
            }
            // Asked here, written by the engine with the secrets taken out
            // (report.rs), sent through Android's share sheet.
            var asked by remember { mutableStateOf<Long?>(null) }
            LaunchedEffect(frame.journal) {
                val before = asked ?: return@LaunchedEffect
                if (frame.journal <= before) return@LaunchedEffect
                asked = null
                val text = try { java.io.File(context.filesDir, "journal.txt").readText() } catch (_: Exception) { return@LaunchedEffect }
                val head = "Bliss ${BuildConfig.VERSION_NAME} на Android ${android.os.Build.VERSION.RELEASE}\n"
                val send = android.content.Intent(android.content.Intent.ACTION_SEND).setType("text/plain")
                    .putExtra(android.content.Intent.EXTRA_SUBJECT, "Журнал Bliss")
                    .putExtra(android.content.Intent.EXTRA_TEXT, head + text)
                context.startActivity(android.content.Intent.createChooser(send, "Поделиться журналом"))
            }
            Row(Modifier.padding(top = 8.dp, start = 4.dp, end = 4.dp), verticalAlignment = Alignment.CenterVertically) {
                Text("Весь журнал без ссылок, ключей и адресов серверов", style = T.tiny.copy(fontSize = 12.sp), modifier = Modifier.weight(1f))
                Btn("Поделиться", accent = false, icon = Icons.Share) { asked = frame.journal; c("share_log") }
            }
            LazyColumn(Modifier.fillMaxSize().padding(top = 6.dp).clip(RoundedCornerShape(16.dp)).background(C.Sunk).padding(8.dp)) {
                if (lines.isEmpty()) item { Text("Нет записей", style = T.small) }
                items(lines.asReversed()) { line ->
                    val color = when {
                        " ERROR " in line -> C.BlockText
                        " WARN " in line -> Color(0xFFD9B16A)
                        else -> C.N300
                    }
                    Text(line, style = T.body.copy(fontFamily = FontFamily.Monospace, fontWeight = FontWeight.Normal,
                        fontSize = 12.sp, color = color), modifier = Modifier.padding(vertical = 3.dp))
                }
            }
        }
    }
}


internal fun journalView(lines: List<String>, level: String, query: String): List<String> {
    val wanted = level.uppercase()
    val q = query.trim()
    return lines.filter { line ->
        val severity = line.substringAfter(' ').trimStart().substringBefore(' ')
        (level == "Все" || severity == wanted) && line.contains(q, ignoreCase = true)
    }
}

data class AppTraffic(val pkg: String?, val down: Long, val up: Long, val count: Int) {
    val total get() = down + up
}

internal fun trafficByApp(rows: List<ConnRow>) = rows.groupBy { it.app?.ifBlank { null } }.map { (pkg, group) ->
    AppTraffic(pkg, group.sumOf { it.down }, group.sumOf { it.up }, group.size)
}.sortedByDescending { it.total }

internal fun targetCondition(target: String): String {
    val host = target.substringBeforeLast(':').removeSurrounding("[", "]")
    return if (':' in host || host.all { it.isDigit() || it == '.' }) "ip:$host" else "full:$host"
}

@Composable
private fun UsageChart(groups: List<AppTraffic>, colors: List<Color>) {
    val total = groups.sumOf { it.total }
    if (total <= 0) return
    val slices = groups.take(5).map { it.total } + groups.drop(5).sumOf { it.total }
    Row(Modifier.fillMaxWidth().card().padding(14.dp), verticalAlignment = Alignment.CenterVertically) {
        Canvas(Modifier.size(110.dp).padding(8.dp)) {
            var start = -90f
            slices.forEachIndexed { i, amount ->
                val sweep = 360f * amount / total
                if (sweep > 0) drawArc(colors[i], start, sweep, false, style = Stroke(15.dp.toPx()))
                start += sweep
            }
        }
        Column(Modifier.weight(1f).padding(start = 14.dp)) {
            Text(bytes(total), style = T.sheet)
            Text("↓ ${bytes(groups.sumOf { it.down })} · ↑ ${bytes(groups.sumOf { it.up })}", style = T.small)
            if (groups.size > 5) Text("Серый сектор — остальные", style = T.tiny)
        }
    }
}
