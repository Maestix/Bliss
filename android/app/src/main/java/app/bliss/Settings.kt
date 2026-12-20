package app.bliss

import android.content.Intent
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.tween
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.runtime.LaunchedEffect
import android.provider.Settings as AndroidSettings
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.foundation.horizontalScroll
import androidx.compose.runtime.setValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

@Composable
fun Settings(frame: Frame, c: Commands, openTraffic: () -> Unit, openNetwork: (String, String) -> Unit) {
    val context = LocalContext.current
    Column(
        Modifier.fillMaxSize().statusBarsPadding().verticalScroll(rememberScrollState()).padding(horizontal = 16.dp),
    ) {
        Text("Настройки", style = T.title, modifier = Modifier.padding(top = 8.dp, bottom = 12.dp))

        if (frame.update.version != null) UpdateCard(frame.update, c)
        Section("Оформление") {
            for (pair in Palette.entries.chunked(2)) {
                Row(Modifier.fillMaxWidth().padding(vertical = 4.dp)) {
                    for (p in pair) {
                        val active = C.palette == p
                        Row(
                            Modifier.weight(1f).padding(horizontal = 3.dp).clip(S.tile).background(p.card)
                                .border(1.dp, if (active) p.accent else C.Hair, S.tile)
                                .clickable { C.select(context, p) }.heightIn(min = 48.dp).padding(10.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Text(if (active) "✓ " else "● ", style = T.body.copy(color = p.accent))
                            Text(p.label, style = T.body)
                        }
                    }
                }
            }
        }
        NetworksCard(frame, openNetwork)
        if (frame.update.version == null) UpdateCard(frame.update, c)
        EngineCard(frame.engine, frame.engineUpdate, c)
        GeoCard(frame.geo, c)
        Section("Kill Switch") {
            val protection = currentProtection(frame.state)
            Row(
                Modifier.fillMaxWidth().heightIn(min = 60.dp).clickable {
                    openVpnSettings(context)
                },
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Column(Modifier.weight(1f)) {
                    Text(when (protection) {
                        TunnelService.Protection.Lockdown -> "Блокировка включена"
                        TunnelService.Protection.AlwaysOn -> "Постоянный VPN без блокировки"
                        TunnelService.Protection.Off -> "Блокировка выключена"
                        null -> "Проверить блокировку в Android"
                    }, style = T.body)
                    Text("При обрыве и ручном отключении Android блокирует интернет, в том числе для приложений «мимо VPN». " +
                        "Нажмите здесь, откройте настройки Bliss в списке VPN и включите «Постоянный VPN» и «Блокировать подключения без VPN».",
                        style = T.tiny.copy(fontSize = 12.5.sp))
                }
                Ico(Icons.Right, C.N600)
            }
        }
        Row(
            Modifier.padding(bottom = 12.dp).fillMaxWidth().card().clickable(onClick = openTraffic).padding(16.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Ico(Icons.Pulse, C.Accent)
            Spacer(Modifier.width(12.dp))
            Column(Modifier.weight(1f)) {
                Text("Трафик, соединения и журнал", style = T.body)
            }
            Ico(Icons.Right, C.N600)
        }
        Row(Modifier.padding(bottom = 24.dp).fillMaxWidth().card().padding(start = 16.dp, top = 16.dp), verticalAlignment = Alignment.Bottom) {
            Column(Modifier.weight(1f).padding(bottom = 18.dp)) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Image(painterResource(R.drawable.mark), null, Modifier.size(24.dp))
                    Spacer(Modifier.width(8.dp))
                    Text("Bliss ${BuildConfig.VERSION_NAME}", style = T.body.copy(fontWeight = FontWeight.Bold, fontSize = 18.sp))
                }
                Text(if (frame.engine.isEmpty()) "движок xray" else "движок ${frame.engine}",
                    style = T.tiny.copy(fontSize = 12.5.sp), modifier = Modifier.padding(top = 4.dp))
                Text("Comfortaa · SIL Open Font License", style = T.tiny.copy(fontSize = 12.5.sp))
                // GPL-3.0 section 7(b): versions passed on keep this line (see NOTICE).
                Text("Автор: Maestix · GPL-3.0", style = T.tiny.copy(fontSize = 12.5.sp))
            }
            // Touched, it counts: «Тише, спит» in the achievements.
            var taps by remember { mutableStateOf(0) }
            val hop = remember { Animatable(0f) }
            LaunchedEffect(taps) {
                if (taps > 0) {
                    hop.animateTo(1f, tween(95))
                    hop.animateTo(0f, tween(190))
                }
            }
            Image(painterResource(R.drawable.bunny), "Зайчик спит в чашке",
                Modifier.size(150.dp, 142.dp).graphicsLayer {
                    translationY = -12.dp.toPx() * hop.value
                    rotationZ = hop.value * (if (taps % 2 == 0) 6f else -6f)
                }.clickable(indication = null, interactionSource = null) {
                    taps++
                    c("achieve", "what" to "pet")
                })
        }
    }
}

@Composable
private fun Section(title: String, content: @Composable () -> Unit) {
    Column(Modifier.padding(bottom = 12.dp).fillMaxWidth().card().padding(16.dp)) {
        Kicker(title, Modifier.padding(bottom = 8.dp))
        content()
    }
}

/**
 * bliss's own updates: this version, a newer one on GitHub with its words,
 * and the button that fetches the APK, checked, and hands it to Android's
 * installer (Installer.kt). Looked for every six hours by itself.
 */
@Composable
private fun UpdateCard(update: UpdateView, c: Commands) {
    val context = LocalContext.current
    // Set by the tap that fetched: the APK goes to the installer once it is here.
    var wanted by remember { mutableStateOf(false) }
    androidx.compose.runtime.LaunchedEffect(update.phase, update.apk, wanted) {
        val apk = update.apk
        if (wanted && update.phase == "ready" && apk != null) {
            wanted = false
            Installer.install(context, apk)
        }
    }
    val busy = update.phase == "checking" || update.phase == "downloading"
    Section("Обновления") {
        if (update.version != null && update.notes.isNotBlank()) {
            Text(update.notes, style = T.tiny.copy(fontSize = 12.5.sp, color = C.N300),
                maxLines = 8, modifier = Modifier.padding(bottom = 8.dp))
        }
        Text(
            when {
                update.phase == "checking" -> "Спрашиваю GitHub…"
                update.phase == "downloading" && update.size > 0 -> "Скачиваю… ${bytes(update.got)} из ${bytes(update.size)}"
                update.phase == "downloading" -> "Скачиваю… ${bytes(update.got)}"
                update.phase == "ready" -> "Скачано и проверено — осталось подтвердить установку"
                update.phase == "failed" -> "Не вышло: ${update.problem ?: ""}"
                update.version != null -> "Вышла версия ${update.version} · ${bytes(update.size)}"
                update.checked != null -> "Это последняя версия · проверено ${ago(update.checked)}"
                else -> "Ещё не проверялось"
            },
            style = T.small.copy(color = if (update.phase == "failed") C.BadText else C.N400),
        )
        val version = update.version
        when {
            version == null -> Btn("Проверить", icon = Icons.Refresh, enabled = !busy,
                modifier = Modifier.padding(top = 10.dp).fillMaxWidth()) { c("update_check") }
            !Installer.allowed(context) -> {
                Text("Android разрешит Bliss ставить приложения после одного переключателя в его настройках.",
                    style = T.tiny.copy(fontSize = 12.5.sp), modifier = Modifier.padding(top = 10.dp))
                Btn("Разрешить установку", icon = Icons.Right, modifier = Modifier.padding(top = 10.dp).fillMaxWidth()) {
                    Installer.askLeave(context)
                }
            }
            update.phase == "ready" && update.apk != null -> Btn("Установить $version", icon = Icons.Refresh,
                modifier = Modifier.padding(top = 10.dp).fillMaxWidth()) { Installer.install(context, update.apk) }
            else -> Btn("Обновить до $version", icon = Icons.Refresh, enabled = !busy,
                modifier = Modifier.padding(top = 10.dp).fillMaxWidth()) {
                wanted = true
                c("update_fetch")
            }
        }
    }
}

/**
 * xray-core: the one in use, a newer one on GitHub on a tap, as on the
 * desktop, and the way back to the APK's own. A downloaded engine is run
 * through Android's loader; one the phone will not run is never put in place.
 */
@Composable
private fun EngineCard(engine: String, view: EngineView, c: Commands) {
    val busy = view.phase == "checking" || view.phase == "downloading"
    Section("Движок") {
        Text(
            (if (engine.isEmpty()) "xray-core" else engine.replace("xray", "xray-core")) +
                if (view.downloaded) " · скачанный" else " · встроенный",
            style = T.body,
        )
        Text(
            when {
                view.phase == "checking" -> "Спрашиваю GitHub…"
                view.phase == "downloading" -> "Скачиваю… ${view.percent ?: 0}%"
                view.phase == "failed" -> "Не вышло: ${view.problem ?: ""}"
                view.offer != null -> "Вышла версия ${view.offer}"
                else -> "Обновляется вместе с Bliss или здесь, по кнопке"
            },
            style = T.small.copy(color = if (view.phase == "failed") C.BadText else C.N400),
            modifier = Modifier.padding(top = 4.dp),
        )
        val offer = view.offer
        if (offer == null) {
            Btn("Проверить движок", icon = Icons.Refresh, enabled = !busy,
                modifier = Modifier.padding(top = 10.dp).fillMaxWidth()) { c("engine_check") }
        } else {
            Btn("Обновить движок до $offer", icon = Icons.Refresh, enabled = !busy,
                modifier = Modifier.padding(top = 10.dp).fillMaxWidth()) { c("engine_update") }
        }
        if (view.downloaded) {
            Btn("Вернуть встроенный", accent = false, enabled = !busy,
                modifier = Modifier.padding(top = 8.dp).fillMaxWidth()) { c("engine_bundled") }
        }
    }
}

/**
 * The rule sets: which list, what is on the phone, and the button. A
 * category rule (`geosite:youtube`) decides nothing until they are here.
 */
@Composable
private fun GeoCard(geo: GeoView, c: Commands) {
    Section("Гео-файлы") {
        for (source in geo.sources) {
            val on = source.key == geo.source
            Row(
                Modifier.fillMaxWidth().clip(RoundedCornerShape(14.dp))
                    .background(if (on) C.Accent.copy(alpha = 0.08f) else Color.Transparent)
                    .clickable(enabled = geo.fetching == null && !on) { c("geo_update", "source" to source.key) }
                    .padding(horizontal = 10.dp, vertical = 9.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Box(Modifier.size(18.dp).clip(CircleShape).border(1.5.dp, if (on) C.Accent else C.N600, CircleShape),
                    contentAlignment = Alignment.Center) {
                    if (on) Box(Modifier.size(9.dp).clip(CircleShape).background(C.Accent))
                }
                Column(Modifier.weight(1f).padding(start = 12.dp)) {
                    Text(source.name, style = T.body)
                    Text(source.about, style = T.tiny.copy(fontSize = 12.sp))
                }
            }
        }
        val here = geo.ip != null && geo.site != null
        Text(
            when {
                geo.fetching != null -> "Скачиваю… ${bytes(geo.fetching)}"
                geo.problem != null -> "Не вышло: ${geo.problem}"
                here -> "На телефоне: ${bytes((geo.ip ?: 0) + (geo.site ?: 0))}" +
                    (geo.updated?.let { " · обновлены ${ago(it)}" } ?: "")
                else -> "Пока не скачаны"
            },
            style = T.small.copy(color = if (geo.problem != null && geo.fetching == null) C.BadText else C.N400),
            modifier = Modifier.padding(top = 10.dp),
        )
        Btn(
            if (here) "Обновить" else "Скачать", icon = Icons.Refresh, enabled = geo.fetching == null,
            modifier = Modifier.padding(top = 10.dp).fillMaxWidth(),
        ) { c("geo_update", "source" to null) }
        Row(Modifier.padding(top = 12.dp), verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f)) {
                Text("Обновлять раз в неделю", style = T.body)
            }
            Toggle(geo.auto) { c("geo_auto", "on" to it) }
        }
    }
}

/** In words: what bliss does on a network — the parts it has, or that it does nothing. */
fun netSummary(n: NetView?): String {
    if (n == null) return "ничего не делаю"
    val parts = listOfNotNull(
        when (n.connect) { "on" -> "включаю"; "off" -> "выключаю"; else -> null },
        n.server?.let { if (it == "auto") "автовыбор" else n.serverName?.let { name -> "сервер $name" } ?: "сервер удалён" },
        n.preset?.let { "пресет «$it»" },
    )
    return if (parts.isEmpty()) "ничего не делаю" else parts.joinToString(" · ")
}

/**
 * Networks: bliss follows the phone. The one it is on, then «любой Wi-Fi»
 * and mobile data, then every Wi-Fi with a rule of its own. A Wi-Fi is told
 * from another only by its name, which Android gives with location
 * permission alone — asked for here, on a tap, and never at install.
 */
@Composable
private fun NetworksCard(frame: Frame, open: (String, String) -> Unit) {
    val context = LocalContext.current
    var allowed by remember { mutableStateOf(canReadWifiNames(context)) }
    var always by remember { mutableStateOf(canReadWifiNamesAlways(context)) }
    // Back from Android's settings, where «Разрешить всегда» is chosen.
    androidx.lifecycle.compose.LifecycleResumeEffect(Unit) {
        val was = allowed to always
        allowed = canReadWifiNames(context)
        always = canReadWifiNamesAlways(context)
        if ((allowed to always) != was) TunnelService.rewatch()
        onPauseOrDispose { }
    }
    val ask = androidx.activity.compose.rememberLauncherForActivityResult(
        androidx.activity.result.contract.ActivityResultContracts.RequestMultiplePermissions(),
    ) {
        allowed = canReadWifiNames(context)
        if (allowed) TunnelService.rewatch()
    }
    // Android 11 and later answer this by opening its own page for bliss's
    // location, where «Разрешить всегда» is; one that will not ask again is
    // sent there directly.
    val askAlways = androidx.activity.compose.rememberLauncherForActivityResult(
        androidx.activity.result.contract.ActivityResultContracts.RequestPermission(),
    ) { granted ->
        always = canReadWifiNamesAlways(context)
        if (granted) TunnelService.rewatch()
        else context.startActivity(
            Intent(AndroidSettings.ACTION_APPLICATION_DETAILS_SETTINGS, android.net.Uri.parse("package:${context.packageName}")),
        )
    }
    Section("Сети") {
        Text("В какой сети Bliss включается, выключается или меняет сервер и пресет.",
            style = T.tiny.copy(fontSize = 12.5.sp), modifier = Modifier.padding(bottom = 6.dp))
        val now = frame.network
        if (now != null) {
            val inherited = !now.own && (now.connect.isNotEmpty() || now.server != null || now.preset != null)
            NetLine("Сейчас: ${now.name}", netSummary(now) + if (inherited) " (как у любого Wi-Fi)" else "", true) {
                open(now.id, now.name)
            }
        }
        val listed = mutableListOf<Pair<String, String>>()
        listed += "wifi" to "Любой Wi-Fi"
        listed += "mobile" to "Мобильная сеть"
        for (n in frame.networks) if (listed.none { it.first == n.id }) listed += n.id to n.name
        for ((id, name) in listed) {
            if (id == now?.id) continue
            NetLine(name, netSummary(frame.networks.firstOrNull { it.id == id }), false) { open(id, name) }
        }
        if (!allowed) {
            Text("Чтобы различать сети Wi-Fi по имени, Android просит доступ к местоположению. " +
                "Bliss читает только имя сети и никогда — где телефон.",
                style = T.tiny.copy(fontSize = 12.5.sp), modifier = Modifier.padding(top = 8.dp, bottom = 8.dp))
            Btn("Различать Wi-Fi по имени", accent = false, modifier = Modifier.fillMaxWidth()) {
                ask.launch(arrayOf(android.Manifest.permission.ACCESS_FINE_LOCATION, android.Manifest.permission.ACCESS_COARSE_LOCATION))
            }
        } else if (!always) {
            Text("Пока Bliss свёрнут, Android прячет имя Wi-Fi, и для любой сети Wi-Fi срабатывает правило «Любой Wi-Fi». " +
                "Чтобы правила для своих сетей срабатывали и с телефоном в кармане, выберите в настройках «Разрешить всегда».",
                style = T.tiny.copy(fontSize = 12.5.sp), modifier = Modifier.padding(top = 8.dp, bottom = 8.dp))
            Btn("Различать Wi-Fi и в фоне", accent = false, modifier = Modifier.fillMaxWidth()) {
                askAlways.launch(android.Manifest.permission.ACCESS_BACKGROUND_LOCATION)
            }
        }
    }
}

fun canReadWifiNames(context: android.content.Context) =
    context.checkSelfPermission(android.Manifest.permission.ACCESS_FINE_LOCATION) == android.content.pm.PackageManager.PERMISSION_GRANTED

/** Wi-Fi names with bliss out of sight too: location «всегда». */
fun canReadWifiNamesAlways(context: android.content.Context) =
    context.checkSelfPermission(android.Manifest.permission.ACCESS_BACKGROUND_LOCATION) == android.content.pm.PackageManager.PERMISSION_GRANTED

@Composable
private fun NetLine(title: String, hint: String, current: Boolean, onClick: () -> Unit) {
    Row(
        Modifier.fillMaxWidth().heightIn(min = 56.dp).clip(RoundedCornerShape(14.dp)).clickable(onClick = onClick),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(Modifier.weight(1f).padding(vertical = 6.dp)) {
            Text(title, style = T.body.copy(color = if (current) C.Accent else C.Text), maxLines = 1)
            Text(hint, style = T.tiny.copy(fontSize = 12.5.sp), maxLines = 2)
        }
        Ico(Icons.Right, C.N600)
    }
}

/**
 * What bliss does on one network: switch itself on, off, or neither; the
 * server to take there, «Автовыбор» or none; and a preset. Each tap saves.
 */
@Composable
fun NetworkSheet(frame: Frame, id: String, name: String, c: Commands, close: () -> Unit) {
    val own = frame.networks.firstOrNull { it.id == id }
    val inherited = frame.network?.takeIf { it.id == id }
    var connect by remember { mutableStateOf(own?.connect ?: inherited?.connect ?: "") }
    var preset by remember { mutableStateOf(own?.preset ?: inherited?.preset) }
    var server by remember { mutableStateOf(own?.server ?: inherited?.server) }
    var picking by remember { mutableStateOf(false) }
    fun save() = c("set_network", "id" to id, "connect" to connect, "preset" to preset, "server" to server)
    BlissSheet(close) {
        Column(Modifier.padding(horizontal = 20.dp).padding(top = 6.dp, bottom = 10.dp)) {
            Text(name, style = T.sheet, maxLines = 1)
            Text(if (id == "wifi") "для любого Wi-Fi, у которого нет своей настройки" else "когда телефон переходит в эту сеть", style = T.small)
        }
        for ((key, label) in listOf("on" to "Включать Bliss", "off" to "Выключать Bliss", "" to "Не включать и не выключать")) {
            MenuRow(if (connect == key) Icons.Check else Icons.Circle,
                label, if (connect == key) C.Accent else C.N300) { connect = key; save() }
        }
        if (frame.servers.isNotEmpty()) {
            val serverName = when (server) {
                null -> "не менять"
                "auto" -> "автовыбор"
                else -> frame.servers.firstOrNull { it.key == server }?.name ?: "удалён — выберите другой"
            }
            Row(
                Modifier.padding(horizontal = 8.dp, vertical = 4.dp).fillMaxWidth().heightIn(min = 56.dp)
                    .clip(RoundedCornerShape(14.dp)).clickable { picking = !picking }.padding(horizontal = 12.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Column(Modifier.weight(1f)) {
                    Text("Сервер", style = T.body)
                    Text(serverName, style = T.small.copy(color = if (server != null) C.Accent else C.N400), maxLines = 1)
                }
                Ico(if (picking) Icons.Up else Icons.Down, C.N500)
            }
            if (picking) {
                // Starred first, as in the list; the rest keep their order.
                val choices = buildList {
                    add(null to "Не менять")
                    if (frame.servers.size > 1) add("auto" to "Автовыбор")
                    for (s in frame.servers.sortedByDescending { it.favorite }) add(s.key to (if (s.favorite) "★ " else "") + s.name)
                }
                androidx.compose.foundation.lazy.LazyColumn(Modifier.heightIn(max = 260.dp).scrollsInSheet()) {
                    items(choices.size) { i ->
                        val (key, label) = choices[i]
                        MenuRow(if (server == key) Icons.Check else Icons.Circle, label, if (server == key) C.Accent else C.N300) {
                            server = key; picking = false; save()
                        }
                    }
                }
            }
        }
        if (frame.presets.isNotEmpty()) {
            Text("Пресет", style = T.small.copy(color = C.N400), modifier = Modifier.padding(start = 20.dp, top = 12.dp, bottom = 8.dp))
            Row(Modifier.padding(horizontal = 16.dp).horizontalScroll(rememberScrollState()),
                horizontalArrangement = androidx.compose.foundation.layout.Arrangement.spacedBy(8.dp)) {
                Chip("Не менять", preset == null) { preset = null; save() }
                for (p in frame.presets) Chip(p, preset == p) { preset = p; save() }
            }
        }
        Text("Если Wi-Fi просит войти на своей странице — после входа.",
            style = T.tiny.copy(fontSize = 12.5.sp), modifier = Modifier.padding(start = 20.dp, end = 20.dp, top = 14.dp, bottom = 8.dp))
    }
}

@Composable
internal fun currentProtection(state: String): TunnelService.Protection? {
    var protection by remember { mutableStateOf<TunnelService.Protection?>(null) }
    val binder by TunnelService.binding.collectAsState()
    androidx.lifecycle.compose.LifecycleResumeEffect(binder, state) {
        protection = TunnelService.protection()
        onPauseOrDispose { protection = null }
    }
    return protection
}

internal fun openVpnSettings(context: android.content.Context) {
    try {
        context.startActivity(Intent(AndroidSettings.ACTION_VPN_SETTINGS))
    } catch (_: android.content.ActivityNotFoundException) {
        context.startActivity(Intent(AndroidSettings.ACTION_SETTINGS))
    }
}
