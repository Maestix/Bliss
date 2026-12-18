package app.bliss

import android.app.PendingIntent
import android.appwidget.AppWidgetManager
import android.appwidget.AppWidgetProvider
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.net.VpnService
import android.widget.RemoteViews

/** Shares the service process, so updates need neither polling nor a second engine client. */
class BlissWidget : AppWidgetProvider() {
    override fun onUpdate(context: Context, manager: AppWidgetManager, ids: IntArray) {
        render(context, manager, ids)
    }

    companion object {
        private var state = "off"
        private var server: String? = null

        fun update(context: Context, next: String, name: String?) {
            if (next == state && name == server) return
            state = next
            server = name
            // A launcher failure must never interrupt VPN state handling.
            runCatching {
                val manager = AppWidgetManager.getInstance(context)
                render(context, manager, manager.getAppWidgetIds(ComponentName(context, BlissWidget::class.java)))
            }
        }

        private fun render(context: Context, manager: AppWidgetManager, ids: IntArray) {
            if (ids.isEmpty()) return
            val flags = PendingIntent.FLAG_IMMUTABLE
            val open = PendingIntent.getActivity(context, 0, Intent(context, MainActivity::class.java), flags)
            val service = Intent(context, TunnelService::class.java)
            val (label, action) = when {
                state == "on" || state == "busy" -> "Отключить" to PendingIntent.getService(
                    context, 1, service.setAction(TunnelService.DISCONNECT), flags)
                VpnService.prepare(context) != null -> "Открыть" to open
                else -> "Подключить" to PendingIntent.getForegroundService(
                    context, 2, service.setAction(TunnelService.CONNECT), flags)
            }
            val views = RemoteViews(context.packageName, R.layout.bliss_widget)
            views.setTextViewText(R.id.widget_status, when (state) {
                "on" -> server ?: "Подключено"
                "busy" -> "Подключение…"
                "failed" -> "Ошибка"
                else -> "Отключено"
            })
            views.setTextViewText(R.id.widget_action, label)
            views.setOnClickPendingIntent(R.id.widget_panel, open)
            views.setOnClickPendingIntent(R.id.widget_action, action)
            manager.updateAppWidget(ids, views)
        }
    }
}
