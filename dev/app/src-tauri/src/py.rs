//! 파이썬판과 같은 결과를 내기 위한 작은 도움 함수 (반올림 · 글자 변환 · 참 / 거짓 판정)
use serde_json::{Number, Value};

/// 파이썬 round(x, k): 실제 이진 값을 10 진 k 자리로 정확히 반올림 (끝이 정확히 5 면 짝수 쪽)
pub fn pyround(x: f64, k: usize) -> f64 {
    if !x.is_finite() {
        return x;
    }
    format!("{:.*}", k, x).parse().unwrap_or(x)
}

/// 파이썬 round(x) (자리 없이): 가장 가까운 정수, 반은 짝수 쪽
pub fn pyround_i(x: f64) -> i64 {
    x.round_ties_even() as i64
}

/// 파이썬 3.12 이상의 sum() (실수): Neumaier 보정 합산. 차례로 더한 값과 마지막 자리가 다를 수 있다
pub fn pysum<I: IntoIterator<Item = f64>>(xs: I) -> f64 {
    let (mut hi, mut lo) = (0.0_f64, 0.0_f64);
    for x in xs {
        let t = hi + x;
        if hi.abs() >= x.abs() {
            lo += (hi - t) + x;
        } else {
            lo += (x - t) + hi;
        }
        hi = t;
    }
    if lo != 0.0 && lo.is_finite() { hi + lo } else { hi }
}

/// 파이썬 str(v) 에 해당
pub fn vstr(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => "None".to_string(),
        Value::Bool(b) => if *b { "True".into() } else { "False".into() },
        other => other.to_string(),
    }
}

/// 파이썬의 참 / 거짓 (None · 0 · 빈 글자 · 빈 목록 → 거짓)
pub fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().map_or(false, |x| x != 0.0),
        Value::String(s) => !s.is_empty(),
        Value::Array(a) => !a.is_empty(),
        Value::Object(o) => !o.is_empty(),
    }
}

/// f64 → JSON 숫자 (NaN · 무한대 → null)
pub fn fnum(x: f64) -> Value {
    Number::from_f64(x).map(Value::Number).unwrap_or(Value::Null)
}

pub fn fopt(x: Option<f64>) -> Value {
    x.map(fnum).unwrap_or(Value::Null)
}

/// 숫자 값 (정수 · 실수 · 숫자 글자) → f64
pub fn as_f(v: &Value) -> Option<f64> {
    match v {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.trim().parse().ok(),
        Value::Bool(b) => Some(if *b { 1.0 } else { 0.0 }),
        _ => None,
    }
}

/// 파이썬 int(v) (실수는 0 쪽으로 자름)
pub fn as_i(v: &Value) -> Option<i64> {
    match v {
        Value::Number(n) => n.as_i64().or_else(|| n.as_f64().map(|x| x.trunc() as i64)),
        Value::String(s) => s.trim().parse::<i64>().ok().or_else(|| s.trim().parse::<f64>().ok().map(|x| x.trunc() as i64)),
        Value::Bool(b) => Some(*b as i64),
        _ => None,
    }
}

/// urllib.parse.quote (안전한 글자: 영문 · 숫자 · _.-~ /)
pub fn quote(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"_.-~/".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{:02X}", b));
        }
    }
    out
}

/// 글자 앞 n 자 (유니코드 글자 단위)
pub fn take_chars(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

/// 파이썬 s[a:b] (글자 단위, 범위 밖은 빈 글자)
pub fn slice_chars(s: &str, a: usize, b: usize) -> String {
    s.chars().skip(a).take(b.saturating_sub(a)).collect()
}

/// 이 PC (휴대폰) 의 지금 시각을 strftime 꼴로
pub fn now_fmt(f: &str) -> String {
    chrono::Local::now().format(f).to_string()
}

/// 한국 날짜 (back 일 전) YYYYMMDD - 휴대폰 시간대와 무관 (파이썬 gmtime(time + 9 h))
pub fn kst_ymd(back: i64) -> String {
    (chrono::Utc::now() + chrono::TimeDelta::seconds(9 * 3600 - back * 86400)).format("%Y%m%d").to_string()
}

/// 한국 시각 (back 일 전) 을 strftime 꼴로 - 날짜는 기기 시간대가 아니라 KST (파이썬판 sfm_core.kst, 2026-12-13 검토 P8 · R11)
pub fn kst_fmt(f: &str, back: i64) -> String {
    (chrono::Utc::now() + chrono::TimeDelta::seconds(9 * 3600 - back * 86400)).format(f).to_string()
}

/// 파이썬 str.isspace (유니코드 공백 + \x1c ~ \x1f)
pub fn py_isspace(c: char) -> bool {
    c.is_whitespace() || ('\u{1c}'..='\u{1f}').contains(&c)
}

/// 파이썬 s.strip() · s.rstrip()
pub fn py_strip(s: &str) -> &str {
    s.trim_matches(py_isspace)
}

pub fn py_rstrip(s: &str) -> &str {
    s.trim_end_matches(py_isspace)
}

/// 파이썬 float(글자): 앞뒤 공백 허용, 실패하면 None
pub fn parse_pyfloat(s: &str) -> Option<f64> {
    let t = py_strip(s);
    if t.is_empty() {
        return None;
    }
    t.parse::<f64>().ok()
}

/// 파이썬 float(str(x)) - None · True 는 실패 (None)
pub fn pyfloat(v: &Value) -> Option<f64> {
    match v {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => parse_pyfloat(s),
        _ => None,
    }
}

/// 파이썬 float(str(x).replace(",", ""))
pub fn pyfloat_c(v: &Value) -> Option<f64> {
    match v {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => parse_pyfloat(&s.replace(',', "")),
        _ => None,
    }
}

/// 파이썬 d.get(k, 기본값)
pub fn getd(o: &Value, k: &str, d: Value) -> Value {
    o.get(k).cloned().unwrap_or(d)
}

/// 파이썬 d.get(k) (없으면 None)
pub fn get(o: &Value, k: &str) -> Value {
    o.get(k).cloned().unwrap_or(Value::Null)
}

/// 파이썬 a or b
pub fn or(a: &Value, b: Value) -> Value {
    if truthy(a) { a.clone() } else { b }
}

/// 파이썬 (x or {}) - 사전이 아니거나 비면 빈 사전
pub fn or_obj(v: &Value) -> Value {
    if truthy(v) { v.clone() } else { Value::Object(Default::default()) }
}

/// 파이썬 str(d.get(k, "")) (키가 없으면 "", 값이 None 이면 "None")
pub fn str_get(o: &Value, k: &str) -> String {
    match o.get(k) {
        None => String::new(),
        Some(v) => vstr(v),
    }
}

/// 파이썬 str(x or "")
pub fn str_or(v: &Value) -> String {
    if truthy(v) { vstr(v) } else { String::new() }
}

/// 오류 글 "Type: 내용" 에서 내용만 (파이썬 str(e))
pub fn err_msg(e: &str) -> String {
    if let Some((t, rest)) = e.split_once(": ") {
        if !t.is_empty() && t.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') && (t.ends_with("Error") || t.ends_with("Exception")) {
            return rest.to_string();
        }
    }
    e.to_string()
}

/// 한글 (가 ~ 힣) 이 들어 있나
pub fn has_hangul(s: &str) -> bool {
    s.chars().any(|c| ('가'..='힣').contains(&c))
}

/// 파이썬 "{:,.Nf}".format(x) (천 단위 쉼표)
pub fn fmt_comma(x: f64, prec: usize) -> String {
    let s = format!("{:.*}", prec, x);
    let (sign, body) = if let Some(b) = s.strip_prefix('-') { ("-", b) } else { ("", s.as_str()) };
    let (ip, fp) = match body.split_once('.') {
        Some((a, b)) => (a, Some(b)),
        None => (body, None),
    };
    let mut g = String::new();
    let n = ip.len();
    for (i, ch) in ip.chars().enumerate() {
        if i > 0 && (n - i) % 3 == 0 {
            g.push(',');
        }
        g.push(ch);
    }
    match fp {
        Some(f) => format!("{sign}{g}.{f}"),
        None => format!("{sign}{g}"),
    }
}

/// 파이썬 "{:+,.Nf}".format(x)
pub fn fmt_comma_sign(x: f64, prec: usize) -> String {
    let s = fmt_comma(x, prec);
    if s.starts_with('-') { s } else { format!("+{s}") }
}

fn exp_py(e: i32) -> String {
    format!("e{}{:02}", if e < 0 { '-' } else { '+' }, e.abs())
}

/// 파이썬 "%.Pg" % x
pub fn py_g(x: f64, prec: usize) -> String {
    if x.is_nan() {
        return "nan".into();
    }
    if x.is_infinite() {
        return if x > 0.0 { "inf".into() } else { "-inf".into() };
    }
    let p = prec.max(1);
    if x == 0.0 {
        return if x.is_sign_negative() { "-0".into() } else { "0".into() };
    }
    let sci = format!("{:.*e}", p - 1, x); // 예: 1.235e-5
    let (m, e) = sci.split_once('e').unwrap();
    let e: i32 = e.parse().unwrap_or(0);
    let strip = |t: &str| -> String {
        if t.contains('.') { t.trim_end_matches('0').trim_end_matches('.').to_string() } else { t.to_string() }
    };
    if e < -4 || e >= p as i32 {
        format!("{}{}", strip(m), exp_py(e))
    } else {
        strip(&format!("{:.*}", (p as i32 - 1 - e).max(0) as usize, x))
    }
}

/// 파이썬 repr(float) · str(float) (예: 50.0, 0.0001, 1e-05, 1e+16)
pub fn py_repr(x: f64) -> String {
    if x.is_nan() {
        return "nan".into();
    }
    if x.is_infinite() {
        return if x > 0.0 { "inf".into() } else { "-inf".into() };
    }
    let s = format!("{x:?}");
    match s.split_once('e') {
        Some((m, e)) => format!("{m}{}", exp_py(e.parse().unwrap_or(0))),
        None => s,
    }
}

/// 파이썬 str(숫자 값) - 정수는 그대로, 실수는 repr
pub fn py_num_str(v: &Value) -> String {
    match v {
        Value::Number(n) if n.is_f64() => py_repr(n.as_f64().unwrap_or(0.0)),
        other => vstr(other),
    }
}

/// urllib.parse.quote_plus (urlencode 가 쓰는 꼴: 영문 · 숫자 · _.-~ 만 그대로, 빈칸은 +)
pub fn quote_plus(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"_.-~".contains(&b) {
            out.push(b as char);
        } else if b == b' ' {
            out.push('+');
        } else {
            out.push_str(&format!("%{:02X}", b));
        }
    }
    out
}

/// urllib.parse.urlencode (순서 그대로)
pub fn urlencode(kv: &[(&str, String)]) -> String {
    kv.iter().map(|(k, v)| format!("{}={}", quote_plus(k), quote_plus(v))).collect::<Vec<_>>().join("&")
}

/// json.dumps (기본: 쉼표 뒤 빈칸, ensure_ascii, sort_keys 고를 수 있음)
pub fn pydumps(v: &Value, sort_keys: bool) -> String {
    match v {
        Value::Null => "null".into(),
        Value::Bool(b) => if *b { "true".into() } else { "false".into() },
        Value::Number(n) => if n.is_f64() { py_repr(n.as_f64().unwrap_or(0.0)) } else { n.to_string() },
        Value::String(s) => {
            let mut o = String::from("\"");
            for c in s.chars() {
                match c {
                    '"' => o.push_str("\\\""),
                    '\\' => o.push_str("\\\\"),
                    '\n' => o.push_str("\\n"),
                    '\r' => o.push_str("\\r"),
                    '\t' => o.push_str("\\t"),
                    '\u{8}' => o.push_str("\\b"),
                    '\u{c}' => o.push_str("\\f"),
                    c if (c as u32) < 0x20 || (c as u32) > 0x7e => {
                        let mut buf = [0u16; 2];
                        for u in c.encode_utf16(&mut buf) {
                            o.push_str(&format!("\\u{:04x}", u));
                        }
                    }
                    c => o.push(c),
                }
            }
            o.push('"');
            o
        }
        Value::Array(a) => format!("[{}]", a.iter().map(|x| pydumps(x, sort_keys)).collect::<Vec<_>>().join(", ")),
        Value::Object(m) => {
            let mut ks: Vec<&String> = m.keys().collect();
            if sort_keys {
                ks.sort();
            }
            let parts: Vec<String> =
                ks.iter().map(|k| format!("{}: {}", pydumps(&Value::String((*k).clone()), false), pydumps(&m[*k], sort_keys))).collect();
            format!("{{{}}}", parts.join(", "))
        }
    }
}

/// 차례를 지키는 병렬 처리 (파이썬 ThreadPoolExecutor(max_workers).map)
pub fn par_map<T: Sync, R: Send, F: Fn(&T) -> R + Sync>(items: &[T], workers: usize, f: F) -> Vec<R> {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Mutex;
    if items.is_empty() {
        return Vec::new();
    }
    let next = AtomicUsize::new(0);
    let out: Vec<Mutex<Option<R>>> = (0..items.len()).map(|_| Mutex::new(None)).collect();
    std::thread::scope(|sc| {
        for _ in 0..workers.min(items.len()).max(1) {
            sc.spawn(|| loop {
                let k = next.fetch_add(1, Ordering::SeqCst);
                if k >= items.len() {
                    break;
                }
                let r = f(&items[k]);
                *out[k].lock().unwrap() = Some(r);
            });
        }
    });
    out.into_iter().map(|m| m.into_inner().unwrap().unwrap()).collect()
}

/// 무작위 16 진 글자 n 자 (uuid4().hex[:n] 대신)
pub fn rand_hex(n: usize) -> String {
    use std::collections::hash_map::RandomState;
    use std::hash::{BuildHasher, Hasher};
    use std::sync::atomic::{AtomicU64, Ordering};
    static CNT: AtomicU64 = AtomicU64::new(0);
    let mut s = String::new();
    while s.len() < n {
        let mut h = RandomState::new().build_hasher();
        h.write_u128(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0));
        h.write_u64(CNT.fetch_add(1, Ordering::SeqCst));
        s.push_str(&format!("{:016x}", h.finish()));
    }
    s.truncate(n);
    s
}

/// JSON 파일 읽기 (BOM 허용)
pub fn read_json_file(p: &std::path::Path) -> Option<Value> {
    let t = std::fs::read_to_string(p).ok()?;
    serde_json::from_str(t.trim_start_matches('\u{feff}')).ok()
}

/// JSON 파일 쓰기 (.tmp 에 쓴 뒤 바꿔 넣기). indent = None 이면 한 줄
pub fn write_json_file(p: &std::path::Path, v: &Value, pretty: bool) -> Result<(), String> {
    let txt = if pretty { serde_json::to_string_pretty(v) } else { serde_json::to_string(v) }.map_err(|e| format!("TypeError: {e}"))?;
    write_text_atomic(p, &txt)
}

/// 글자 파일을 .<번호>.tmp 에 다 쓴 뒤 rename 으로 바꿔 넣는다 (쓰는 중에 앱이 죽어도 원본이 깨지지 않음).
/// 2026-12-12 검토 R1: tmp 이름에 번호를 붙여 두 스레드가 같은 파일을 써도 서로의 tmp 를 덮지 않게.
pub fn write_text_atomic(p: &std::path::Path, txt: &str) -> Result<(), String> {
    static SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    if let Some(d) = p.parent() {
        std::fs::create_dir_all(d).map_err(|e| format!("OSError: {e}"))?;
    }
    let n = SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let mut tmp = p.as_os_str().to_owned();
    tmp.push(format!(".{}.{n}.tmp", std::process::id()));
    let tmp = std::path::PathBuf::from(tmp);
    std::fs::write(&tmp, txt).map_err(|e| format!("OSError: {e}"))?;
    std::fs::rename(&tmp, p).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        format!("OSError: {e}")
    })
}

/// 경로 글자 (파이썬 os.path.join 결과와 같은 꼴)
pub fn path_str(p: &std::path::Path) -> String {
    p.to_string_lossy().into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn round_like_python() {
        assert_eq!(pyround(2.675, 2), 2.67); // 이진 값이 2.67499.. 라서 파이썬도 2.67
        assert_eq!(pyround(0.125, 2), 0.12); // 정확한 반 → 짝수
        assert_eq!(pyround(0.375, 2), 0.38);
        assert_eq!(pyround_i(2.5), 2);
        assert_eq!(pyround_i(3.5), 4);
        assert_eq!(pyround_i(-2.5), -2);
        assert_eq!(quote("삼성"), "%EC%82%BC%EC%84%B1");
        // 006400 백테스트 18 건 (파이썬 sum() = -34.83, 차례로 더하면 -34.830000000000005)
        let r = [-11.44, -3.15, -15.5, -4.3, -8.35, 28.25, -1.67, -2.26, 5.29, -1.06, -7.08, -6.09, -3.02, -7.27, 3.23, 2.63, -1.88, -1.16];
        assert_eq!(pysum(r), -34.83);
        assert_eq!(pyround(pysum(r) / 18.0, 2), -1.93);
    }
    #[test]
    fn format_like_python() {
        assert_eq!(fmt_comma(1234567.5, 0), "1,234,568");
        assert_eq!(fmt_comma(-1234.0, 0), "-1,234");
        assert_eq!(fmt_comma(999.0, 0), "999");
        assert_eq!(fmt_comma_sign(1500.0, 0), "+1,500");
        assert_eq!(fmt_comma(12345.678, 2), "12,345.68");
        assert_eq!(py_g(0.015, 4), "0.015");
        assert_eq!(py_g(0.18, 4), "0.18");
        assert_eq!(py_g(25.0, 6), "25");
        assert_eq!(py_g(0.00001234, 4), "1.234e-05");
        assert_eq!(py_g(123456789.0, 4), "1.235e+08");
        assert_eq!(py_g(2.78, 6), "2.78");
        assert_eq!(py_repr(50.0), "50.0");
        assert_eq!(py_repr(55.3), "55.3");
        assert_eq!(py_repr(1e-5), "1e-05");
        assert_eq!(py_repr(1e16), "1e+16");
        assert_eq!(quote_plus("dbms/comm/finder"), "dbms%2Fcomm%2Ffinder");
        assert_eq!(pydumps(&serde_json::json!({"b": "가", "a": 1}), true), "{\"a\": 1, \"b\": \"\\uac00\"}");
        assert_eq!(err_msg("HTTPError: HTTP Error 404: Not Found"), "HTTP Error 404: Not Found");
        assert_eq!(err_msg("한국거래소: x"), "한국거래소: x");
        assert_eq!(rand_hex(10).len(), 10);
    }
}
