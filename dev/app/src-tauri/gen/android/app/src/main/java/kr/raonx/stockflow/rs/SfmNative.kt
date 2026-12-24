package kr.raonx.stockflow.rs

import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import androidx.annotation.Keep
import androidx.core.app.NotificationChannelCompat
import androidx.core.app.NotificationCompat
import androidx.core.app.NotificationManagerCompat

/** 휴대폰 알림 + Rust 연결 (파이썬판 Notifier.java 와 같은 채널 · 모양). 화면 (Activity) 없이 서비스만 떠도 쓸 수 있다.
 *  Rust 쪽 짝은 src/android.rs - 이름 (클래스 · 함수) 을 바꾸면 그쪽도 같이 바꿀 것. */
@Keep
object SfmNative {
  const val CH_ALERT = "sfm_alert"      // 조건 알림 (소리 · 머리 위 알림)
  const val CH_WATCH = "sfm_watch"      // 백그라운드 감시 중 표시 (조용히)
  private var ctx: Context? = null
  private var seq = 100

  init { System.loadLibrary("sfm_rs_lib") }

  /** 알림 함수를 끼우고 감시 스레드를 켬 (여러 번 불러도 한 번만). root = 앱 자료 폴더 (Tauri app_data_dir 와 같은 곳) */
  @JvmStatic private external fun start(root: String)
  /** 백그라운드 감시가 켜져 있는가 - 켜져 있으면 화면을 닫아도 프로세스를 끝내지 않음 */
  @JvmStatic external fun watching(on: Boolean)
  /** 위 32 비트 = 지금부터 CPU 를 깨워 둘 초, 아래 32 비트 = 다음에 깨울 때까지 초 (0 = 깨울 일 없음) */
  @JvmStatic external fun plan(): Long

  fun init(c: Context) {
    val a = c.applicationContext
    ctx = a
    NotificationManagerCompat.from(a).createNotificationChannelsCompat(listOf(
      NotificationChannelCompat.Builder(CH_ALERT, NotificationManagerCompat.IMPORTANCE_HIGH).setName("조건 알림 · 예약 매매")
        .setDescription("가격 · 등락률 · 거래량 · 외인평단 · 타점 조건이 맞았을 때 (주문은 하지 않음)").build(),
      NotificationChannelCompat.Builder(CH_WATCH, NotificationManagerCompat.IMPORTANCE_LOW).setName("백그라운드 감시")
        .setDescription("앱을 내려도 조건을 확인하는 동안 표시").build()))
    start(a.dataDir.absolutePath)
  }

  fun openApp(c: Context): PendingIntent = PendingIntent.getActivity(c, 0,
    Intent(c, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_CLEAR_TOP),
    PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)

  /** Rust 감시 스레드가 부른다. 알림 권한이 없으면 false */
  @Keep @JvmStatic
  fun show(title: String, body: String): Boolean {
    val c = ctx ?: return false
    return try {
      if (!NotificationManagerCompat.from(c).areNotificationsEnabled()) return false
      val n = NotificationCompat.Builder(c, CH_ALERT)
        .setSmallIcon(R.drawable.ic_stat)
        .setContentTitle(title)
        .setContentText(body)
        .setStyle(NotificationCompat.BigTextStyle().bigText(body))
        .setPriority(NotificationCompat.PRIORITY_HIGH)
        .setDefaults(NotificationCompat.DEFAULT_ALL)
        .setContentIntent(openApp(c))
        .setAutoCancel(true)
        .build()
      (c.getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager).notify(synchronized(this) { seq++ }, n)
      true
    } catch (_: Exception) {
      false
    }
  }
}
