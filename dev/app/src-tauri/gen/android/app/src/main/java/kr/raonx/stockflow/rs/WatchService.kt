package kr.raonx.stockflow.rs

import android.app.AlarmManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.os.Build
import android.os.IBinder
import android.os.PowerManager
import android.os.SystemClock
import android.util.Log
import androidx.core.app.NotificationCompat
import androidx.core.app.ServiceCompat
import androidx.core.content.ContextCompat

/**
 * 백그라운드 감시: 앱을 내리거나 최근 앱에서 밀어 닫아도 프로세스가 살아 있게 하는 포그라운드 서비스 (파이썬판 WatchService.java 와 같은 일).
 * 실제 확인은 같은 프로세스의 Rust 감시 스레드 (alert.rs) 가 한다. 시스템이 프로세스를 껐다 다시 켜면 화면 없이 이 서비스만 뜨므로 여기서도 Rust 를 켠다.
 * 화면이 꺼지면 CPU 가 자서 30 초 확인이 멈춘다 → 장중에는 깨워 두고 (WakeLock), 그 밖은 알람으로 잠깐씩 깨운다. 시간표는 Rust alert::watch_plan.
 */
class WatchService : Service() {
  private var lock: PowerManager.WakeLock? = null

  override fun onCreate() {
    super.onCreate()
    SfmNative.init(this)
    SfmNative.watching(true)
    lock = (getSystemService(Context.POWER_SERVICE) as PowerManager)
      .newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "StockFlowMonitorRS:watch").apply { setReferenceCounted(false) }
  }

  override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
    val n = NotificationCompat.Builder(this, SfmNative.CH_WATCH)
      .setSmallIcon(R.drawable.ic_stat)
      .setContentTitle("StockFlow RS 알림 감시 중")
      .setContentText("장중 30 초마다 가격, 평일 08 ~ 22 시 30 분쯤마다 타점 확인")
      .setStyle(NotificationCompat.BigTextStyle().bigText(
        "장중 (평일 09:00 ~ 15:30) 30 초마다 가격, 평일 08 ~ 22 시 30 분쯤마다 타점을 확인합니다. 끄기: 앱 [알림] 화면."))
      .setContentIntent(SfmNative.openApp(this))
      .setPriority(NotificationCompat.PRIORITY_LOW)
      .setOngoing(true)
      .build()
    try {
      ServiceCompat.startForeground(this, 1, n,
        if (Build.VERSION.SDK_INT >= 34) ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE else 0)
    } catch (e: Exception) {
      Log.w(TAG, "startForeground: $e")            // 시스템이 막은 경우 - 앱을 다시 열면 MainActivity 가 다시 켬
      stopSelf()
      return START_NOT_STICKY
    }
    schedule()
    return START_STICKY
  }

  private fun schedule() {
    val p = SfmNative.plan()
    val hold = p ushr 32
    val next = p and 0xFFFFFFFFL
    Log.i(TAG, "plan hold=$hold next=$next")
    lock?.let { if (hold > 0) it.acquire(hold * 1000) else if (it.isHeld) it.release() }
    val am = getSystemService(Context.ALARM_SERVICE) as AlarmManager
    if (next > 0) am.setAndAllowWhileIdle(AlarmManager.ELAPSED_REALTIME_WAKEUP, SystemClock.elapsedRealtime() + next * 1000, tick())
    else am.cancel(tick())
  }

  private fun tick(): PendingIntent = PendingIntent.getService(this, 1, Intent(this, WatchService::class.java),
    PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)

  override fun onDestroy() {
    (getSystemService(Context.ALARM_SERVICE) as AlarmManager).cancel(tick())
    lock?.let { if (it.isHeld) it.release() }
    SfmNative.watching(false)
    super.onDestroy()
  }

  override fun onBind(intent: Intent?): IBinder? = null

  companion object {
    private const val TAG = "SFM"

    fun isOn(c: Context): Boolean = c.getSharedPreferences("sfm", Context.MODE_PRIVATE).getBoolean("bg", false)

    /** 켜기 · 끄기 (설정은 앱 저장소에 남아 다음에 켤 때도 그대로) */
    fun set(c: Context, on: Boolean) = c.getSharedPreferences("sfm", Context.MODE_PRIVATE).edit().putBoolean("bg", on).apply()

    /** 켜져 있으면 서비스를 띄움 (이미 떠 있으면 시간표만 다시 계산), 꺼져 있으면 내림 */
    fun apply(c: Context) {
      val i = Intent(c, WatchService::class.java)
      try {
        if (isOn(c)) ContextCompat.startForegroundService(c, i) else c.stopService(i)
      } catch (e: Exception) {
        Log.w(TAG, "WatchService: $e")
      }
    }
  }
}
