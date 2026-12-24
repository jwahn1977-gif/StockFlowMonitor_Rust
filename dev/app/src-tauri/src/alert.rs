//! 알림 · 예약 매매 (조건 주문표) 감시 (sfm_alert.py 를 옮김) - PC 판과 안드로이드 앱이 같이 쓴다.
//!
//! 규칙 (config/alerts.json 의 rules):
//!   kind  price_ge 가격 이상 · price_le 가격 이하 · chg_ge 등락률 이상 (%) · chg_le 등락률 이하 (%)
//!         vol_ge 거래량 배율 이상 (당일 누적 ÷ 20 일 평균) · favg_up 외인평단 위로 돌파 · favg_dn 외인평단 아래로 이탈
//!         sig_buy 새 매수 타점 · sig_sell 새 손절 타점 (0.9.15): strat = favg · ichi · boll · ma, code = ALL 이면 관심 종목 전체.
//!         하루 자료가 확정된 뒤 (평일 08:00 ~ 22:00, 30 분마다) 확인하고, 종목마다 같은 날 타점은 한 번만 알린다 (seen)
//!   order 예약 매매일 때 {side: buy|sell, qty, price} - 조건이 맞으면 '주문할 때' 라고 알리기만 한다 (실제 주문은 하지 않음)
//!   repeat once (한 번 알리고 끔) · daily (하루 한 번)
//! 감시: 장중 (평일 09:00 ~ 15:30, 한국 시각) 30 초마다 네이버 금융 실시간 시세로 확인. 알린 것은 events 에 남는다.
//! 오류: 일부러 낸 안내 (ValueError) 는 글 그대로, 그 밖은 "종류: 내용" (화면 기능 _alert 규칙).
use crate::engine;
use crate::net;
use crate::py::*;
use crate::screen;
use chrono::{Datelike, Timelike};
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{LazyLock, Mutex, OnceLock};

const RT: &str = "https://polling.finance.naver.com/api/realtime/domestic/stock/";
pub const KINDS: [(&str, &str); 9] = [
    ("price_ge", "가격 이상"),
    ("price_le", "가격 이하"),
    ("chg_ge", "등락률 이상 (%)"),
    ("chg_le", "등락률 이하 (%)"),
    ("vol_ge", "거래량 배율 이상 (20 일 평균 대비)"),
    ("favg_up", "외인평단 위로 돌파"),
    ("favg_dn", "외인평단 아래로 이탈"),
    ("sig_buy", "새 ▲ 매수 타점 (하루 자료 확정 뒤)"),
    ("sig_sell", "새 ▼ 손절 타점 (하루 자료 확정 뒤)"),
];
const SIG_EVERY: u64 = 1800; // 타점 확인 간격 (초)
static SIG_AT: Mutex<Option<std::time::SystemTime>> = Mutex::new(None); // Instant 는 휴대폰이 잠든 동안 멈춰 30 분이 늘어남

fn is_sig(k: &str) -> bool {
    k == "sig_buy" || k == "sig_sell"
}
pub const INTERVAL: u64 = 30;

/// 알림 보내기 (제목, 내용) - PC = Windows 알림, 휴대폰 = 앱이 끼운 함수
pub static NOTIFY: OnceLock<fn(&str, &str) -> bool> = OnceLock::new();
static LOCK: Mutex<()> = Mutex::new(());
static STATE: LazyLock<Mutex<Map<String, Value>>> = LazyLock::new(|| {
    let mut m = Map::new();
    for k in ["last_check", "market", "error", "next", "sig_check"] {
        m.insert(k.into(), json!(""));
    }
    Mutex::new(m)
});
static STARTED: OnceLock<()> = OnceLock::new();

/// 상태 잠금 (panic 으로 독이 들어도 계속 씀, R3)
fn st() -> std::sync::MutexGuard<'static, Map<String, Value>> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

fn lock() -> std::sync::MutexGuard<'static, ()> {
    LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

fn path() -> PathBuf {
    engine::root().join("config").join("alerts.json")
}

fn kind_name(k: &str) -> Option<&'static str> {
    KINDS.iter().find(|x| x.0 == k).map(|x| x.1)
}

pub fn load() -> Value {
    let mut d = read_json_file(&path()).filter(|v| v.is_object()).unwrap_or_else(|| json!({}));
    for (k, v) in [("rules", json!([])), ("events", json!([])), ("enabled", json!(true))] {
        if d.get(k).is_none() {
            d[k] = v;
        }
    }
    d
}

pub fn save(d: &mut Value) -> Result<(), String> {
    let ev = d["events"].as_array().cloned().unwrap_or_default();
    let n = ev.len();
    d["events"] = json!(ev[n.saturating_sub(300)..].to_vec());
    write_json_file(&path(), d, true)
}

/// 파이썬 _num: float(str(x).replace(",", "").replace("%", "").strip())
fn num(x: &Value) -> Option<f64> {
    match x {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => parse_pyfloat(&s.replace(',', "").replace('%', "")),
        _ => None,
    }
}

fn rules(d: &Value) -> Vec<Value> {
    d["rules"].as_array().cloned().unwrap_or_default()
}

/// 새 규칙 (id 없음) 또는 고침. 반환: 저장된 규칙
pub fn rule_save(r: &Value) -> Result<Value, String> {
    let code: String = vstr(&getd(r, "code", json!(""))).to_uppercase().chars().filter(|c| c.is_alphanumeric()).take(6).collect();
    let kind = vstr(&get(r, "kind"));
    if !engine::is_kr(&code) && !(code == "ALL" && is_sig(&kind)) {
        return Err("국내 6 자리 종목 코드만 감시할 수 있습니다 (예: 005930).".into());
    }
    if !r.get("kind").map_or(false, |k| k.is_string()) || kind_name(&kind).is_none() {
        return Err("알림 조건을 골라 주세요.".into());
    }
    let mut val = num(&get(r, "value"));
    if kind == "favg_up" || kind == "favg_dn" || is_sig(&kind) {
        val = None; // 외인평단 돌파 · 이탈은 값이 필요 없음
    } else if val.is_none() {
        return Err("조건 값을 숫자로 넣어 주세요.".into());
    }
    let mut order = Value::Null;
    let strat = if is_sig(&kind) { json!(screen::strat_name(&vstr(&get(r, "strat"))).map_or("favg".to_string(), |_| vstr(&r["strat"]))) } else { Value::Null };
    if truthy(&get(r, "order")) && !is_sig(&kind) {
        let o = &r["order"];
        let side = get(o, "side");
        let side_ok = side == json!("buy") || side == json!("sell");
        let qty = num(&get(o, "qty"));
        if !side_ok || qty.map_or(true, |q| q == 0.0 || q <= 0.0) {
            return Err("예약 매매는 매수 / 매도와 수량을 넣어 주세요.".into());
        }
        let price = num(&get(o, "price")).filter(|p| *p != 0.0);
        order = json!({"side": side, "qty": qty.unwrap().trunc() as i64, "price": fopt(price)});
    }
    let _g = lock();
    let mut d = load();
    let id = get(r, "id");
    let mut rs = rules(&d);
    let old_i = rs.iter().position(|x| x.get("id") == Some(&id) && !id.is_null());
    let old = old_i.map(|i| rs[i].clone());
    let created = old.as_ref().map(|o| get(o, "created")).filter(truthy).unwrap_or_else(|| json!(now_fmt("%Y-%m-%d %H:%M")));
    let fired = match &old {
        Some(o) if get(o, "kind") == json!(kind) && get(o, "value") == fopt(val) => get(o, "fired"),
        _ => Value::Null,
    };
    let new = json!({"id": if truthy(&id) { id.clone() } else { json!(rand_hex(10)) }, "code": code,
        "name": take_chars(&vstr(&or(&get(r, "name"), json!(code))), 40),
        "kind": kind, "value": fopt(val), "order": order, "repeat": if get(r, "repeat") == json!("daily") { "daily" } else { "once" },
        "enabled": truthy(&getd(r, "enabled", json!(true))), "memo": take_chars(&str_or(&get(r, "memo")), 100),
        "created": created, "fired": fired,
        // 같은 종류면 평단 위 · 아래 기억 유지 (파이썬판과 같음, 2026-12-13 검토 P11)
        "side": match &old { Some(o) if get(o, "kind") == json!(kind) => get(o, "side"), _ => Value::Null },
        "strat": strat,
        "seen": match &old { Some(o) if get(o, "kind") == json!(kind) && get(o, "strat") == strat => or_obj(&get(o, "seen")), _ => json!({}) }});
    match old_i {
        Some(i) => rs[i] = new.clone(),
        None => rs.push(new.clone()),
    }
    d["rules"] = json!(rs);
    save(&mut d)?;
    Ok(new)
}

pub fn rule_del(rid: &Value) -> Result<Value, String> {
    let _g = lock();
    let mut d = load();
    let rs: Vec<Value> = rules(&d).into_iter().filter(|x| get(x, "id") != *rid).collect();
    d["rules"] = json!(rs);
    save(&mut d)?;
    Ok(json!(true))
}

pub fn rule_toggle(rid: &Value, on: bool) -> Result<Value, String> {
    let _g = lock();
    let mut d = load();
    let mut rs = rules(&d);
    for x in rs.iter_mut() {
        if get(x, "id") == *rid {
            x["enabled"] = json!(on);
            if on {
                x["fired"] = Value::Null;
            }
        }
    }
    d["rules"] = json!(rs);
    save(&mut d)?;
    Ok(json!(true))
}

pub fn set_enabled(on: bool) -> Result<Value, String> {
    let _g = lock();
    let mut d = load();
    d["enabled"] = json!(on);
    save(&mut d)?;
    Ok(json!(true))
}

/// 실시간 시세 {code: {price, ratio, vol, market, name}} (한 번에 40 종목씩)
fn quotes(codes: &[String]) -> Result<HashMap<String, Value>, String> {
    let mut cs: Vec<String> = codes.to_vec();
    cs.sort();
    cs.dedup();
    let mut out = HashMap::new();
    for chunk in cs.chunks(40) {
        let data = net::get_json(&format!("{RT}{}", chunk.join(",")), 10)?;
        for x in data["datas"].as_array().cloned().unwrap_or_default() {
            out.insert(vstr(&get(&x, "itemCode")), json!({"price": fopt(num(&get(&x, "closePrice"))), "ratio": fopt(num(&get(&x, "fluctuationsRatio"))),
                "vol": fopt(num(&get(&x, "accumulatedTradingVolume"))), "market": getd(&x, "marketStatus", json!("")),
                "name": getd(&x, "stockName", json!(""))}));
        }
    }
    Ok(out)
}

/// 외인평단 · 20 일 평균 거래량 (일봉 분석 결과, 10 분 캐시)
fn daily(code: &str) -> (Option<f64>, Option<f64>) {
    match engine::run(code, None, None, 600) {
        Ok(r) => {
            let last = |k: &str| r["series"][k].as_array().and_then(|a| a.iter().rev().find(|v| !v.is_null()).and_then(|v| v.as_f64()));
            (last("f_avg"), last("vma"))
        }
        Err(_) => (None, None),
    }
}

fn kst() -> chrono::DateTime<chrono::FixedOffset> {
    chrono::Utc::now().with_timezone(&chrono::FixedOffset::east_opt(9 * 3600).unwrap())
}

pub fn market_open() -> bool {
    let n = kst();
    n.weekday().num_days_from_monday() < 5 && (9, 0) <= (n.hour(), n.minute()) && (n.hour(), n.minute()) <= (15, 30)
}

fn text(r: &Value, q: &Value) -> (String, String) {
    let nm = vstr(&or(&get(r, "name"), r["code"].clone()));
    let px = q["price"].as_f64().map(|p| fmt_comma(p, 0)).unwrap_or_else(|| "-".into());
    let kind = vstr(&r["kind"]);
    let cond = format!("{}{}", kind_name(&kind).unwrap_or(""), match r["value"].as_f64() {
        None => String::new(),
        Some(v) => format!(" {}", fmt_comma(v, 2).trim_end_matches('0').trim_end_matches('.')),
    });
    let (title, mut body);
    if truthy(&get(r, "order")) {
        let o = &r["order"];
        let side = if o["side"] == json!("buy") { "매수" } else { "매도" };
        title = format!("예약 {side} 조건 도달: {nm}");
        let hope = match o["price"].as_f64().filter(|p| *p != 0.0) {
            Some(p) => format!(" (희망가 {})", fmt_comma(p, 0)),
            None => String::new(),
        };
        body = format!("현재가 {px} · 조건 {cond} → {}주 {side}{hope}. 증권사 앱에서 직접 주문하세요.", as_i(&o["qty"]).unwrap_or(0));
    } else {
        title = format!("알림: {nm}");
        body = format!("현재가 {px} ({:+.2}%) · {cond}", q["ratio"].as_f64().unwrap_or(0.0));
    }
    if truthy(&get(r, "memo")) {
        body.push_str(&format!(" · {}", vstr(&r["memo"])));
    }
    (title, body)
}

/// 타점 규칙 하나 확인 → 이번에 울릴 알림 목록 (r["seen"] 을 고침)
fn sig_check(r: &mut Value) -> Vec<Value> {
    let code0 = vstr(&r["code"]);
    let todo: Vec<(String, String)> = if code0 == "ALL" {
        engine::load_settings()["stocks"].as_array().cloned().unwrap_or_default().iter()
            .map(|x| (vstr(&x["code"]), vstr(&x["name"]))).filter(|x| engine::is_kr(&x.0)).collect()
    } else {
        vec![(code0.clone(), vstr(&or(&get(r, "name"), json!(code0))))]
    };
    let buy = r["kind"] == json!("sig_buy");
    let want = if buy { "BUY" } else { "SELL" };
    let strat = vstr(&or(&get(r, "strat"), json!("favg")));
    let mut seen = or_obj(&get(r, "seen"));
    let mut out: Vec<Value> = Vec::new();
    for (code, name) in todo {
        let Ok(Some(s)) = screen::last_signal(&code, &strat) else { continue }; // 못 받은 종목은 다음 번에 다시
        if s["type"] != json!(want) || get(&seen, &code) == s["date"] {
            continue;
        }
        seen[code.as_str()] = s["date"].clone();
        let d = vstr(&s["date"]);
        let mut body = format!("{}/{} 종가 {} · {}", slice_chars(&d, 4, 6), slice_chars(&d, 6, 8), fmt_comma(as_f(&s["close"]).unwrap_or(0.0), 0), vstr(&s["why"]));
        if truthy(&get(&s, "score")) {
            body.push_str(&format!(" · 확인 조건 {} 개", vstr(&s["score"])));
        }
        if truthy(&get(r, "memo")) {
            body.push_str(&format!(" · {}", vstr(&r["memo"])));
        }
        out.push(json!({"time": kst_fmt("%Y-%m-%d %H:%M:%S", 0), "id": r["id"], "code": code, "order": false, "body": body,
            "title": format!("{} 타점: {name} ({})", if buy { "▲ 매수" } else { "▼ 손절" }, screen::strat_name(&strat).unwrap_or(""))}));
    }
    r["seen"] = seen;
    if let Some(e) = out.last() {
        r["fired"] = e["time"].clone();
    }
    out
}

/// 타점을 확인할 때인가 (평일 08:00 ~ 22:00, 30 분마다)
fn sig_due() -> bool {
    let n = kst();
    n.weekday().num_days_from_monday() < 5 && (8..22).contains(&n.hour())
        && SIG_AT.lock().unwrap_or_else(|e| e.into_inner()).map_or(true, |t| t.elapsed().map_or(true, |d| d.as_secs() >= SIG_EVERY))
}

/// 휴대폰 백그라운드 감시 시간표 (WatchService): (지금부터 CPU 를 깨워 둘 초, 다음에 깨울 때까지 초 - 0 이면 깨울 일 없음).
/// px = 켜진 시세 조건이 있음 · sig = 켜진 타점 조건이 있음. 장중에는 쭉 깨워 두고, 타점은 30 분마다 4 분씩만.
/// 안드로이드의 대강 맞는 알람은 남은 시간의 75 % (많아야 1 시간) 까지 늦을 수 있어, 먼 시각은 나눠 다가가며 맞춘다.
pub fn watch_plan(now: chrono::NaiveDateTime, px: bool, sig: bool) -> (u32, u32) {
    const DAY: i64 = 86400;
    let (wd, t) = (now.weekday().num_days_from_monday() as i64, now.num_seconds_from_midnight() as i64);
    let (open, close, s0, s1) = (8 * 3600 + 55 * 60, 15 * 3600 + 31 * 60, 8 * 3600, 22 * 3600);
    let (mut hold, mut next) = (0, i64::MAX);
    // 다음 평일의 그 시각까지 (오늘 아직 안 지났으면 오늘)
    let until = |at: i64| (0..8).find(|d| (wd + d) % 7 < 5 && d * DAY + at > t).map_or(DAY, |d| d * DAY + at - t);
    let near = |d: i64| if d <= 600 { d } else { (d * 4 / 7).max(d - 3600) };
    if px {
        if wd < 5 && (open..close).contains(&t) {
            hold = close - t;
        }
        next = next.min(near(until(open)));
    }
    if sig {
        if wd < 5 && (s0..s1).contains(&t) {
            hold = hold.max(240);
            next = next.min(SIG_EVERY as i64);
        } else {
            next = next.min(near(until(s0)));
        }
    }
    (hold as u32, if next == i64::MAX { 0 } else { next.max(60) as u32 })
}

pub fn watch_plan_now() -> (u32, u32) {
    let d = {
        let _g = lock();
        load()
    };
    let on = truthy(&get(&d, "enabled"));
    let has = |s: bool| on && rules(&d).iter().any(|r| truthy(&get(r, "enabled")) && is_sig(&vstr(&r["kind"])) == s);
    watch_plan(kst().naive_local(), has(false), has(true))
}

/// 한 번 확인. part = px (시세 조건) · sig (타점) · all. 반환: 이번에 울린 알림 목록
pub fn check(force: bool, part: &str) -> Result<Value, String> {
    let (d, mut rs) = {
        let _g = lock();
        let d = load();
        let rs: Vec<Value> = rules(&d).into_iter()
            .filter(|r| truthy(&get(r, "enabled")) && (part == "all" || (part == "sig") == is_sig(&vstr(&r["kind"])))).collect();
        (d, rs)
    };
    if rs.is_empty() || (!truthy(&get(&d, "enabled")) && !force) {
        return Ok(json!([]));
    }
    let codes: Vec<String> = rs.iter().filter(|r| !is_sig(&vstr(&r["kind"]))).map(|r| vstr(&r["code"])).collect();
    let q = quotes(&codes)?;
    let today = kst_fmt("%Y-%m-%d", 0);
    let mut fired: Vec<Value> = Vec::new();
    let mut dly: HashMap<String, (Option<f64>, Option<f64>)> = HashMap::new();
    for r in rs.iter_mut() {
        if is_sig(&vstr(&r["kind"])) {
            if !(truthy(&get(r, "fired")) && r["repeat"] == json!("once")) {
                fired.extend(sig_check(r));
            }
            continue;
        }
        let code = vstr(&r["code"]);
        let Some(x) = q.get(&code) else { continue };
        let Some(price) = x["price"].as_f64() else { continue };
        // 휴장일 · 장 밖 시세는 울리지 않음 (2026-12-13 검토 R13)
        let mk = vstr(&x["market"]);
        if !force && !mk.is_empty() && mk != "OPEN" {
            continue;
        }
        let fd = get(r, "fired");
        if truthy(&fd) && (r["repeat"] == json!("once") || take_chars(&vstr(&fd), 10) == today) {
            continue;
        }
        let k = vstr(&r["kind"]);
        let v = r["value"].as_f64();
        let ratio = x["ratio"].as_f64();   // 없으면 등락률 규칙은 건너뜀 (0 으로 보지 않음, 2026-12-13 검토 P10)
        let hit = match k.as_str() {
            "price_ge" => v.map_or(false, |v| price >= v),
            "price_le" => v.map_or(false, |v| price <= v),
            "chg_ge" | "chg_le" => {
                let Some(ratio) = ratio else { continue };
                v.map_or(false, |v| if k == "chg_ge" { ratio >= v } else { ratio <= v })
            }
            _ => {
                let (fa, vma) = *dly.entry(code.clone()).or_insert_with(|| daily(&code));
                if k == "vol_ge" {
                    match (vma.filter(|m| *m != 0.0), v) {
                        (Some(m), Some(v)) => x["vol"].as_f64().unwrap_or(0.0) / m >= v,
                        _ => false,
                    }
                } else if let Some(fa) = fa.filter(|a| *a != 0.0) {
                    let side = if price >= fa { "up" } else { "dn" };
                    let prev = get(r, "side");
                    r["side"] = json!(side);
                    !prev.is_null() && prev != json!(side) && side == if k == "favg_up" { "up" } else { "dn" }
                } else {
                    false
                }
            }
        };
        if hit {
            let (title, body) = text(r, x);
            let ev = json!({"time": kst_fmt("%Y-%m-%d %H:%M:%S", 0), "id": r["id"], "code": r["code"], "title": title, "body": body,
                            "order": truthy(&get(r, "order"))});
            r["fired"] = ev["time"].clone();
            fired.push(ev);
        }
    }
    {
        // 상태 (fired · side) 만 되써 넣기 (그 사이 고친 규칙은 살림)
        let _g = lock();
        let mut d = load();
        let mut all = rules(&d);
        for r in all.iter_mut() {
            if let Some(c) = rs.iter().find(|c| c["id"] == r["id"]) {
                r["fired"] = get(c, "fired");
                r["side"] = get(c, "side");
                if is_sig(&vstr(&r["kind"])) {
                    r["seen"] = or_obj(&get(c, "seen"));
                }
                if truthy(&r["fired"]) && r["repeat"] == json!("once") && fired.iter().any(|e| e["id"] == r["id"]) {
                    r["enabled"] = json!(false);
                }
            }
        }
        d["rules"] = json!(all);
        let mut ev = d["events"].as_array().cloned().unwrap_or_default();
        ev.extend(fired.iter().cloned());
        d["events"] = json!(ev);
        save(&mut d)?;
    }
    if let Some(f) = NOTIFY.get() {
        for e in &fired {
            let _ = f(&vstr(&e["title"]), &vstr(&e["body"]));
        }
    }
    Ok(json!(fired))
}

pub fn status() -> Value {
    let d = load();
    let ev = d["events"].as_array().cloned().unwrap_or_default();
    let n = ev.len();
    let last: Vec<Value> = ev[n.saturating_sub(100)..].iter().rev().cloned().collect();
    let mut kinds = Map::new();
    for (k, v) in KINDS {
        kinds.insert(k.into(), json!(v));
    }
    json!({"rules": d["rules"], "events": last, "enabled": getd(&d, "enabled", json!(true)), "kinds": Value::Object(kinds),
           "state": Value::Object(st().clone()), "open": market_open(), "interval": INTERVAL})
}

/// 알림 시험 (알림 함수가 있으면 보낸다)
pub fn test() -> bool {
    match NOTIFY.get() {
        Some(f) => f("StockFlowMonitor 알림 시험", "알림이 이렇게 보입니다. 조건이 맞으면 같은 꼴로 알려 줍니다."), // 권한이 없으면 false
        None => false,
    }
}

/// 감시 스레드 시작 (한 번만)
pub fn start() {
    if STARTED.set(()).is_err() {
        return;
    }
    std::thread::Builder::new()
        .name("sfm_alert".into())
        .spawn(|| loop {
            let n = kst();
            if sig_due() {
                *SIG_AT.lock().unwrap_or_else(|e| e.into_inner()) = Some(std::time::SystemTime::now());
                match std::panic::catch_unwind(|| check(false, "sig")).unwrap_or_else(|_| Err("타점 확인 중 내부 오류 (panic)".to_string())) {
                    Ok(_) => { st().insert("sig_check".into(), json!(n.format("%m-%d %H:%M").to_string())); }
                    Err(e) => { st().insert("error".into(), json!(e)); }
                }
            }
            let r = if market_open() {
                // panic 이 나도 감시가 조용히 멈추지 않게 - 오류를 상태에 남기고 다음 주기에 다시 (2026-12-13 검토 R3)
                std::panic::catch_unwind(|| check(false, "px")).unwrap_or_else(|_| Err("알림 확인 중 내부 오류 (panic) - 다음 주기에 다시 확인".to_string())).map(|_| {
                    let mut s = st();
                    s.insert("last_check".into(), json!(n.format("%H:%M:%S").to_string()));
                    s.insert("market".into(), json!("open"));
                    s.insert("error".into(), json!(""));
                })
            } else {
                st().insert("market".into(), json!("closed"));
                Ok(())
            };
            if let Err(e) = r {
                st().insert("error".into(), json!(e));
            }
            std::thread::sleep(std::time::Duration::from_secs(INTERVAL));
        })
        .ok();
}

/// PC 판 알림: Windows 기본 알림 (토스트, 알림 센터에 남음) - 추가 설치 없이 Windows PowerShell 로 띄운다 (콘솔 창 없음)
#[cfg(windows)]
pub fn notify_windows(title: &str, body: &str) -> bool {
    use std::os::windows::process::CommandExt;
    let esc = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    let xml = format!(
        "<toast><visual><binding template='ToastGeneric'><text>{}</text><text>{}</text></binding></visual>\
         <audio src='ms-winsoundevent:Notification.Reminder'/></toast>",
        esc(&take_chars(title, 120)),
        esc(&take_chars(body, 400))
    );
    const PS: &str = "[Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime] > $null;\
[Windows.Data.Xml.Dom.XmlDocument, Windows.Data.Xml.Dom.XmlDocument, ContentType = WindowsRuntime] > $null;\
$x = New-Object Windows.Data.Xml.Dom.XmlDocument; $x.LoadXml($env:SFM_TOAST_XML);\
$t = [Windows.UI.Notifications.ToastNotification]::new($x);\
[Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier(\
'{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\\WindowsPowerShell\\v1.0\\powershell.exe').Show($t)";
    std::process::Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", PS])
        .env("SFM_TOAST_XML", xml)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .creation_flags(0x08000000) // CREATE_NO_WINDOW
        .spawn()
        .is_ok()
}
