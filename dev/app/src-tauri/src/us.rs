//! 미국 시장 · 시장 지도 · 업종 수급 · 종목 찾기 (sfm_us.py 를 옮김) - 네이버 금융 공개 시세.
use crate::engine;
use crate::net;
use crate::py::*;
use serde_json::{json, Map, Value};
use std::collections::HashSet;

const US_RT: &str = "https://polling.finance.naver.com/api/realtime/worldstock/stock/";
const US_IDX: &str = "https://polling.finance.naver.com/api/realtime/worldstock/index/.IXIC,.DJI,.INX,.SOX";
const KR_GROUPS: &str = "https://m.stock.naver.com/api/stocks/industry?page=1&pageSize=100";
const SEARCH: &str = "https://ac.stock.naver.com/ac?q=";
const DEFAULT_WATCH: [&str; 8] = ["AAPL.O", "NVDA.O", "MSFT.O", "AMZN.O", "GOOGL.O", "META.O", "AVGO.O", "TSLA.O"];

/// 미국 종목 일봉 주소 (계좌 손익 이력도 씀)
pub fn us_day_url(code: &str, start: &str, end: &str) -> String {
    format!("https://api.stock.naver.com/chart/foreign/item/{}/day?startDateTime={start}0000&endDateTime={end}2359", quote(code))
}

/// TRBC 경제 섹터 (업종 코드 앞 두 자리)
fn sector(k: &str) -> &'static str {
    match k {
        "50" => "에너지", "51" => "소재", "52" => "산업재", "53" => "경기소비재", "54" => "필수소비재", "55" => "금융",
        "56" => "헬스케어", "57" | "58" => "기술", "59" => "유틸리티", "60" => "부동산", "61" => "정부 기관",
        "62" => "교육", _ => "기타",
    }
}

fn sector_en(s: &str) -> String {
    match s {
        "에너지" => "Energy", "소재" => "Materials", "산업재" => "Industrials", "경기소비재" => "Consumer Cyclicals",
        "필수소비재" => "Consumer Non-Cyclicals", "금융" => "Financials", "헬스케어" => "Healthcare", "기술" => "Technology",
        "유틸리티" => "Utilities", "부동산" => "Real Estate", "정부 기관" => "Government", "교육" => "Academic", "기타" => "Other",
        other => return other.to_string(),
    }
    .to_string()
}

fn g(r: &Value, k: &str) -> Value {
    r.get(k).cloned().unwrap_or(Value::Null)
}

/// 파이썬 _f: float(str(x).replace(",", "")), 실패하면 None
fn f(v: &Value) -> Option<f64> {
    pyfloat_c(v)
}

/// 파이썬 _raw: k + "Raw" 값이 있으면 그것, 없으면 k 값
fn raw(r: &Value, k: &str) -> Value {
    let v = g(r, &format!("{k}Raw"));
    fopt(f(if v.is_null() { &r[k] } else { &v }))
}

fn arr(v: &Value) -> Vec<Value> {
    v.as_array().cloned().unwrap_or_default()
}

fn t19(r: &Value) -> String {
    take_chars(&str_get(r, "localTradedAt"), 19).replace('T', " ")
}

// ---------------------------------------------------------------- 미국 시세
pub fn us_watch_list() -> Value {
    let s = engine::load_settings();
    or(&g(&s, "us_watch"), json!(DEFAULT_WATCH))
}

/// 시간외 (프리마켓 · 애프터마켓) 가격
fn over(o: &Value) -> Value {
    if !o.is_object() || !truthy(&g(o, "overPrice")) {
        return Value::Null;
    }
    let ts = g(o, "tradingSessionType");
    let typ = if ts.is_object() { g(&ts, "text") } else { ts };
    json!({"type": typ, "price": fopt(f(&g(o, "overPrice"))), "pct": fopt(f(&g(o, "fluctuationsRatio"))), "time": t19(o)})
}

pub fn us_quotes(codes: &[String]) -> Result<Vec<Value>, String> {
    if codes.is_empty() {
        return Ok(vec![]);
    }
    let d = net::get_json(&format!("{US_RT}{}", codes.join(",")), 10)?;
    Ok(arr(&getd(&d, "datas", json!([])))
        .iter()
        .map(|r| {
            let ex = or_obj(&g(r, "stockExchangeType"));
            json!({"code": g(r, "reutersCode"), "symbol": g(r, "symbolCode"), "name": g(r, "stockName"),
                "price": raw(r, "closePrice"), "chg": raw(r, "compareToPreviousClosePrice"),
                "pct": raw(r, "fluctuationsRatio"), "open": raw(r, "openPrice"),
                "high": raw(r, "highPrice"), "low": raw(r, "lowPrice"),
                "volume": raw(r, "accumulatedTradingVolume"), "status": g(r, "marketStatus"),
                "exchange": g(&ex, "name"), "time": t19(r), "over": over(&g(r, "overMarketPriceInfo"))})
        })
        .collect())
}

pub fn us_indices() -> Result<Vec<Value>, String> {
    let d = net::get_json(US_IDX, 10)?;
    Ok(arr(&getd(&d, "datas", json!([])))
        .iter()
        .map(|r| {
            json!({"code": g(r, "reutersCode"), "name": g(r, "indexName"), "price": raw(r, "closePrice"),
                   "chg": raw(r, "compareToPreviousClosePrice"), "pct": raw(r, "fluctuationsRatio"), "status": g(r, "marketStatus")})
        })
        .collect())
}

pub fn us_snapshot() -> Value {
    let watch = us_watch_list();
    let mut out = Map::new();
    out.insert("time".into(), json!(now_fmt("%H:%M:%S")));
    out.insert("indices".into(), json!([]));
    out.insert("quotes".into(), json!([]));
    out.insert("watch".into(), watch.clone());
    match us_indices() {
        Ok(v) => {
            out.insert("indices".into(), Value::Array(v));
        }
        Err(e) => {
            out.insert("error".into(), json!(e));
        }
    }
    let codes: Vec<String> = arr(&watch).iter().map(vstr).collect();
    match us_quotes(&codes) {
        Ok(v) => {
            let q: Vec<Value> = codes.iter().filter_map(|c| v.iter().rev().find(|x| vstr(&x["code"]) == *c).cloned()).collect();
            out.insert("quotes".into(), Value::Array(q));
        }
        Err(e) => {
            out.insert("error".into(), json!(e));
        }
    }
    Value::Object(out)
}

pub fn us_chart(code: &str, days: i64) -> Result<Value, String> {
    let days = days.clamp(1, 3650);   // 아주 큰 값이면 날짜 계산이 넘쳐 '내부 오류' (2026-12-13 검토 R10)
    let end = kst_fmt("%Y%m%d", 0);
    let start = kst_fmt("%Y%m%d", days);
    let bars = net::cached(&format!("us|day:{code}:{days}"), 300, || {
        let rows = net::get_json(&us_day_url(code, &start, &end), 15)?;
        Ok(Value::Array(
            arr(&rows)
                .iter()
                .map(|r| json!({"t": r["localDate"], "o": r["openPrice"], "h": r["highPrice"], "l": r["lowPrice"],
                                "c": r["closePrice"], "v": r["accumulatedTradingVolume"]}))
                .collect(),
        ))
    })?;
    let c: Vec<f64> = arr(&bars).iter().map(|b| as_f(&b["c"]).unwrap_or(0.0)).collect();
    let rd = |xs: Vec<Option<f64>>| Value::Array(xs.into_iter().map(|x| fopt(x.map(|v| pyround(v, 3)))).collect());
    Ok(json!({"code": code, "bars": bars, "ma20": rd(engine::sma(&c, 20)), "ma60": rd(engine::sma(&c, 60))}))
}

/// 종목 찾기 (국내 · 미국): 이름 · 코드
pub fn us_search(q: &str) -> Result<Value, String> {
    let q = py_strip(q);
    if q.is_empty() {
        return Ok(json!([]));
    }
    let d = net::get_json(&format!("{SEARCH}{}&target=stock", quote(q)), 10)?;
    Ok(Value::Array(
        arr(&getd(&d, "items", json!([])))
            .iter()
            .filter(|it| it.get("category").and_then(|c| c.as_str()) == Some("stock"))
            .take(12)
            .map(|it| json!({"code": g(it, "reutersCode"), "symbol": g(it, "code"), "name": g(it, "name"),
                             "market": g(it, "typeName"), "nation": g(it, "nationCode")}))
            .collect(),
    ))
}

/// dict.fromkeys(xs) - 처음 나온 차례로 겹침 없애기
fn uniq(xs: &[Value]) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::new();
    for x in xs {
        if !out.contains(x) {
            out.push(x.clone());
        }
    }
    out
}

/// 관심 미국 종목 저장 (설정 잠금은 부르는 쪽에서)
pub fn us_watch_set(codes: &[Value]) -> Result<Value, String> {
    let mut s = engine::load_settings();
    let w: Vec<Value> = uniq(codes).into_iter().filter(truthy).collect();
    s["us_watch"] = json!(w);
    engine::save_settings(&s)?;
    Ok(s["us_watch"].clone())
}

// ---------------------------------------------------------------- 시장 지도
fn us_list(n: usize) -> Vec<Value> {
    let pages = ((n + 99) / 100).max(1);
    let mut jobs: Vec<(&str, usize)> = Vec::new();
    for ex in ["NASDAQ", "NYSE"] {
        for p in 1..=pages {
            jobs.push((ex, p));
        }
    }
    jobs.push(("AMEX", 1));
    let rows: Vec<Value> = par_map(&jobs, 8, |(ex, p)| {
        net::get_json(&format!("https://api.stock.naver.com/stock/exchange/{ex}/marketValue?page={p}&pageSize=100"), 15)
            .map(|d| arr(&getd(&d, "stocks", json!([]))))
            .unwrap_or_default()
    })
    .into_iter()
    .flatten()
    .collect();
    let mut seen: HashSet<String> = HashSet::new();
    let mut out: Vec<(f64, Value)> = Vec::new();
    for r in &rows {
        let code = g(r, "reutersCode");
        let cap = f(&g(r, "marketValueRaw"));
        if !truthy(&code) || seen.contains(&vstr(&code)) || cap.map_or(true, |c| c == 0.0) {
            continue;
        }
        let cap = cap.unwrap();
        seen.insert(vstr(&code));
        let ind = or_obj(&g(r, "industryCodeType"));
        let k = str_or(&or(&g(&ind, "code"), g(r, "reutersIndustryCode")));
        let sec = sector(&take_chars(&k, 2));
        out.push((cap, json!({"code": code, "symbol": g(r, "symbolCode"), "name": g(r, "stockName"),
            "cap": cap, "pct": raw(r, "fluctuationsRatio"), "price": raw(r, "closePrice"), "value": fopt(f(&g(r, "accumulatedTradingValueRaw"))),
            "group": sec, "group_en": sector_en(sec), "sub": or(&g(&ind, "industryGroupKor"), json!("")),
            "time": take_chars(&str_get(r, "localTradedAt"), 16).replace('T', " "), "status": g(r, "marketStatus")})));
    }
    out.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
    out.into_iter().take(n).map(|x| x.1).collect()
}

fn kr_list(market: &str, n: usize) -> Result<Vec<Value>, String> {
    let groups = arr(&getd(&net::get_json(KR_GROUPS, 15)?, "groups", json!([])));
    let mut jobs: Vec<(Value, Value, i64)> = Vec::new();
    for gr in &groups {
        let tc = as_i(&or(&g(gr, "totalCount"), json!(0))).unwrap_or(0);
        for p in 1..=((tc + 99).div_euclid(100)) {
            jobs.push((gr["no"].clone(), gr["name"].clone(), p));
        }
    }
    let rows: Vec<(Value, Value)> = par_map(&jobs, 12, |(no, name, p)| {
        let rows = net::get_json(&format!("https://m.stock.naver.com/api/stocks/industry/{}?page={p}&pageSize=100", vstr(no)), 15)
            .map(|d| arr(&getd(&d, "stocks", json!([]))))
            .unwrap_or_default();
        rows.into_iter().map(|r| (name.clone(), r)).collect::<Vec<_>>()
    })
    .into_iter()
    .flatten()
    .collect();
    let want: &[&str] = match market {
        "kospi" => &["0"],
        "kosdaq" => &["1"],
        _ => &["0", "1"],
    };
    let mut seen: HashSet<String> = HashSet::new();
    let mut out: Vec<(f64, Value)> = Vec::new();
    for (name, r) in &rows {
        let code = g(r, "itemCode");
        let sosok = vstr(&g(r, "sosok"));
        if !truthy(&code) || seen.contains(&vstr(&code)) || !want.contains(&sosok.as_str()) || getd(r, "stockEndType", json!("stock")) != json!("stock") {
            continue;
        }
        let has_raw = truthy(&g(r, "marketValueRaw"));
        let cap = f(&or(&g(r, "marketValueRaw"), g(r, "marketValue")));
        let Some(cap) = cap.filter(|c| *c != 0.0) else { continue };
        seen.insert(vstr(&code));
        let cap = cap * if has_raw { 1.0 } else { 1e8 };
        out.push((cap, json!({"code": code, "symbol": code, "name": g(r, "stockName"), "cap": cap,
            "pct": raw(r, "fluctuationsRatio"), "price": raw(r, "closePrice"), "value": fopt(f(&g(r, "accumulatedTradingValueRaw"))),
            "group": name, "group_en": name, "sub": if sosok == "0" { "코스피" } else { "코스닥" },
            "time": slice_chars(&str_get(r, "localTradedAt"), 11, 16), "status": g(r, "marketStatus")})));
    }
    out.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
    Ok(out.into_iter().take(n).map(|x| x.1).collect())
}

/// 국내 모든 종목 (시가총액 큰 순서) - 전투력 상황판의 대상 고르기 (파이썬 sfm_power.base)
pub fn kr_every() -> Result<Value, String> {
    net::cached("us|power", 60, || Ok(Value::Array(kr_list("kr", 100000)?)))
}

/// 시장 지도 자료: 묶음 (섹터 · 업종) 마다 종목 [시가총액, 등락률]
pub fn market_map(market: &str, n: i64) -> Result<Value, String> {
    let n = n.clamp(30, 500) as usize;
    let market = if ["us", "kospi", "kosdaq", "kr"].contains(&market) { market } else { "us" };
    let stocks = net::cached(&format!("us|map:{market}:{n}"), 50, || {
        Ok(Value::Array(if market == "us" { us_list(n) } else { kr_list(market, n)? }))
    })?;
    let stocks = arr(&stocks);
    let mut groups: Vec<(String, Map<String, Value>, Vec<Value>, f64, f64)> = Vec::new(); // 이름, 머리, 종목, 시총 합, 대금 합
    for s in &stocks {
        let gname = vstr(&s["group"]);
        let i = match groups.iter().position(|x| x.0 == gname) {
            Some(i) => i,
            None => {
                let mut m = Map::new();
                m.insert("name".into(), s["group"].clone());
                m.insert("name_en".into(), s["group_en"].clone());
                groups.push((gname, m, Vec::new(), 0.0, 0.0));
                groups.len() - 1
            }
        };
        let gr = &mut groups[i];
        gr.3 += s["cap"].as_f64().unwrap_or(0.0);
        gr.4 += s["value"].as_f64().filter(|v| *v != 0.0).unwrap_or(0.0);
        gr.2.push(s.clone());
    }
    groups.sort_by(|a, b| b.3.partial_cmp(&a.3).unwrap_or(std::cmp::Ordering::Equal));
    let pc = |x: &Value| x["pct"].as_f64().filter(|v| *v != 0.0).unwrap_or(0.0);
    let gl: Vec<Value> = groups
        .into_iter()
        .map(|(_, mut m, st, cap, val)| {
            let w = pysum(st.iter().map(|x| pc(x) * x["cap"].as_f64().unwrap_or(0.0)));
            m.insert("cap".into(), json!(cap));
            m.insert("stocks".into(), Value::Array(st));
            m.insert("value".into(), json!(val));
            m.insert("pct".into(), if cap != 0.0 { fnum(pyround(w / cap, 2)) } else { Value::Null });
            Value::Object(m)
        })
        .collect();
    let tot = pysum(stocks.iter().map(|s| s["cap"].as_f64().unwrap_or(0.0)));
    let tot = if tot == 0.0 { 1.0 } else { tot };
    let up = stocks.iter().filter(|s| pc(s) > 0.0).count();
    let down = stocks.iter().filter(|s| pc(s) < 0.0).count();
    let w = pysum(stocks.iter().map(|s| pc(s) * s["cap"].as_f64().unwrap_or(0.0)));
    Ok(json!({"market": market, "time": now_fmt("%H:%M:%S"), "count": stocks.len(), "groups": gl,
              "up": up, "down": down, "pct": pyround(w / tot, 2)}))
}

/// 업종 수급: 국내 종목들의 최근 days 일 외국인 · 기관 · 개인 순매수 금액 (순매수 수량 x 그날 종가, 원) 합계
pub fn sector_flow(codes: &[Value], days: i64) -> Value {
    let days = days.clamp(1, 20);
    let codes: Vec<String> = codes.iter().map(vstr).filter(|c| engine::is_kr(c)).take(20).collect();
    let res = par_map(&codes, 8, |code| {
        let rows = match net::get_json(&format!("https://m.stock.naver.com/api/stock/{code}/trend?pageSize={days}"), 10) {
            Ok(v) => arr(&v).into_iter().take(days as usize).collect::<Vec<_>>(),
            Err(e) => return (code.clone(), json!({"error": err_msg(&e)})),
        };
        let (mut fs, mut is, mut ps) = (0.0, 0.0, 0.0);
        for r in &rows {
            let px = f(&g(r, "closePrice")).filter(|v| *v != 0.0).unwrap_or(0.0);
            fs += f(&g(r, "foreignerPureBuyQuant")).filter(|v| *v != 0.0).unwrap_or(0.0) * px;
            is += f(&g(r, "organPureBuyQuant")).filter(|v| *v != 0.0).unwrap_or(0.0) * px;
            ps += f(&g(r, "individualPureBuyQuant")).filter(|v| *v != 0.0).unwrap_or(0.0) * px;
        }
        let from = rows.last().map(|r| r["bizdate"].clone()).unwrap_or(json!(""));
        let to = rows.first().map(|r| r["bizdate"].clone()).unwrap_or(json!(""));
        (code.clone(), json!({"f": fs, "i": is, "p": ps, "from": from, "to": to}))
    });
    let mut per = Map::new();
    for (c, v) in res {
        per.insert(c, v);
    }
    let ok: Vec<&Value> = per.values().filter(|v| v.get("f").is_some()).collect();
    let mut tot = Map::new();
    for k in ["f", "i", "p"] {
        tot.insert(k.into(), json!(pysum(ok.iter().map(|v| v[k].as_f64().unwrap_or(0.0)))));
    }
    let froms: Vec<String> = ok.iter().filter(|v| truthy(&v["from"])).map(|v| vstr(&v["from"])).collect();
    let tos: Vec<String> = ok.iter().filter(|v| truthy(&v["to"])).map(|v| vstr(&v["to"])).collect();
    json!({"days": days, "per": Value::Object(per.clone()), "total": Value::Object(tot), "n": ok.len(),
           "from": froms.iter().min().cloned().unwrap_or_default(), "to": tos.iter().max().cloned().unwrap_or_default()})
}

/// 관심 업종 (고정) 목록 읽기 · 저장 (설정 잠금은 부르는 쪽에서)
pub fn sector_fav(names: &Value) -> Result<Value, String> {
    let mut s = engine::load_settings();
    if !names.is_null() {
        let v: Vec<Value> = uniq(&names.as_array().cloned().unwrap_or_default())
            .iter()
            .map(|x| json!(take_chars(&vstr(x), 40)))
            .take(50)
            .collect();
        s["fav_sectors"] = json!(v);
        engine::save_settings(&s)?;
    }
    Ok(getd(&s, "fav_sectors", json!([])))
}
