//! 명령줄로 화면 기능을 부른다 (파이썬판과 결과 비교 · 시험용).
//! 사용: sfm_cli <기능 이름> [JSON 인자 ...]   예) sfm_cli analyze "\"005930\"" false
//! 자료 위치는 SFM_ROOT (없으면 exe 폴더).
use serde_json::Value;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if a.is_empty() {
        eprintln!("사용: sfm_cli <기능 이름> [JSON 인자 ...]");
        std::process::exit(2);
    }
    let args: Vec<Value> = a[1..]
        .iter()
        .map(|s| serde_json::from_str(s).unwrap_or_else(|_| Value::String(s.clone())))
        .collect();
    let t = std::time::Instant::now();
    let out = sfm_rs_lib::calls::dispatch(&a[0], &args);
    println!("{}", serde_json::to_string(&out).unwrap_or_default());
    eprintln!("time {:.3} s", t.elapsed().as_secs_f64());
}
