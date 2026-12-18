package app.bliss

import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

/**
 * The desktop's look at touch size (docs/android-design.md): the colours come
 * from theme.css through the generated `Tokens`; the radii and the sizes are
 * the phone's own.
 */
enum class Palette(val label: String, val ground: Color, val card: Color, val accent: Color, val second: Color) {
    Bliss("Bliss", Tokens.BG, Tokens.SURFACE, Tokens.ACCENT, Tokens.ACCENT_2),
    Amoled("AMOLED", Color.Black, Color(0xFF101013), Color(0xFFFF99D2), Color(0xFFB69CFF)),
    Ocean("Океан", Color(0xFF081422), Color(0xFF11263B), Color(0xFF78D8FF), Color(0xFF9FABFF)),
    Mint("Мята", Color(0xFF081916), Color(0xFF102C27), Color(0xFF77EBBD), Color(0xFF78CDEB)),
}

object C {
    private val selected = androidx.compose.runtime.mutableStateOf(Palette.Bliss)
    val palette get() = selected.value

    fun restore(context: android.content.Context) {
        val name = context.getSharedPreferences("appearance", 0).getString("palette", null)
        selected.value = Palette.entries.find { it.name == name } ?: Palette.Bliss
    }

    fun select(context: android.content.Context, choice: Palette) {
        selected.value = choice
        context.getSharedPreferences("appearance", 0).edit().putString("palette", choice.name).apply()
    }

    private fun tone(original: Color, base: Color, target: Color, amount: Float) =
        if (palette == Palette.Bliss) original else androidx.compose.ui.graphics.lerp(base, target, amount)

    val Bg get() = palette.ground
    val Surface get() = palette.card
    val Text = Tokens.TEXT
    val Accent get() = palette.accent
    val Accent300 get() = tone(Tokens.ACCENT_300, Accent, Color.White, 0.25f)
    val Violet get() = palette.second
    val Violet300 get() = tone(Tokens.ACCENT_2_300, Violet, Color.White, 0.25f)
    val Good = Tokens.GOOD
    val Bad = Tokens.BAD
    val Vpn = Tokens.VPN
    val N200 = Tokens.NEUTRAL_200
    val N300 = Tokens.NEUTRAL_300
    val N400 = Tokens.NEUTRAL_400
    val N500 = Tokens.NEUTRAL_500
    val N600 = Tokens.NEUTRAL_600
    val N700 = Tokens.NEUTRAL_700

    // Mixes the desktop writes as rgba() in ui.rs and app.css.
    val Raised get() = tone(Color(0xFF251C31), Surface, Accent, 0.06f)
    val Sunk get() = tone(Color(0xFF120C1A), Bg, Color.Black, 0.22f)
    val Snack get() = tone(Color(0xFF2A2036), Surface, Accent, 0.1f)
    val BadText = Color(0xFFF2A7AD)
    val BlockText = Color(0xFFEC8A8D)
    val Hair = Color(0x1AEFE8F5)
    val Tint = Color(0x0AEFE8F5)
}

val Comfortaa = FontFamily(
    Font(R.font.comfortaa_semibold, FontWeight.SemiBold),
    Font(R.font.comfortaa_bold, FontWeight.Bold),
)

object T {
    val body = TextStyle(fontFamily = Comfortaa, fontWeight = FontWeight.SemiBold, fontSize = 15.sp, color = C.Text)
    val small = body.copy(fontSize = 13.sp, color = C.N500)
    val tiny = body.copy(fontSize = 12.sp, color = C.N500)
    val kicker = body.copy(fontSize = 11.5.sp, color = C.N500, letterSpacing = 1.1.sp)
    val title = body.copy(fontWeight = FontWeight.Bold, fontSize = 26.sp)
    val sheet = body.copy(fontWeight = FontWeight.Bold, fontSize = 20.sp)
    val card = body.copy(fontWeight = FontWeight.Bold, fontSize = 16.sp)
    val state = body.copy(fontWeight = FontWeight.Bold, fontSize = 30.sp)
}

object S {
    val card = RoundedCornerShape(20.dp)
    val tile = RoundedCornerShape(14.dp)
    val pill = RoundedCornerShape(50)
    val sheet = RoundedCornerShape(topStart = 28.dp, topEnd = 28.dp)
}

/** Colour by action, as the desktop's pills: pink proxy, mint direct, red block, blue VPN. */
fun actionColor(action: String): Color = when (action) {
    "direct" -> C.Good
    "block" -> C.BlockText
    "vpn" -> C.Vpn
    else -> C.Accent
}

fun actionWord(action: String): String = when (action) {
    "direct" -> "напрямую"
    "block" -> "блок"
    "vpn" -> "VPN"
    else -> "прокси"
}

@Composable
fun BlissTheme(content: @Composable () -> Unit) {
    MaterialTheme(
        colorScheme = darkColorScheme(
            background = C.Bg, surface = C.Surface, primary = C.Accent, onSurface = C.Text,
            onBackground = C.Text, surfaceContainerLow = C.Surface,
        ),
        content = content,
    )
}
