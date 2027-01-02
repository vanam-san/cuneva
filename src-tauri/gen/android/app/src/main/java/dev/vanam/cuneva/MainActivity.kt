package dev.vanam.cuneva

import android.content.res.Configuration
import android.os.Bundle
import android.webkit.JavascriptInterface
import android.webkit.WebView
import androidx.activity.enableEdgeToEdge
import androidx.core.view.WindowCompat

class MainActivity : TauriActivity() {
  /** Whether the app shows its dark theme; null until the interface has reported it. */
  private var darkApp: Boolean? = null

  override fun onCreate(savedInstanceState: Bundle?) {
    enableEdgeToEdge()
    super.onCreate(savedInstanceState)
  }

  override fun onWebViewCreate(webView: WebView) {
    super.onWebViewCreate(webView)
    webView.addJavascriptInterface(SystemBars(), "CunevaSystemBars")
  }

  override fun onConfigurationChanged(newConfig: Configuration) {
    super.onConfigurationChanged(newConfig)
    applySystemBars()
  }

  /**
   * The app draws behind the status and navigation bars, and its theme can differ from the
   * phone's (Settings › Appearance). `enableEdgeToEdge` only looks at the phone's theme, once, so
   * the clock and notification icons could be white on a white page. The icons follow the app.
   */
  private fun applySystemBars() {
    val dark = darkApp ?: return
    WindowCompat.getInsetsController(window, window.decorView).apply {
      isAppearanceLightStatusBars = !dark
      isAppearanceLightNavigationBars = !dark
    }
  }

  /** Called by the interface (src/services/systemBars.ts) on a WebView thread. */
  private inner class SystemBars {
    @JavascriptInterface
    fun setDark(dark: Boolean) {
      runOnUiThread {
        darkApp = dark
        applySystemBars()
      }
    }
  }
}
