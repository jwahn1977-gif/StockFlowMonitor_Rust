//! 계좌 평단 관리 (사용자가 넣은 매매 기록) (sfm_portfolio.py 를 옮김).
//! 계좌 기록: config\portfolio.json - 이 PC (휴대폰은 앱 전용 저장소) 에만 저장, 증권사와 연결하지 않는다.
//! 평단 계산 (이동평균법):
//!   매수: 평단 = (평단 x 보유 수량 + 매수가 x 수량 + 수수료) / (보유 수량 + 수량)
//!   매도: 평단 그대로, 보유 수량 감소, 실현 손익 = (매도가 - 평단) x 수량 - 수수료 (세금 포함)
//! 오류: 일부러 낸 안내 (ValueError) 는 글 그대로, 그 밖은 "종류: 내용" (화면 기능 _pf 규칙).
use crate::engine;
use crate::live;
use crate::net;
use crate::py::*;
use crate::us;
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{LazyLock, Mutex};

/// 프로그램에 함께 넣은 증권사 수수료 표 (휴대폰처럼 library 폴더가 없는 곳에서 씀)
const FEES_BUILTIN: &str = include_str!("../../../../library/broker_fees.json");

fn pf_path() -> PathBuf {
    engine::root().join("config").join("portfolio.json")
}

/// 파이썬 _f(x, d=0.0): float(str(x).replace(",", "")), 실패하면 0
fn f0(x: &Value) -> f64 {
    pyfloat_c(x).unwrap_or(0.0)
}

fn g(o: &Value, k: &str) -> Value {
    o.get(k).cloned().unwrap_or(Value::Null)
}

fn ymd_now() -> String {
    now_fmt("%Y%m%d")
}

// ---------------------------------------------------------------- 증권사 수수료 표
/// library\broker_fees.json: 증권사별 수수료율 (%, 공식 누리집 기준) · 증권거래세 · SEC 수수료
pub fn fees_table() -> Value {
    if let Some(v) = read_json_file(&engine::root().join("library").join("broker_fees.json")) {
        return v;
    }
    serde_json::from_str(FEES_BUILTIN.trim_start_matches('\u{feff}'))
        .unwrap_or_else(|_| json!({"checked": "", "tax": {"kospi": null, "kosdaq": null}, "sec_fee_per_million_usd": null, "brokers": []}))
}

static EXCH: LazyLock<Mutex<HashMap<String, String>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

/// 국내 종목의 시장 (KOSPI / KOSDAQ / KONEX), 미국은 US
fn exchange_of(code: &str) -> String {
    if !engine::is_kr(code) {
        return "US".into();
    }
    if let Some(v) = EXCH.lock().unwrap().get(code) {
        return v.clone();
    }
    match net::get_json(&format!("https://m.stock.naver.com/api/stock/{code}/basic"), 10) {
        Ok(d) => {
            let c = or_obj(&g(&d, "stockExchangeType"));
            let e = match g(&c, "code").as_str() {
                Some("KS") => "KOSPI",
                Some("KQ") => "KOSDAQ",
                Some("KN") => "KONEX",
                _ => "KOSPI",
            };
            EXCH.lock().unwrap().insert(code.to_string(), e.to_string());
            e.to_string()
        }
        Err(_) => "KOSPI".into(),
    }
}

/// 계좌의 수수료율로 수수료 · 세금 계산. 국내: 수수료 · 거래세 원 미만 버림, 미국: 수수료 (최소 수수료) + 매도 SEC 수수료 (센트 올림)
pub fn fee_quote(acc_id: &Value, code: &Value, side: &Value, qty: &Value, price: &Value) -> Value {
    let d = load();
    let acc = d["accounts"].as_array().and_then(|a| a.iter().find(|x| x["id"] == *acc_id).cloned());
    let (qty, price) = (f0(qty), f0(price));
    let amt = qty * price;
    let fx = fees_table();
    let ex = exchange_of(&vstr(code).to_uppercase());
    let Some(acc) = acc.filter(|_| amt > 0.0) else {
        return json!({"fee": 0.0, "tax": 0.0, "exch": ex, "note": "계좌 · 수량 · 가격을 먼저 넣어 주세요"});
    };
    let sell = vstr(side).to_uppercase() == "SELL";
    let (fee, tax, note);
    if ex == "US" {
        let rate = f0(&g(&acc, "us_rate"));
        let us_min = f0(&g(&acc, "us_min"));
        fee = if rate != 0.0 { pyround((amt * rate / 100.0).max(us_min), 2) } else { 0.0 };
        let sec = f0(&g(&fx, "sec_fee_per_million_usd"));
        tax = if sell && sec != 0.0 { (amt * sec / 1e6 * 100.0).ceil() / 100.0 } else { 0.0 };
        note = format!("수수료 {}%{}{}", py_g(rate, 4),
                       if us_min != 0.0 { format!(" (최소 ${})", py_g(us_min, 6)) } else { String::new() },
                       if sell && sec != 0.0 { format!(" · SEC 수수료 ${} / 100 만 달러", py_g(sec, 6)) } else { String::new() });
    } else {
        let rate = f0(&g(&acc, "kr_rate"));
        fee = (amt * rate / 100.0).floor();
        let tr = if sell {
            let t = or_obj(&g(&fx, "tax"));
            f0(&g(&t, if ex == "KOSDAQ" || ex == "KONEX" { "kosdaq" } else { "kospi" }))
        } else {
            0.0
        };
        tax = (amt * tr / 100.0).floor();
        note = format!("수수료 {}%{}", py_g(rate, 4), if sell { format!(" · {ex} 거래세 {}%", py_g(tr, 4)) } else { String::new() });
    }
    json!({"fee": fee, "tax": tax, "exch": ex, "note": note})
}

// ---------------------------------------------------------------- 계좌 · 매매 기록
pub fn load() -> Value {
    let mut d = json!({"accounts": [], "trades": []});
    if let Some(Value::Object(u)) = read_json_file(&pf_path()) {
        for (k, v) in u {
            d[k.as_str()] = v;
        }
    }
    if !truthy(&d["accounts"]) {
        d["accounts"] = json!([{"id": "main", "name": "기본 계좌", "broker": "", "kr_rate": 0.0, "us_rate": 0.0, "us_min": 0.0, "memo": ""}]);
    }
    let ids: Vec<Value> = d["accounts"].as_array().map(|a| a.iter().map(|x| x["id"].clone()).collect()).unwrap_or_default();
    let first = ids.first().cloned().unwrap_or(Value::Null);
    if let Some(ts) = d["trades"].as_array_mut() {
        for t in ts.iter_mut() {
            if !ids.contains(&g(t, "account")) {
                t["account"] = first.clone();
            }
        }
    }
    d
}

fn save(d: &Value) -> Result<(), String> {
    write_json_file(&pf_path(), d, true)
}

fn list(d: &Value, k: &str) -> Vec<Value> {
    d[k].as_array().cloned().unwrap_or_default()
}

/// 계좌 추가 · 고치기 (id 가 있으면 고침). 수수료율은 % 단위
pub fn account_save(a: &Value) -> Result<Value, String> {
    let mut d = load();
    let name = take_chars(py_strip(&str_or(&g(a, "name"))), 40);
    if name.is_empty() {
        return Err("계좌 이름을 넣어 주세요".into());
    }
    let id = or(&g(a, "id"), json!(rand_hex(8)));
    let acc = json!({"id": id, "name": name, "broker": take_chars(py_strip(&str_or(&g(a, "broker"))), 30),
        "kr_rate": f0(&g(a, "kr_rate")).max(0.0), "us_rate": f0(&g(a, "us_rate")).max(0.0),
        "us_min": f0(&g(a, "us_min")).max(0.0), "memo": take_chars(py_strip(&str_or(&g(a, "memo"))), 200)});
    let accs = list(&d, "accounts");
    if accs.iter().any(|x| x["name"] == json!(name) && x["id"] != acc["id"]) {
        return Err("같은 이름의 계좌가 있습니다".into());
    }
    if accs.iter().any(|x| x["id"] == acc["id"]) {
        d["accounts"] = json!(accs.into_iter().map(|x| if x["id"] == acc["id"] { acc.clone() } else { x }).collect::<Vec<_>>());
    } else {
        let used: Vec<Value> = list(&d, "trades").iter().map(|t| t["account"].clone()).collect();
        let main_used = used.contains(&json!("main"));
        let mut keep: Vec<Value> =
            accs.into_iter().filter(|x| !(x["id"] == json!("main") && !truthy(&g(x, "broker")) && !main_used)).collect();
        keep.push(acc.clone());
        d["accounts"] = json!(keep);
    }
    save(&d)?;
    Ok(acc)
}

pub fn account_del(acc_id: &Value) -> Result<Value, String> {
    let mut d = load();
    let n = list(&d, "trades").iter().filter(|t| t["account"] == *acc_id).count();
    if n > 0 {
        return Err(format!("이 계좌에 매매 기록 {n} 건이 있습니다. 기록을 먼저 지워 주세요"));
    }
    let accs = list(&d, "accounts");
    if accs.len() <= 1 {
        return Err("계좌는 하나 이상 있어야 합니다".into());
    }
    d["accounts"] = json!(accs.into_iter().filter(|x| x["id"] != *acc_id).collect::<Vec<_>>());
    save(&d)?;
    Ok(json!(true))
}

fn clean(t: &Value, accounts: &[Value]) -> Result<Value, String> {
    let side = if vstr(&getd(t, "side", json!("BUY"))).to_uppercase() == "SELL" { "SELL" } else { "BUY" };
    let code = py_strip(&vstr(&getd(t, "code", json!("")))).to_uppercase();
    if code.is_empty() {
        return Err("종목을 먼저 찾아 골라 주세요".into());
    }
    let market = if engine::is_kr(&code) { "KR" } else { "US" };
    let digits: String = vstr(&getd(t, "date", json!(""))).chars().filter(|c| c.is_ascii_digit()).take(8).collect();
    let date = if digits.is_empty() { ymd_now() } else { digits };
    if date.len() != 8 {
        return Err("날짜는 YYYY-MM-DD 꼴로 넣어 주세요".into());
    }
    let (qty, price) = (f0(&g(t, "qty")), f0(&g(t, "price")));
    if qty <= 0.0 || price <= 0.0 {
        return Err("수량과 가격은 0 보다 커야 합니다".into());
    }
    let acc = or(&g(t, "account"), accounts[0]["id"].clone());
    if !accounts.iter().any(|x| x["id"] == acc) {
        return Err("계좌를 골라 주세요".into());
    }
    Ok(json!({"id": or(&g(t, "id"), json!(rand_hex(10))), "account": acc, "code": code,
        "name": py_strip(&vstr(&or(&g(t, "name"), json!(code)))), "market": market, "date": date, "side": side, "qty": qty, "price": price,
        "fee": f0(&g(t, "fee")).max(0.0), "tax": f0(&g(t, "tax")).max(0.0), "memo": take_chars(py_strip(&str_or(&g(t, "memo"))), 200)}))
}

pub fn add(t: &Value) -> Result<Value, String> {
    let mut d = load();
    let t = clean(t, &list(&d, "accounts"))?;
    let mut ts: Vec<Value> = list(&d, "trades").into_iter().filter(|x| x["id"] != t["id"]).collect();
    ts.push(t.clone());
    d["trades"] = json!(ts);
    save(&d)?;
    Ok(t)
}

pub fn remove(tid: &Value) -> Result<Value, String> {
    let mut d = load();
    let ts = list(&d, "trades");
    let n = ts.len();
    let keep: Vec<Value> = ts.into_iter().filter(|x| x["id"] != *tid).collect();
    let k = keep.len();
    d["trades"] = json!(keep);
    save(&d)?;
    Ok(json!(n - k))
}

fn cost(t: &Value) -> f64 {
    t.get("fee").and_then(|v| v.as_f64()).unwrap_or(0.0) + t.get("tax").and_then(|v| v.as_f64()).unwrap_or(0.0)
}

fn sort_trades(ts: &mut [Value]) {
    ts.sort_by(|a, b| (vstr(&a["date"]), a["side"] != json!("BUY")).cmp(&(vstr(&b["date"]), b["side"] != json!("BUY"))));
}

fn fv(t: &Value, k: &str) -> f64 {
    t[k].as_f64().unwrap_or(0.0)
}

/// 종목별 보유 수량 · 평단 · 실현 손익 (날짜 · 매수 먼저 순)
fn positions(trades: &[Value]) -> Vec<Map<String, Value>> {
    let mut ts = trades.to_vec();
    sort_trades(&mut ts);
    let mut out: Vec<Map<String, Value>> = Vec::new();
    for t in &ts {
        let i = match out.iter().position(|p| p["code"] == t["code"]) {
            Some(i) => i,
            None => {
                let mut p = Map::new();
                for (k, v) in [("code", t["code"].clone()), ("name", t["name"].clone()), ("market", t["market"].clone()), ("qty", json!(0.0)),
                               ("avg", json!(0.0)), ("realized", json!(0.0)), ("bought", json!(0.0)), ("n", json!(0)), ("first", t["date"].clone())] {
                    p.insert(k.into(), v);
                }
                out.push(p);
                out.len() - 1
            }
        };
        let p = &mut out[i];
        if truthy(&t["name"]) {
            p.insert("name".into(), t["name"].clone());
        }
        let n = p["n"].as_i64().unwrap_or(0) + 1;
        p.insert("n".into(), json!(n));
        let (pq, pa) = (p["qty"].as_f64().unwrap_or(0.0), p["avg"].as_f64().unwrap_or(0.0));
        if t["side"] == json!("BUY") {
            let q = pq + fv(t, "qty");
            p.insert("avg".into(), json!((pa * pq + fv(t, "price") * fv(t, "qty") + cost(t)) / q));
            p.insert("qty".into(), json!(q));
            let b = p["bought"].as_f64().unwrap_or(0.0) + fv(t, "price") * fv(t, "qty") + cost(t);
            p.insert("bought".into(), json!(b));
        } else {
            let sq = fv(t, "qty").min(pq);
            let r = p["realized"].as_f64().unwrap_or(0.0) + (fv(t, "price") - pa) * sq - cost(t);
            p.insert("realized".into(), json!(r));
            let mut q = pq - sq;
            if q <= 1e-9 {
                q = 0.0;
                p.insert("avg".into(), json!(0.0));
            }
            p.insert("qty".into(), json!(q));
        }
    }
    out
}

fn quotes_all(codes: &[String]) -> (HashMap<String, Value>, String) {
    let mut px = HashMap::new();
    let mut err = String::new();
    let kr: Vec<String> = codes.iter().filter(|c| engine::is_kr(c)).cloned().collect();
    let usc: Vec<String> = codes.iter().filter(|c| !engine::is_kr(c)).cloned().collect();
    if !kr.is_empty() {
        match live::quotes(&kr) {
            Ok(v) => {
                for q in v {
                    px.insert(vstr(&q["code"]), q);
                }
            }
            Err(e) => err = format!("국내 시세: {}", err_msg(&e)),
        }
    }
    if !usc.is_empty() {
        match us::us_quotes(&usc) {
            Ok(v) => {
                for q in v {
                    px.insert(vstr(&q["code"]), q);
                }
            }
            Err(e) => {
                let m = format!("미국 시세: {}", err_msg(&e));
                err = if err.is_empty() { m } else { format!("{err} · {m}") };
            }
        }
    }
    (px, err)
}

fn totals(pos: &mut [Map<String, Value>], px: &HashMap<String, Value>) -> Value {
    let mut tot: Vec<(&str, f64, f64, f64)> = vec![("KR", 0.0, 0.0, 0.0), ("US", 0.0, 0.0, 0.0)]; // 원가, 평가, 실현
    for p in pos.iter_mut() {
        let q = px.get(&vstr(&p["code"])).cloned().unwrap_or(json!({}));
        p.insert("price".into(), get(&q, "price"));
        p.insert("pct_day".into(), get(&q, "pct"));
        let (qty, avg) = (p["qty"].as_f64().unwrap_or(0.0), p["avg"].as_f64().unwrap_or(0.0));
        let m = tot.iter().position(|x| json!(x.0) == p["market"]);
        if let (true, Some(price)) = (qty > 0.0, p["price"].as_f64().filter(|x| *x != 0.0)) {
            let (c, e) = (avg * qty, price * qty);
            p.insert("cost".into(), json!(c));
            p.insert("eval".into(), json!(e));
            p.insert("pl".into(), json!(e - c));
            p.insert("pl_pct".into(), if avg != 0.0 { json!((price / avg - 1.0) * 100.0) } else { Value::Null });
            if let Some(m) = m {
                tot[m].1 += c;
                tot[m].2 += e;
            }
        }
        if let Some(m) = m {
            tot[m].3 += p["realized"].as_f64().unwrap_or(0.0);
        }
    }
    let mut out = Map::new();
    for (k, c, e, r) in tot {
        out.insert(k.into(), json!({"cost": c, "eval": e, "realized": r, "pl": e - c,
                                    "pl_pct": if c != 0.0 { json!((e / c - 1.0) * 100.0) } else { Value::Null }}));
    }
    Value::Object(out)
}

/// 보유 종목 현재가 · 평가 손익 (국내 = 원, 미국 = 달러 따로). acc_id 가 없으면 모든 계좌 합계 + 계좌별 합계
pub fn summary(acc_id: &Value) -> Value {
    let d = load();
    let all = list(&d, "trades");
    let trades: Vec<Value> = all.iter().filter(|t| !truthy(acc_id) || t["account"] == *acc_id).cloned().collect();
    let mut pos = positions(&trades);
    let mut per_pos: Vec<(Value, usize, _)> = list(&d, "accounts")
        .iter()
        .map(|a| {
            let at: Vec<Value> = all.iter().filter(|t| t["account"] == a["id"]).cloned().collect();
            (a["id"].clone(), at.len(), positions(&at))
        })
        .collect();
    // 시세는 모든 계좌의 보유 종목으로 받는다 (2026-12-12 검토 P2: 한 계좌를 고르면 다른 계좌 평가액이 0 이 되던 것)
    let mut cs = std::collections::BTreeSet::new();
    for p in pos.iter().chain(per_pos.iter().flat_map(|x| x.2.iter())) {
        if p["qty"].as_f64().unwrap_or(0.0) > 0.0 {
            cs.insert(vstr(&p["code"]));
        }
    }
    let codes: Vec<String> = cs.into_iter().collect();
    let (px, err) = quotes_all(&codes);
    let tot = totals(&mut pos, &px);
    let per: Vec<Value> = per_pos
        .iter_mut()
        .map(|(id, n, pp)| json!({"id": id, "n": n, "total": totals(pp, &px)}))
        .collect();
    let mut tr = trades.clone();
    tr.sort_by(|a, b| (vstr(&b["date"]), vstr(&b["id"])).cmp(&(vstr(&a["date"]), vstr(&a["id"]))));
    json!({"accounts": d["accounts"], "per_account": per, "account": if truthy(acc_id) { acc_id.clone() } else { json!("") },
           "positions": pos.into_iter().map(Value::Object).collect::<Vec<_>>(), "trades": tr, "total": tot,
           "time": now_fmt("%H:%M:%S"), "error": err, "path": path_str(&pf_path()), "fees": fees_table()})
}

// ---------------------------------------------------------------- 주문 계산 칸 (계산 · 기록만, 주문은 증권사 앱에서)
/// 계좌 목록만 (시세를 받지 않음 - 주문 계산 칸의 계좌 고르기)
pub fn accounts() -> Value {
    load()["accounts"].clone()
}

/// 주문 계산 칸 [미리계산]: 금액 · 수수료 · 세금 · 결제 금액과 이 계좌의 보유 수량 · 평단 (전 → 뒤), 매도 실현 손익 (추정).
/// 계산만 한다 - 주문을 내지 않는다 (실제 주문은 증권사 앱에서). 파이썬 order_preview 와 같은 식
pub fn order_preview(acc_id: &Value, code: &Value, side: &Value, qty: &Value, price: &Value) -> Value {
    let d = load();
    let accs = list(&d, "accounts");
    let mut acc_id = acc_id.clone();
    if !accs.iter().any(|x| g(x, "id") == acc_id) {
        // 모르는 계좌 → 첫 계좌 (계좌가 없으면 수수료 · 세금 0, 금액만)
        acc_id = accs.first().map(|x| g(x, "id")).unwrap_or(Value::Null);
    }
    let code = py_strip(&vstr(code)).to_uppercase();
    let sell = vstr(side).to_uppercase() == "SELL";
    let sd = json!(if sell { "SELL" } else { "BUY" });
    let (qty, price) = (f0(qty), f0(price));
    let fq = fee_quote(&acc_id, &json!(code), &sd, &json!(qty), &json!(price));
    let amt = qty * price;
    let mine: Vec<Value> = list(&d, "trades").into_iter().filter(|t| g(t, "account") == acc_id && g(t, "code") == json!(code)).collect();
    let (h0, a0) = positions(&mine)
        .into_iter()
        .next()
        .map(|p| (p["qty"].as_f64().unwrap_or(0.0), p["avg"].as_f64().unwrap_or(0.0)))
        .unwrap_or((0.0, 0.0));
    let cost = fv(&fq, "fee") + fv(&fq, "tax");
    let mut realized = Value::Null;
    let (h1, a1, net);
    if sell {
        let sq = qty.min(h0);
        h1 = h0 - sq;
        a1 = if h1 > 1e-9 { a0 } else { 0.0 };
        if sq > 0.0 {
            realized = json!((price - a0) * sq - cost);
        }
        net = amt - cost;
    } else {
        h1 = h0 + qty;
        a1 = if h1 > 0.0 { (a0 * h0 + amt + cost) / h1 } else { 0.0 };
        net = amt + cost;
    }
    let note = if truthy(&acc_id) { g(&fq, "note") } else { json!("계좌가 없어 수수료 · 세금 없이 계산 (포트폴리오에서 계좌를 만들면 함께 계산)") };
    let or_none = |x: f64| if x != 0.0 { json!(x) } else { Value::Null }; // 파이썬 x or None
    json!({"account": acc_id, "code": code, "side": sd, "qty": qty, "price": price, "amount": amt, "fee": g(&fq, "fee"),
           "tax": g(&fq, "tax"), "net": net, "exch": g(&fq, "exch"), "note": note, "hold_before": h0, "avg_before": or_none(a0),
           "hold_after": h1, "avg_after": or_none(a1), "realized": realized, "over": sell && qty > h0 + 1e-9})
}

// ---------------------------------------------------------------- 날짜별 가격 · 손익 이력
fn day_shift(ymd: &str, days: i64) -> Result<String, String> {
    let d = chrono::NaiveDate::parse_from_str(ymd, "%Y%m%d").map_err(|_| format!("time data '{ymd}' does not match format '%Y%m%d'"))?;
    Ok((d - chrono::TimeDelta::days(days)).format("%Y%m%d").to_string())
}

/// 일별 종가 {YYYYMMDD: 종가} (국내 = 원, 미국 = 달러)
fn closes(code: &str, start: &str, end: Option<&str>) -> Result<Vec<(String, f64)>, String> {
    let end = end.map(str::to_string).unwrap_or_else(ymd_now);
    if engine::is_kr(code) {
        return Ok(engine::fetch_ohlcv(code, start, &end)?.into_iter().map(|(k, v)| (k, v.close as f64)).collect());
    }
    let rows = net::get_json(&us::us_day_url(code, start, &end), 15)?;
    let mut out: Vec<(String, f64)> = Vec::new();
    for r in rows.as_array().cloned().unwrap_or_default() {
        if truthy(&g(&r, "closePrice")) {
            let k = vstr(&r["localDate"]);
            let v = pyfloat(&r["closePrice"]).ok_or_else(|| format!("ValueError: could not convert string to float: '{}'", vstr(&r["closePrice"])))?;
            match out.iter_mut().find(|x| x.0 == k) {
                Some(x) => x.1 = v,
                None => out.push((k, v)),
            }
        }
    }
    Ok(out)
}

/// 매매 기록 기본 가격: 오늘이면 현재가, 지난 날이면 그날 (휴장이면 그 전 거래일) 종가
pub fn price_at(code: &Value, date: &Value) -> Result<Value, String> {
    let code = vstr(code).to_uppercase();
    let digits: String = str_or(date).chars().filter(|c| c.is_ascii_digit()).take(8).collect();
    let date = if digits.is_empty() { ymd_now() } else { digits };
    if date >= ymd_now() {
        let (px, _) = quotes_all(&[code.clone()]);
        if let Some(p) = px.get(&code).map(|q| q["price"].clone()).filter(truthy) {
            return Ok(json!({"price": p, "date": date, "kind": "현재가"}));
        }
    }
    let c = closes(&code, &day_shift(&date, 12)?, Some(&date))?;
    let mut ks: Vec<&(String, f64)> = c.iter().filter(|x| x.0 <= date).collect();
    ks.sort_by(|a, b| a.0.cmp(&b.0));
    match ks.last() {
        Some((k, v)) => Ok(json!({"price": v, "date": k, "kind": "종가"})),
        None => Err(format!("{code} 의 {date} 가격을 찾지 못했습니다")),
    }
}

/// 매매 기록과 일별 종가로 날마다 다시 계산한 손익 이력 (시장별).
/// pl = 평가 금액 - 보유 원가 + 누적 실현 손익 (수수료 · 세금 반영) = 처음부터 그날까지의 총 손익
pub fn history(acc_id: &Value) -> Result<Value, String> {
    let d = load();
    let mut trades: Vec<Value> = list(&d, "trades").into_iter().filter(|t| !truthy(acc_id) || t["account"] == *acc_id).collect();
    sort_trades(&mut trades);
    let mut out = Map::new();
    for mk in ["KR", "US"] {
        let tr: Vec<&Value> = trades.iter().filter(|t| t["market"] == json!(mk)).collect();
        if tr.is_empty() {
            continue;
        }
        let start = vstr(&tr[0]["date"]);
        let mut codes: Vec<String> = tr.iter().map(|t| vstr(&t["code"])).collect();
        codes.sort();
        codes.dedup();
        let px: Vec<Vec<(String, f64)>> = par_map(&codes, 6, |c| closes(c, &start, None)).into_iter().collect::<Result<_, _>>()?;
        let mut days: Vec<String> = px.iter().flat_map(|v| v.iter().map(|x| x.0.clone())).filter(|k| *k >= start).collect();
        days.sort();
        days.dedup();
        let mut last: HashMap<String, f64> = HashMap::new();
        let mut pos: Vec<(String, f64, f64)> = Vec::new(); // 코드, 수량, 평단 (처음 나온 차례)
        let (mut k, mut realized) = (0usize, 0.0f64);
        let mut rows = Vec::new();
        for day in &days {
            while k < tr.len() && vstr(&tr[k]["date"]) <= *day {
                let t = tr[k];
                k += 1;
                let code = vstr(&t["code"]);
                let i = match pos.iter().position(|p| p.0 == code) {
                    Some(i) => i,
                    None => {
                        pos.push((code, 0.0, 0.0));
                        pos.len() - 1
                    }
                };
                let p = &mut pos[i];
                if t["side"] == json!("BUY") {
                    let q = p.1 + fv(t, "qty");
                    p.2 = (p.2 * p.1 + fv(t, "price") * fv(t, "qty") + cost(t)) / q;
                    p.1 = q;
                } else {
                    let sq = fv(t, "qty").min(p.1);
                    realized += (fv(t, "price") - p.2) * sq - cost(t);
                    p.1 -= sq;
                    if p.1 <= 1e-9 {
                        p.1 = 0.0;
                        p.2 = 0.0;
                    }
                }
            }
            for (ci, c) in codes.iter().enumerate() {
                if let Some(x) = px[ci].iter().find(|x| x.0 == *day) {
                    last.insert(c.clone(), x.1);
                }
            }
            let ev = pysum(pos.iter().map(|(c, q, a)| q * last.get(c).copied().unwrap_or(*a)));
            let cst = pysum(pos.iter().map(|(_, q, a)| q * a));
            rows.push(json!({"d": day, "eval": pyround(ev, 2), "cost": pyround(cst, 2), "realized": pyround(realized, 2),
                             "pl": pyround(ev - cst + realized, 2)}));
        }
        out.insert(mk.into(), json!(rows));
    }
    Ok(Value::Object(out))
}

pub fn trades_of(code: &Value) -> Value {
    let code = json!(vstr(code).to_uppercase());
    let mut ts: Vec<Value> = list(&load(), "trades").into_iter().filter(|t| t["code"] == code).collect();
    sort_trades(&mut ts);
    json!(ts)
}
