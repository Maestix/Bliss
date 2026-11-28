package app.bliss

import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.content.pm.PackageInstaller
import android.net.Uri
import android.os.Build
import android.provider.Settings as AndroidSettings
import android.widget.Toast
import java.io.File

/**
 * A new bliss, handed to Android's installer. The engine has fetched the APK
 * from the release and checked it against the release's SHA256SUMS.txt
 * (crates/app/src/updates.rs); it lies in the app's own folder, which no
 * other app can write. It goes into a PackageInstaller session rather than
 * through a file link, so no FileProvider is needed; Android asks the person
 * to confirm, as it always does for an app not from a store, and installs it
 * over this one — the release's APK is signed with the same key
 * (AGENTS.md §2), so everything bliss keeps stays.
 *
 * Installing ends bliss's processes, the tunnel's too: the VPN is off until
 * bliss is opened again, or Android's «Постоянный VPN» brings it back.
 */
object Installer {
    /** What the installer's answers come back to MainActivity as. */
    const val STATUS = "app.bliss.INSTALL_STATUS"

    /**
     * Whether bliss may ask to install apps at all: Android wants the
     * person's leave once, in its settings («Установка неизвестных приложений»).
     */
    fun allowed(context: Context): Boolean = context.packageManager.canRequestPackageInstalls()

    /** Android's page where that leave is given, for bliss alone. */
    fun askLeave(context: Context) {
        context.startActivity(
            Intent(AndroidSettings.ACTION_MANAGE_UNKNOWN_APP_SOURCES, Uri.parse("package:${context.packageName}"))
                .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK),
        )
    }

    /** Write the APK at `path` into a session and commit it; Android's answer comes to MainActivity. */
    fun install(context: Context, path: String) {
        val apk = File(path)
        if (!apk.isFile || !apk.canonicalPath.startsWith(context.filesDir.canonicalPath)) {
            Toast.makeText(context, "Файла обновления нет — скачайте его снова", Toast.LENGTH_LONG).show()
            return
        }
        try {
            val installer = context.packageManager.packageInstaller
            val params = PackageInstaller.SessionParams(PackageInstaller.SessionParams.MODE_FULL_INSTALL)
            params.setAppPackageName(context.packageName)
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
                params.setRequireUserAction(PackageInstaller.SessionParams.USER_ACTION_REQUIRED)
            }
            val id = installer.createSession(params)
            installer.openSession(id).use { session ->
                session.openWrite("bliss.apk", 0, apk.length()).use { out ->
                    apk.inputStream().use { it.copyTo(out) }
                    session.fsync(out)
                }
                val status = Intent(context, MainActivity::class.java).setAction(STATUS)
                    .addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP)
                // Mutable: the installer writes its answer into the extras.
                val flags = PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_MUTABLE
                session.commit(PendingIntent.getActivity(context, id, status, flags).intentSender)
            }
        } catch (e: Exception) {
            Toast.makeText(context, "Не удалось начать установку: ${e.message}", Toast.LENGTH_LONG).show()
        }
    }

    /**
     * The installer's answer, arriving at MainActivity: its confirmation
     * screen to show, or how it ended. True when `intent` was one.
     */
    fun answered(context: Context, intent: Intent?): Boolean {
        if (intent?.action != STATUS) return false
        when (intent.getIntExtra(PackageInstaller.EXTRA_STATUS, PackageInstaller.STATUS_FAILURE)) {
            PackageInstaller.STATUS_PENDING_USER_ACTION -> {
                val confirm = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                    intent.getParcelableExtra(Intent.EXTRA_INTENT, Intent::class.java)
                } else {
                    @Suppress("DEPRECATION") intent.getParcelableExtra(Intent.EXTRA_INTENT)
                }
                confirm?.let { context.startActivity(it.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) }
            }
            PackageInstaller.STATUS_SUCCESS -> {}
            PackageInstaller.STATUS_FAILURE_ABORTED -> {}
            else -> {
                val why = intent.getStringExtra(PackageInstaller.EXTRA_STATUS_MESSAGE) ?: "неизвестная ошибка"
                Toast.makeText(context, "Обновление не встало: $why", Toast.LENGTH_LONG).show()
            }
        }
        return true
    }
}
