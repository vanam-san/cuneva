package dev.vanam.cuneva

import android.app.AlarmManager
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.util.Log
import java.io.File
import org.json.JSONObject

/**
 * Sets Cuneva's schedule alerts again after the phone restarts, without the app being opened
 * (Phase 8). The notification plugin's own restore (2.8.1) saves nothing usable.
 *
 * The app saves the alerts it set in `alerts-plan.json` in its private data folder
 * (`alerts_save_plan`, src-tauri/src/services/alert_plan.rs). Each future alert gets an inexact
 * alarm that is allowed while the phone is idle (no exact-alarm permission). The alarm carries
 * the plan's generation; [AlertReceiver] shows the alert only while that is still the saved
 * generation, so once the app is opened and sets its alerts again, these alarms do nothing.
 */
class BootReceiver : BroadcastReceiver() {
  override fun onReceive(context: Context, intent: Intent) {
    if (intent.action != Intent.ACTION_BOOT_COMPLETED) return
    val plan = AlertPlan.read(context) ?: return
    val alarms = context.getSystemService(AlarmManager::class.java) ?: return
    val now = System.currentTimeMillis()
    var set = 0
    for (alert in plan.alerts) {
      if (alert.at <= now) continue
      val fire = Intent(context, AlertReceiver::class.java)
        .putExtra(AlertReceiver.EXTRA_ID, alert.id)
        .putExtra(AlertReceiver.EXTRA_GENERATION, plan.generation)
      val pending = PendingIntent.getBroadcast(
        context,
        alert.id,
        fire,
        PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
      )
      alarms.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, alert.at, pending)
      set++
    }
    Log.i(TAG, "restored $set alerts after restart (generation ${plan.generation})")
  }

  companion object {
    const val TAG = "CunevaAlerts"
  }
}

/** The saved plan; see src-tauri/src/services/alert_plan.rs for the format. */
data class AlertPlan(val generation: Long, val alerts: List<Alert>) {
  data class Alert(val id: Int, val channelId: String, val at: Long, val title: String, val body: String)

  companion object {
    const val FILE_NAME = "alerts-plan.json"

    /** Tauri's app data folder on Android is the package's data folder. */
    fun read(context: Context): AlertPlan? {
      val file = File(context.dataDir, FILE_NAME)
      if (!file.isFile) return null
      return try {
        val json = JSONObject(file.readText())
        if (json.optInt("version") != 1) return null
        val list = json.getJSONArray("alerts")
        AlertPlan(
          json.getLong("generation"),
          (0 until list.length()).map { i ->
            val a = list.getJSONObject(i)
            Alert(a.getInt("id"), a.getString("channelId"), a.getLong("at"), a.getString("title"), a.getString("body"))
          },
        )
      } catch (e: Exception) {
        Log.w(BootReceiver.TAG, "alert plan unreadable: ${e.message}")
        null
      }
    }
  }
}
