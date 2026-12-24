//! StockFlowMonitor RS (Rust 판) - 파이썬판의 화면을 그대로 쓰고, 화면이 부르는 기능을 Rust 로 옮겼다.
//! 실제 주문 기능은 없다 (조건이 맞으면 알림만). 키 · 계좌 기록은 이 PC 설정 · 앱 전용 저장소에만 둔다.
pub mod alert;
#[cfg(target_os = "android")]
pub mod android;
pub mod brief;
pub mod calls;
pub mod engine;
pub mod fin;
pub mod live;
pub mod market;
pub mod net;
pub mod news;
pub mod portfolio;
pub mod power;
pub mod py;
pub mod screen;
pub mod store;
pub mod us;

use serde_json::{json, Value};

/// 화면의 call(name, ...) 이 부르는 단 하나의 명령. 인터넷 대기가 있으므로 따로 도는 스레드에서 처리
#[tauri::command]
async fn api(name: String, args: Vec<Value>) -> Value {
    tauri::async_runtime::spawn_blocking(move || calls::dispatch(&name, &args))
        .await
        .unwrap_or_else(|e| json!({"ok": false, "error": format!("내부 오류: {e}")}))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            #[cfg(mobile)]
            {
                use tauri::Manager;
                if let Ok(d) = app.path().app_data_dir() {
                    let _ = std::fs::create_dir_all(&d);
                    engine::set_root(d);
                }
            }
            #[cfg(desktop)]
            {
                let _ = app;
                engine::set_root(engine::root()); // SFM_ROOT 또는 exe 폴더
            }
            #[cfg(windows)]
            {
                let _ = alert::NOTIFY.set(alert::notify_windows); // PC 판: Windows 알림 (알림 센터에 남음)
            }
            alert::start(); // 장중 30 초마다 조건 확인 (알림만, 주문은 하지 않음)
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![api])
        .build(tauri::generate_context!())
        .expect("StockFlowMonitor RS 실행 오류")
        .run(|_app, _event| {
            #[cfg(target_os = "android")]
            match _event {
                // 백그라운드 감시 중에는 화면을 닫아도 (최근 앱에서 밀어 닫기) 프로세스를 끝내지 않음
                tauri::RunEvent::ExitRequested { code: None, api, .. } if android::watching() => api.prevent_exit(),
                // 그 뒤 앱을 다시 열면 화면 (Activity) 만 새로 생기므로 창을 만들어 붙임 (안 하면 빈 화면)
                tauri::RunEvent::ActivityRequested { activity_id, .. } => {
                    use tauri::Manager;
                    let r = _app.config().app.windows.first().ok_or(tauri::Error::WindowNotFound)
                        .and_then(|w| tauri::WebviewWindowBuilder::from_config(_app, w))
                        .and_then(|b| b.activity_id(activity_id).build());
                    if let Err(e) = r {
                        eprintln!("창 다시 만들기 실패: {e}");
                    }
                }
                _ => {}
            }
        });
}
