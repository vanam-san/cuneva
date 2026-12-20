package dev.vanam.cuneva

import android.Manifest
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
import android.util.Log
import androidx.core.app.NotificationCompat
import androidx.core.app.NotificationManagerCompat
import androidx.core.content.ContextCompat

/**
 * Shows one schedule alert that [BootReceiver] set again after a restart. It reads the text
 * from the saved plan when it goes off and shows nothing if the app has saved a newer plan
 * since (the app then set its own alarms through the notification plugin). It uses the same
 * notification id and private channel as the app, so it never shows names or amounts unless
 * the user chose "Show details" (D20).
 */
class AlertReceiver : BroadcastReceiver() {
  override fun onReceive(context: Context, intent: Intent) {
    val id = intent.getIntExtra(EXTRA_ID, -1)
    val generation = intent.getLongExtra(EXTRA_GENERATION, -1)
    val plan = AlertPlan.read(context) ?: return
    if (plan.generation != generation) return
    val alert = plan.alerts.firstOrNull { it.id == id } ?: return
    val manager = NotificationManagerCompat.from(context)
    if (!manager.areNotificationsEnabled()) return
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU &&
      ContextCompat.checkSelfPermission(context, Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED
    ) {
      return
    }

    val open = context.packageManager.getLaunchIntentForPackage(context.packageName)
    val tap = open?.let {
      PendingIntent.getActivity(context, id, it, PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
    }
    val notification = NotificationCompat.Builder(context, alert.channelId)
      .setSmallIcon(context.applicationInfo.icon)
      .setContentTitle(alert.title)
      .setContentText(alert.body)
      .setVisibility(NotificationCompat.VISIBILITY_PRIVATE)
      .setAutoCancel(true)
      .apply { if (tap != null) setContentIntent(tap) }
      .build()
    try {
      manager.notify(id, notification)
    } catch (e: SecurityException) {
      Log.w(BootReceiver.TAG, "alert not shown: ${e.message}")
    }
  }

  companion object {
    const val EXTRA_ID = "dev.vanam.cuneva.alert.ID"
    const val EXTRA_GENERATION = "dev.vanam.cuneva.alert.GENERATION"
  }
}
