//! 안드로이드 연결 (JNI) - 짝은 gen/android 의 SfmNative.kt · WatchService.kt.
//! 감시 스레드 (alert.rs) 가 조건이 맞으면 SfmNative.show 를 불러 휴대폰 알림을 띄운다. 화면 없이 서비스만 떠도 돈다.
use crate::{alert, engine};
use jni::objects::{GlobalRef, JClass, JString, JValue};
use jni::sys::{jboolean, jlong};
use jni::{JNIEnv, JavaVM};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;

static JAVA: OnceLock<(JavaVM, GlobalRef)> = OnceLock::new();
static WATCHING: AtomicBool = AtomicBool::new(false);

/// 백그라운드 감시가 켜져 있는가 (켜져 있으면 화면을 닫아도 프로세스를 끝내지 않는다)
pub fn watching() -> bool {
    WATCHING.load(Ordering::SeqCst)
}

fn notify(title: &str, body: &str) -> bool {
    let Some((vm, class)) = JAVA.get() else { return false };
    let Ok(mut env) = vm.attach_current_thread() else { return false };
    let r = env.with_local_frame(8, |env| -> jni::errors::Result<bool> {
        let (t, b) = (env.new_string(title)?, env.new_string(body)?);
        env.call_static_method(class, "show", "(Ljava/lang/String;Ljava/lang/String;)Z", &[JValue::Object(&t), JValue::Object(&b)])?.z()
    });
    r.unwrap_or_else(|_| {
        let _ = env.exception_clear();
        false
    })
}

#[no_mangle]
pub extern "system" fn Java_kr_raonx_stockflow_rs_SfmNative_start(mut env: JNIEnv, class: JClass, root: JString) {
    if JAVA.get().is_none() {
        if let (Ok(vm), Ok(c)) = (env.get_java_vm(), env.new_global_ref(&class)) {
            let _ = JAVA.set((vm, c));
        }
    }
    let Ok(root) = env.get_string(&root) else { return };
    engine::set_root(PathBuf::from(String::from(root))); // 처음 한 번만 정해짐 (화면이 먼저 떴으면 같은 곳)
    let _ = alert::NOTIFY.set(notify);
    alert::start();
}

#[no_mangle]
pub extern "system" fn Java_kr_raonx_stockflow_rs_SfmNative_watching(_env: JNIEnv, _class: JClass, on: jboolean) {
    WATCHING.store(on != 0, Ordering::SeqCst);
}

#[no_mangle]
pub extern "system" fn Java_kr_raonx_stockflow_rs_SfmNative_plan(_env: JNIEnv, _class: JClass) -> jlong {
    let (hold, next) = std::panic::catch_unwind(alert::watch_plan_now).unwrap_or((0, 1800));
    ((hold as jlong) << 32) | next as jlong
}
