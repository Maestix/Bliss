package app.bliss

import android.annotation.SuppressLint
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

/** Every achievement, the opened ones first; counted on this phone alone. */
@Composable
fun Achievements(frame: Frame) {
    val items = frame.achievements
    val opened = items.count { it.got != null }
    LazyColumn(
        Modifier.fillMaxSize().statusBarsPadding().padding(horizontal = 16.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        item {
            Row(Modifier.padding(top = 8.dp, bottom = 2.dp), verticalAlignment = Alignment.Bottom) {
                Text("Ачивки", style = T.title)
                Spacer(Modifier.size(10.dp))
                Text("$opened из ${items.size}", style = T.tiny.copy(fontSize = 13.sp), modifier = Modifier.padding(bottom = 5.dp))
            }
        }
        items(items, key = { it.id }) { AchievementCard(it) }
        item { Spacer(Modifier.height(12.dp)) }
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
            Text(a.title, style = T.body.copy(fontWeight = FontWeight.Bold, color = if (open) C.Text else C.N600))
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
