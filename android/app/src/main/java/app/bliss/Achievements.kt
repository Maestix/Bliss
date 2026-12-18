package app.bliss

import android.annotation.SuppressLint
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.rememberScrollState
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalHapticFeedback
import kotlin.math.cos
import kotlin.math.sin
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ColorFilter
import androidx.compose.ui.graphics.ColorMatrix
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

/**
 * One achievement (crates/app/src/achievements.rs, `Item`): `picture` names
 * `R.drawable.ach_<picture>`, `got` is when it opened (seconds), `permille`
 * how far along, and `progress` says so in words.
 */
data class Achievement(
    val id: String, val picture: String, val title: String, val text: String,
    val got: Long?, val permille: Int, val progress: String,
)

/** Grey and dim, for one that has not opened yet. */
private val closed = ColorFilter.colorMatrix(ColorMatrix().apply { setToSaturation(0f) })

internal enum class AchievementTab(val label: String) {
    All("Все"), Open("Полученные"), Closed("Не полученные");

    fun matches(a: Achievement) = this == All || (this == Open) == (a.got != null)
}

@Composable
fun Achievements(frame: Frame) {
    val entries = frame.achievements
    val opened = entries.count { it.got != null }
    var tab by rememberSaveable { mutableStateOf(AchievementTab.All) }
    val visible = entries.filter(tab::matches)
    Column(Modifier.fillMaxSize().statusBarsPadding().padding(horizontal = 16.dp)) {
        Row(Modifier.padding(top = 8.dp, bottom = 8.dp), verticalAlignment = Alignment.CenterVertically) {
            Text("Ачивки", style = T.title, modifier = Modifier.weight(1f))
            Text("$opened из ${entries.size}", style = T.body.copy(color = C.Accent))
        }
        Box(Modifier.fillMaxWidth().height(6.dp).clip(S.pill).background(C.Hair)) {
            Box(Modifier.fillMaxHeight().fillMaxWidth(opened.toFloat() / entries.size.coerceAtLeast(1)).background(C.Accent))
        }
        Row(Modifier.padding(vertical = 12.dp).horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            for (choice in AchievementTab.entries) Chip(choice.label, tab == choice) { tab = choice }
        }
        if (visible.isEmpty() && entries.isNotEmpty()) {
            Text(if (tab == AchievementTab.Open) "Пока нет полученных ачивок" else "Все ачивки получены!", style = T.body)
        }
        androidx.compose.runtime.key(tab) {
            LazyColumn(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                items(visible, key = { it.id }) { AchievementCard(it) }
                item { Spacer(Modifier.height(12.dp)) }
            }
        }
    }
}

// Compare earned IDs instead of reacting to a replayed toast on launch.
internal fun justEarned(previous: Set<String>?, current: Set<String>) =
    previous != null && current.any { it !in previous }

@Composable
fun AchievementStars(frame: Frame) {
    val earned = remember(frame.achievements) {
        frame.achievements.filter { it.got != null }.map { it.id }.toSet()
    }
    var previous by remember { mutableStateOf<Set<String>?>(null) }
    val phase = remember { Animatable(1f) }
    val haptic = LocalHapticFeedback.current
    LaunchedEffect(frame.connected, frame.achievements.isNotEmpty(), earned) {
        if (!frame.connected || frame.achievements.isEmpty()) {
            previous = null
            phase.snapTo(1f)
            return@LaunchedEffect
        }
        val fresh = justEarned(previous, earned)
        previous = earned
        if (fresh) {
            haptic.performHapticFeedback(HapticFeedbackType.LongPress)
            phase.snapTo(0f)
            phase.animateTo(1f, tween(1250, easing = LinearEasing))
        }
    }
    val colors = listOf(C.Accent, C.Violet300, Color(0xFFFFDF91))
    Canvas(Modifier.fillMaxSize()) {
        val t = phase.value
        if (t >= 1f) return@Canvas
        val origin = Offset(size.width / 2, size.height - 120.dp.toPx())
        val path = Path()
        repeat(21) { i ->
            val angle = Math.PI * (0.1 + 0.8 * i / 20)
            val distance = (140 + (i * 71 % 180)).dp.toPx() * (2 - t) * t
            val x = origin.x + cos(angle).toFloat() * distance
            val y = origin.y - sin(angle).toFloat() * distance + 115.dp.toPx() * t * t
            val r = (5 + i % 6).dp.toPx() * (1 - t * t)
            path.reset()
            repeat(8) { j ->
                val a = j * Math.PI / 4 + t * 3
                val length = if (j % 2 == 0) r else r * 0.34f
                val px = x + cos(a).toFloat() * length
                val py = y + sin(a).toFloat() * length
                if (j == 0) path.moveTo(px, py) else path.lineTo(px, py)
            }
            path.close()
            drawPath(path, colors[i % colors.size], alpha = 1 - t * t)
        }
    }
}

@SuppressLint("DiscouragedApi")
@Composable
private fun AchievementCard(a: Achievement) {
    val context = LocalContext.current
    val picture = context.resources.getIdentifier("ach_${a.picture}", "drawable", context.packageName)
    val open = a.got != null
    Row(Modifier.fillMaxWidth().card().padding(12.dp), verticalAlignment = Alignment.CenterVertically) {
        Box(Modifier.size(76.dp), contentAlignment = Alignment.Center) {
            if (picture != 0) {
                Image(
                    painterResource(picture), null, Modifier.fillMaxSize().alpha(if (open) 1f else 0.4f),
                    colorFilter = if (open) null else closed,
                )
            }
        }
        Spacer(Modifier.size(12.dp))
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(3.dp)) {
            Text(a.title, style = T.body.copy(fontWeight = FontWeight.Bold, color = if (open) C.Text else C.N400))
            Text(a.text, style = T.tiny.copy(fontSize = 12.5.sp))
            when {
                a.got != null -> Text(day(a.got), style = T.tiny.copy(color = C.Accent300))
                a.progress.isNotEmpty() -> {
                    Box(
                        Modifier.padding(top = 4.dp).fillMaxWidth().height(4.dp).clip(RoundedCornerShape(2.dp))
                            .background(Color(0x14EFE8F5)),
                    ) {
                        Box(Modifier.fillMaxHeight().fillMaxWidth(a.permille / 1000f).clip(RoundedCornerShape(2.dp)).background(C.Accent))
                    }
                    Text(a.progress, style = T.tiny)
                }
            }
        }
    }
}

private fun day(seconds: Long): String =
    SimpleDateFormat("dd.MM.yyyy", Locale.forLanguageTag("ru")).format(Date(seconds * 1000))
