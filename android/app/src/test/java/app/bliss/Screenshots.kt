package app.bliss

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performClick
import com.github.takahirom.roborazzi.captureRoboImage
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import org.robolectric.RobolectricTestRunner

/**
 * The README's pictures of the phone, drawn by the app's own screens on a
 * made-up profile: no device, no engine, no real server. The servers are the
 * desktop screenshots' — public DNS addresses under city names — and the
 * traffic is invented.
 *
 * `gradle :app:testReleaseUnitTest --tests app.bliss.Screenshots` writes
 * them to `app/build/screenshots/`; README.md uses them from
 * `docs/screenshots/`. Ignored by every other run (`-Pscreenshots`).
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [35], qualifiers = "w393dp-h852dp-night-xxhdpi")
class Screenshots {
    @get:Rule
    val compose = createComposeRule()

    private val noop = Commands { _, _ -> }

    private fun server(name: String, address: String, kind: String, detail: String, ms: Int, favorite: Boolean = false) =
        ServerRow(
            key = name, name = name, kind = kind, detail = detail, address = address, group = null,
            ping = "ok", ms = ms, check = "ok", checkMs = ms * 2 + 70, favorite = favorite,
        )

    private val servers = listOf(
        server("🇳🇱 Амстердам", "1.1.1.1:443", "VLESS · REALITY", "xhttp · reality · chrome", 52, favorite = true),
        server("🇩🇪 Франкфурт", "8.8.8.8:443", "VLESS · REALITY", "raw · reality · vision", 88),
        server("🇫🇮 Хельсинки", "9.9.9.9:443", "Trojan · TLS", "ws · tls", 125),
        server("🇹🇷 Стамбул", "1.0.0.1:443", "VLESS · TLS", "grpc · tls", 51),
        server("🇰🇿 Алматы", "208.67.222.222:443", "Shadowsocks", "2022-blake3-aes-128-gcm", 72),
    )

    private val rules = listOf(
        RuleRow("Реклама и трекеры", "geosite:category-ads-all", "block", true, named = true),
        RuleRow("Локальная сеть", "10.0.0.0/8, 172.16.0.0/12, 192.168.0.0/16", "direct", true, named = true),
        RuleRow("Российские сайты", "geosite:category-ru, geoip:ru", "direct", true, named = true),
        RuleRow("QUIC — открывать по TCP", "UDP · порт 443", "block", true, named = true),
        RuleRow("Торренты напрямую", "qbittorrent, transmission", "direct", false, named = true),
    )

    /** A minute of made-up traffic, one sample a second, in bytes a second. */
    private val history = List(60) { i ->
        val wave = kotlin.math.sin(i / 6.0) * 0.5 + 0.5
        val burst = if (i in 38..46) 2_600_000.0 else 0.0
        (420_000 + wave * 900_000 + burst).toLong()
    }

    private val achievements = listOf(
        Achievement("gb1", "peek", "Первый гигабайт", "Гигабайт через Bliss.", 1_795_400_000, 1000, ""),
        Achievement("subscription", "bell", "Подписка", "Подписаться на список: серверы будут приходить сами.", 1_795_200_000, 1000, ""),
        Achievement("server", "heart", "Первый сервер", "Добавить сервер. С него всё и начинается.", 1_795_000_000, 1000, ""),
        Achievement("gb10", "headphones", "Десятка", "10 ГБ. Видео, музыка, обновления.", null, 420, "4,2 из 10 ГБ"),
        Achievement("day", "sleep", "Сутки", "24 часа подряд, ни разу не отключаясь.", null, 580, "13 из 24 ч"),
        Achievement("night", "moon_star", "Сова", "Подключиться между двумя и пятью ночи.", null, 0, ""),
    )

    private val frame = Frame(
        state = "on",
        since = System.currentTimeMillis() - (1 * 3600 + 23 * 60 + 47) * 1000L,
        current = 0,
        servers = servers,
        rules = rules,
        fallback = "proxy",
        presets = listOf("Дом", "Игры", "Работа"),
        preset = "Дом",
        numbers = Numbers(
            downRate = 1_840_000, upRate = 96_000, downTotal = 1_420_000_000, upTotal = 86_000_000,
            active = 23, opened = 412, latency = 52,
        ),
        history = history,
        engine = "xray 26.3.27",
        geo = GeoView(
            source = "loyalsoldier",
            sources = listOf(
                GeoSource("loyalsoldier", "Loyalsoldier", "категории v2fly с дополнениями · ~28 МБ"),
                GeoSource("runetfreedom", "Россия", "списки заблокированного в России · ~100 МБ"),
                GeoSource("v2fly", "v2fly", "исходные списки v2fly, самые лёгкие · ~25 МБ"),
            ),
            auto = true, ip = 19_800_000, site = 9_100_000,
            updated = System.currentTimeMillis() / 1000 - 2 * 86400,
        ),
        update = UpdateView(checked = System.currentTimeMillis() / 1000 - 3 * 3600),
        network = NetView("wifi:Дом", "Дом", "on", "Дом", own = true),
        achievements = achievements,
        connected = true,
    )

    @Composable
    private fun Screen(tab: Tab, content: @Composable () -> Unit) {
        BlissTheme {
            Column(Modifier.fillMaxSize().background(C.Bg)) {
                Box(Modifier.weight(1f)) { content() }
                NavBar(tab) {}
            }
        }
    }

    private fun shot(name: String) {
        compose.waitForIdle()
        compose.onRoot().captureRoboImage("build/screenshots/android-$name.png")
    }

    @Test
    fun home() {
        compose.setContent {
            Screen(Tab.Home) { Home(frame, heart = {}, openServer = {}, openTraffic = {}, c = noop, add = {}) }
        }
        shot("home")
    }

    @Test
    fun servers() {
        compose.setContent {
            Screen(Tab.Servers) { Servers(frame, c = noop, add = {}, menu = {}, group = {}) }
        }
        shot("servers")
    }

    @Test
    fun rules() {
        compose.setContent {
            Screen(Tab.Rules) { Rules(frame, c = noop, open = {}) }
        }
        compose.onNodeWithText("Список правил").performClick()
        shot("rules")
    }

    @Test
    fun achievements() {
        compose.setContent {
            Screen(Tab.Achievements) { Achievements(frame) }
        }
        shot("achievements")
    }

    @Test
    fun settings() {
        compose.setContent {
            Screen(Tab.Settings) { Settings(frame, c = noop, openTraffic = {}, openNetwork = { _, _ -> }) }
        }
        shot("settings")
    }
}
