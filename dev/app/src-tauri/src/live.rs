//! 장중 감시 (sfm_live.py 를 옮김) - 실시간 현재가 · 지수 · 분봉 (1 · 3 · 5 · 10 · 30 분) · 분봉 추세 / 타점.
//! 자료 출처: 네이버 금융 공개 시세 (증권사 키 없이, 약 7 초 주기로 바뀜).
use crate::engine;
use crate::net;
use crate::py::*;
use serde_json::{json, Map, Value};
use std::collections::HashMap;

const RT_URL: &str = "https://polling.finance.naver.com/api/realtime/domestic/stock/";
const IDX_URL: &str = "https://polling.finance.naver.com/api/realtime/domestic/index/KOSPI,KOSDAQ";
const UNITS: [i64; 3] = [5, 10, 30]; // 추세 표시에 쓰는 분봉
const CHART_UNITS: [i64; 5] = [1, 3, 5, 10, 30]; // 차트로 고를 수 있는 분봉 (1 분봉 = 주소 끝 숫자 없음)

/// 파이썬 _f: float(str(x).replace(",", "")), 실패하면 None
fn f(v: &Value) -> Value {
    if v.is_null() {
        return Value::Null;
    }
    match vstr(v).replace(',', "").trim().parse::<f64>() {
        Ok(x) => fnum(x),
        Err(_) => Value::Null,
    }
}

fn g<'a>(r: &'a Value, k: &str) -> &'a Value {
    r.get(k).unwrap_or(&Value::Null)
}

/// 실시간 현재가 목록
pub fn quotes(codes: &[String]) -> Result<Vec<Value>, String> {
    if codes.is_empty() {
        return Ok(vec![]);
    }
    let d = net::get_json(&format!("{RT_URL}{}", codes.join(",")), 8)?;
    let mut out = Vec::new();
    for r in d["datas"].as_array().cloned().unwrap_or_default() {
        let t = match r.get("localTradedAt") {
            None | Some(Value::Null) => String::new(),
            Some(v) => slice_chars(&vstr(v), 11, 19),
        };
        out.push(json!({"code": g(&r, "itemCode"), "name": g(&r, "stockName"),
            "price": f(g(&r, "closePriceRaw")), "chg": f(g(&r, "compareToPreviousClosePriceRaw")),
            "pct": f(g(&r, "fluctuationsRatioRaw")), "open": f(g(&r, "openPriceRaw")),
            "high": f(g(&r, "highPriceRaw")), "low": f(g(&r, "lowPriceRaw")),
            "volume": f(g(&r, "accumulatedTradingVolumeRaw")), "value": f(g(&r, "accumulatedTradingValueRaw")),
            "status": g(&r, "marketStatus"), "time": t,
            // 시장 (KOSPI · KOSDAQ) - 파이썬 (r.get("stockExchangeType") or {}).get("name") or ""
            "mkt": or(&get(&or_obj(&g(&r, "stockExchangeType")), "name"), json!(""))}));
    }
    Ok(out)
}

pub fn indices() -> Result<Vec<Value>, String> {
    let d = net::get_json(IDX_URL, 8)?;
    Ok(d["datas"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .iter()
        .map(|r| {
            json!({"code": g(r, "itemCode"), "name": g(r, "stockName"), "price": f(g(r, "closePriceRaw")),
                   "chg": f(g(r, "compareToPreviousClosePriceRaw")), "pct": f(g(r, "fluctuationsRatioRaw")),
                   "status": g(r, "marketStatus")})
        })
        .collect())
}

/// 분봉 [시각, 시가, 고가, 저가, 종가, 거래량] - 최근 days 일
pub fn minute_bars(code: &str, unit: i64, days: i64) -> Result<Vec<Value>, String> {
    let now = chrono::Local::now();
    let end = format!("{}2359", now.format("%Y%m%d"));
    let start = format!("{}0000", (now - chrono::TimeDelta::seconds(days * 86400)).format("%Y%m%d"));
    let u = if unit == 1 { String::new() } else { unit.to_string() };
    let url = format!(
        "https://api.stock.naver.com/chart/domestic/item/{code}/minute{u}?startDateTime={start}&endDateTime={end}"
    );
    let rows = net::get_json(&url, 15)?;
    Ok(rows
        .as_array()
        .cloned()
        .unwrap_or_default()
        .iter()
        .map(|r| {
            json!({"t": take_chars(r["localDateTime"].as_str().unwrap_or(""), 12), "o": g(r, "openPrice"),
                   "h": g(r, "highPrice"), "l": g(r, "lowPrice"), "c": g(r, "currentPrice"),
                   "v": g(r, "accumulatedTradingVolume")})
        })
        .collect())
}

fn closes(bars: &[Value]) -> Vec<f64> {
    bars.iter().map(|b| as_f(&b["c"]).unwrap_or(0.0)).collect()
}

/// 분봉 추세 요약: 종가와 이동평균 20, 이동평균 5 와 20 의 위아래, 마지막 교차 시각
pub fn trend(bars: &[Value]) -> Value {
    if bars.len() < 21 {
        return Value::Null;
    }
    let c = closes(bars);
    let (m5, m20) = (engine::sma(&c, 5), engine::sma(&c, 20));
    let k = c.len() - 1;
    let (a5, a20) = (m5[k].unwrap(), m20[k].unwrap());
    let mut cross = Value::Null;
    for i in (21..c.len()).rev() {
        if (m5[i].unwrap() > m20[i].unwrap()) != (m5[i - 1].unwrap() > m20[i - 1].unwrap()) {
            cross = bars[i]["t"].clone();
            break;
        }
    }
    json!({"close": bars[k]["c"], "ma5": pyround(a5, 1), "ma20": pyround(a20, 1),
           "above20": c[k] >= a20, "up": a5 > a20, "cross": cross})
}

/// 분봉 타점: 이동평균 5 / 20 교차, 종가의 외인평단 상향 돌파 / 하향 이탈
pub fn intraday_signals(bars: &[Value], f_avg: Option<f64>) -> (Vec<Value>, Vec<Option<f64>>, Vec<Option<f64>>) {
    let c = closes(bars);
    let (m5, m20) = (engine::sma(&c, 5), engine::sma(&c, 20));
    let mut out = Vec::new();
    let fa = f_avg.filter(|x| *x != 0.0);
    let mut push = |i: usize, kind: &str, why: &str| {
        out.push(json!({"i": i, "t": bars[i]["t"], "type": kind, "why": why, "px": bars[i]["c"]}));
    };
    for i in 1..c.len() {
        if let Some(fa) = fa {
            if c[i - 1] < fa && fa <= c[i] {
                push(i, "BUY", "외인평단 상향 돌파");
            } else if c[i - 1] >= fa && fa > c[i] {
                push(i, "SELL", "외인평단 하향 이탈");
            }
        }
        if let (Some(b20), Some(p20)) = (m20[i], m20[i - 1]) {
            let a = m5[i].unwrap() > b20;
            let b = m5[i - 1].unwrap() > p20;
            if a && !b {
                push(i, "BUY", "이동평균 5 가 20 을 상향 교차");
            } else if b && !a {
                push(i, "SELL", "이동평균 5 가 20 을 하향 교차");
            }
        }
    }
    (out, m5, m20)
}

/// 일봉 분석 결과 (평단) - 장중에는 바뀌지 않으므로 1 시간 안에 받은 것을 다시 쓴다
fn daily(code: &str) -> Result<Value, String> {
    let s = engine::load_settings();
    let st = vstr(&s["start"]);
    engine::run(code, Some(&st), Some(&s["rule"]), 3600)
}

/// 장중 감시 목록: 지수 + 종목별 실시간 현재가 · 외인평단 대비 괴리
pub fn snapshot() -> Value {
    let s = engine::load_settings();
    let kr: Vec<(String, Value)> = s["stocks"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .filter(|x| engine::is_kr(&vstr(&x["code"])))
        .map(|x| (vstr(&x["code"]), x["name"].clone()))
        .collect();
    let codes: Vec<String> = kr.iter().map(|x| x.0.clone()).collect();
    let mut out = Map::new();
    out.insert("time".into(), json!(now_fmt("%H:%M:%S")));
    out.insert("indices".into(), json!([]));
    out.insert("quotes".into(), json!([]));
    match indices() {
        Ok(v) => {
            out.insert("indices".into(), Value::Array(v));
        }
        Err(e) => {
            out.insert("error".into(), json!(e));
        }
    }
    let qs: HashMap<String, Value> = match quotes(&codes) {
        Ok(v) => v.into_iter().map(|q| (vstr(&q["code"]), q)).collect(),
        Err(e) => {
            out.insert("error".into(), json!(e));
            HashMap::new()
        }
    };
    let mut list = Vec::new();
    for (code, name) in kr {
        let mut q = qs.get(&code).cloned().unwrap_or_else(|| json!({"code": code, "price": null}));
        q["name"] = name;
        if let Ok(r) = daily(&code) {
            let st = &r["state"];
            if st.get("f_avg").is_some() {
                q["f_avg"] = st["f_avg"].clone();
                q["i_avg"] = st["i_avg"].clone();
                q["p_avg"] = st["p_avg"].clone();
                if let (Some(p), Some(fa)) = (as_f(&q["price"]), st["f_avg"].as_f64()) {
                    if p != 0.0 && fa != 0.0 {
                        q["gap"] = fnum(pyround((p / fa - 1.0) * 100.0, 2));
                    }
                }
            }
        }
        list.push(q);
    }
    out.insert("quotes".into(), Value::Array(list));
    Value::Object(out)
}

/// 한 종목의 분봉 차트 자료 + 5 · 10 · 30 분 추세 + 분봉 타점
pub fn chart(code: &str, unit: i64) -> Result<Value, String> {
    let unit = if CHART_UNITS.contains(&unit) { unit } else { 5 };
    let r = daily(code)?;
    let st = &r["state"];
    let days = if unit == 1 { 4 } else if unit <= 10 { 6 } else { 14 };
    let bars = minute_bars(code, unit, days)?;
    let (sig, m5, m20) = intraday_signals(&bars, st["f_avg"].as_f64());
    let mut tr = Map::new();
    for u in UNITS {
        let t = if u == unit {
            trend(&bars)
        } else {
            minute_bars(code, u, if u <= 10 { 6 } else { 14 }).map(|b| trend(&b)).unwrap_or(Value::Null)
        };
        tr.insert(u.to_string(), t);
    }
    let rd = |xs: &[Option<f64>]| Value::Array(xs.iter().map(|x| fopt(x.map(|v| pyround(v, 1)))).collect());
    Ok(json!({"code": code, "unit": unit, "bars": bars, "ma5": rd(&m5), "ma20": rd(&m20), "signals": sig,
              "trend": Value::Object(tr), "f_avg": st["f_avg"], "i_avg": st["i_avg"], "p_avg": st["p_avg"],
              "time": now_fmt("%H:%M:%S")}))
}
