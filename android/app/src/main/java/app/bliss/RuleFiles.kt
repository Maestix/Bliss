package app.bliss

import android.widget.Toast
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject

private const val LIMIT = 2 * 1024 * 1024

// Export just the rule editor's fields. No profile, server keys or subscriptions.
internal fun ruleDocument(rules: List<RuleRow>): ByteArray {
    val rows = JSONArray()
    for (r in rules) rows.put(JSONObject()
        .put("name", if (r.named) r.name else "").put("enabled", r.enabled)
        .put("action", r.action).put("text", r.text))
    return JSONObject().put("format", "bliss-rules-1").put("rules", rows).toString(2).toByteArray()
}

internal fun readRules(data: ByteArray): JSONArray {
    require(data.size <= LIMIT)
    val doc = JSONObject(data.decodeToString(throwOnInvalidSequence = true))
    require(doc.getString("format") == "bliss-rules-1")
    val rows = doc.getJSONArray("rules")
    require(rows.length() in 1..1000)
    val clean = JSONArray()
    for (i in 0 until rows.length()) {
        val r = rows.getJSONObject(i)
        require(r.get("enabled") is Boolean && r.get("name") is String && r.get("text") is String)
        require(r.getString("text").isNotBlank() && r.getString("action") in listOf("direct", "proxy", "block"))
        clean.put(JSONObject().put("name", r.getString("name")).put("action", r.getString("action"))
            .put("text", r.getString("text")).put("enabled", r.getBoolean("enabled")))
    }
    return clean
}

@Composable
internal fun RuleFiles(rules: List<RuleRow>, c: Commands) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var preview by remember { mutableStateOf<JSONArray?>(null) }
    fun notify(text: String) = Toast.makeText(context, text, Toast.LENGTH_LONG).show()
    val save = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("application/json")) { uri ->
        if (uri != null) scope.launch {
            val ok = withContext(Dispatchers.IO) {
                runCatching {
                    val bytes = ruleDocument(rules)
                    require(bytes.size <= LIMIT && rules.size in 1..1000)
                    checkNotNull(context.contentResolver.openOutputStream(uri, "wt")).use { it.write(bytes) }
                }.isSuccess
            }
            notify(if (ok) "Правила экспортированы" else "Не удалось сохранить правила (до 1000 правил и 2 МБ)")
        }
    }
    val load = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri != null) scope.launch {
            preview = withContext(Dispatchers.IO) {
                runCatching {
                    checkNotNull(context.contentResolver.openInputStream(uri)).use { input ->
                        val bytes = java.io.ByteArrayOutputStream()
                        val buffer = ByteArray(8192)
                        while (true) {
                            val n = input.read(buffer)
                            if (n < 0) break
                            require(bytes.size() + n <= LIMIT)
                            bytes.write(buffer, 0, n)
                        }
                        readRules(bytes.toByteArray())
                    }
                }.getOrNull()
            }
            if (preview == null) notify("Нужен JSON Bliss с 1–1000 правилами, до 2 МБ")
        }
    }
    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        Chip("Импорт", false) { load.launch(arrayOf("*/*")) }
        if (rules.isNotEmpty()) Chip("Экспорт", false) { save.launch("bliss-rules.json") }
    }
    preview?.let { rows ->
        AlertDialog(
            onDismissRequest = { preview = null },
            title = { Text("Импорт правил · ${rows.length()}") },
            text = {
                Column {
                    Text("Новые правила попадут в конец списка. Совпадения пропустим. Включённые правила начнут действовать сразу.", style = T.small)
                    LazyColumn(Modifier.heightIn(max = 310.dp)) {
                        items(rows.length()) { i ->
                            val rule = rows.getJSONObject(i)
                            val action = rule.getString("action")
                            Column(Modifier.padding(vertical = 6.dp)) {
                                Text(rule.getString("name").ifBlank { "№${i + 1}" }, style = T.body)
                                Text(actionWord(action) + if (rule.getBoolean("enabled")) "" else " · выключено",
                                    style = T.small.copy(color = actionColor(action)))
                                Text(rule.getString("text"), style = T.tiny)
                            }
                        }
                    }
                }
            },
            confirmButton = { TextButton(onClick = { c("import_rules", "rules" to rows); preview = null }) { Text("Добавить") } },
            dismissButton = { TextButton(onClick = { preview = null }) { Text("Отмена") } },
        )
    }
}
