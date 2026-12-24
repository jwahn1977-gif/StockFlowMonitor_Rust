package kr.raonx.stockflow.rs

import android.Manifest
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.content.pm.ActivityInfo
import android.content.pm.PackageManager
import android.graphics.Color
import android.os.Build
import android.os.Bundle
import android.view.View
import android.view.WindowInsets
import android.webkit.JavascriptInterface
import android.webkit.WebView
import androidx.activity.SystemBarStyle
import androidx.activity.enableEdgeToEdge

class MainActivity : TauriActivity() {
  override fun onCreate(savedInstanceState: Bundle?) {
    // 상태 표시줄 · 아래 탐색 막대: 화면 바탕색 (#0F172A) 위에 밝은 아이콘 (파이썬판 테마와 같은 모양)
    enableEdgeToEdge(SystemBarStyle.dark(Color.TRANSPARENT), SystemBarStyle.dark(Color.TRANSPARENT))
    super.onCreate(savedInstanceState)
    // targetSdk 35 이상은 화면을 상태 표시줄 · 아래 탐색 막대 밑까지 그린다 → 맨 윗줄 메뉴 (☰ · 탭 줄) 가 시계 · 배터리 줄에 가려 안 보이고 눌리지 않음.
    // 파이썬판 MainActivity.java 와 같은 방법: 화면 (WebView) 을 담는 바깥 틀에 상태 표시줄 · 노치 · 탐색 막대 · 자판 높이만큼 여백을 준다.
    val box = findViewById<View>(android.R.id.content)
    box.setBackgroundColor(0xFF0F172A.toInt())
    box.setOnApplyWindowInsetsListener { v, ins ->
      if (Build.VERSION.SDK_INT >= 30) {
        val i = ins.getInsets(WindowInsets.Type.systemBars() or WindowInsets.Type.displayCutout() or WindowInsets.Type.ime())
        v.setPadding(i.left, i.top, i.right, i.bottom)
      } else {
        @Suppress("DEPRECATION")
        v.setPadding(ins.systemWindowInsetLeft, ins.systemWindowInsetTop, ins.systemWindowInsetRight, ins.systemWindowInsetBottom)
      }
      // 여백으로 쓴 인셋은 소비 - 안쪽 WebView 가 한 번 더 여백을 두지 않게 (2026-12-13 검토 R12)
      if (Build.VERSION.SDK_INT >= 30) WindowInsets.CONSUMED else ins
    }
    box.requestApplyInsets()                                  // 여백을 바로 다시 계산
    SfmNative.init(this)                                      // 휴대폰 알림 (조건이 맞으면 Rust 가 SfmNative.show 를 부름)
    askNotify()
    WatchService.apply(this)                                  // 켜 둔 백그라운드 감시를 다시 띄움
  }

  // 앱을 내릴 때 시간표를 다시 계산 (화면에서 조건을 더하거나 지웠을 수 있음)
  override fun onPause() {
    super.onPause()
    if (WatchService.isOn(this)) WatchService.apply(this)
  }

  private fun askNotify() {
    if (Build.VERSION.SDK_INT >= 33 && checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED)
      requestPermissions(arrayOf(Manifest.permission.POST_NOTIFICATIONS), 7)
  }

  // 화면이 부르는 휴대폰 기능 - 파이썬판 MainActivity.java 의 Bridge 와 같은 이름 (window.SFMA)
  override fun onWebViewCreate(webView: WebView) {
    super.onWebViewCreate(webView)
    webView.addJavascriptInterface(Bridge(), "SFMA")
  }

  inner class Bridge {
    /** 휴대폰 백그라운드 감시 (앱을 내려도 도는 알림 감시 서비스, WatchService) */
    @JavascriptInterface
    fun bgState(): Boolean = WatchService.isOn(this@MainActivity)

    @JavascriptInterface
    fun bgToggle(): Boolean {
      val on = !bgState()
      WatchService.set(this@MainActivity, on)
      runOnUiThread {
        if (on) askNotify()
        WatchService.apply(this@MainActivity)
      }
      return on
    }

    /** 표 CSV 를 다운로드 폴더 (Download/StockFlowMonitor) 에 저장, 저장한 위치 글 (못 하면 "") - 안드로이드 10 이상 (권한 필요 없음). 파이썬판 MainActivity.java 와 같음 */
    @JavascriptInterface
    fun saveCsv(name: String, text: String): String {
      if (Build.VERSION.SDK_INT < 29) return ""
      val fn = name.replace(Regex("[\\\\/:*?\"<>|\\s]+"), "_") + ".csv"
      val dir = "Download/StockFlowMonitor"
      val v = android.content.ContentValues().apply {
        put(android.provider.MediaStore.MediaColumns.DISPLAY_NAME, fn)
        put(android.provider.MediaStore.MediaColumns.MIME_TYPE, "text/csv")
        put(android.provider.MediaStore.MediaColumns.RELATIVE_PATH, dir)
      }
      var u: android.net.Uri? = null
      return try {
        u = contentResolver.insert(android.provider.MediaStore.Downloads.EXTERNAL_CONTENT_URI, v) ?: return ""
        contentResolver.openOutputStream(u)!!.use { it.write(("\uFEFF" + text).toByteArray(Charsets.UTF_8)) }
        "$dir/$fn"
      } catch (_: Exception) {
        try { u?.let { contentResolver.delete(it, null, null) } } catch (_: Exception) { }
        ""
      }
    }

    /** 뉴스 원문 등 앱 밖 주소 (http · https) 를 휴대폰 브라우저로 엶 (2026-12-12 검토 R2: 앱 WebView 가 네이버 페이지로 바뀌던 것).
     *  화면 (index.html) 이 바깥 링크를 누를 때 부른다. 파이썬판은 MainActivity.java 의 shouldOverrideUrlLoading 이 같은 일을 함 */
    @JavascriptInterface
    fun openUrl(url: String): Boolean {
      val u = android.net.Uri.parse(url)
      if (u.scheme != "http" && u.scheme != "https") return false
      runOnUiThread {
        try { startActivity(Intent(Intent.ACTION_VIEW, u).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) } catch (_: Exception) { }
      }
      return true
    }

    /** 차트 [⛶ 전체 화면]: on = 가로 모드 (센서 따라 좌우), off = 원래대로 (기기 설정 따름) */
    @JavascriptInterface
    fun setLandscape(on: Boolean) {
      runOnUiThread {
        requestedOrientation = if (on) ActivityInfo.SCREEN_ORIENTATION_SENSOR_LANDSCAPE else ActivityInfo.SCREEN_ORIENTATION_UNSPECIFIED
      }
    }

    /** 주문 계산 칸 [증권사 앱 열기]: 종목 코드 · 수량 · 가격 글을 클립보드에 넣음 */
    @JavascriptInterface
    fun copyText(text: String) {
      runOnUiThread {
        val cm = getSystemService(Context.CLIPBOARD_SERVICE) as? ClipboardManager
        cm?.setPrimaryClip(ClipData.newPlainText("StockFlowMonitor", text))
      }
    }

    /** 쉼표로 이은 패키지 가운데 설치된 첫 앱을 엶. 연 패키지 이름, 없으면 "" (매니페스트 queries 에 적은 패키지만 보임).
     *  주문은 사용자가 그 증권사 앱에서 직접 한다. */
    @JavascriptInterface
    fun openApp(pkgs: String): String {
      for (pk in pkgs.split(",")) {
        val p = pk.trim()
        val go = packageManager.getLaunchIntentForPackage(p) ?: continue
        go.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        runOnUiThread { startActivity(go) }
        return p
      }
      return ""
    }
  }
}
