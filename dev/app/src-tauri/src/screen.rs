//! 타점 전략 · 조건검색 · 목표가 / 리포트 · 일정 (sfm_screen.py 를 옮김, v0.9.15). 값은 파이썬판과 같아야 한다 (tests\compare_full.py).
//! 전략 타점은 '조건이 새로 맞은 날' (전날은 안 맞음) 이다. 앞에 자료가 모자라 전날을 알 수 없으면 타점으로 보지 않는다.
//! 매수 · 매도 추천이 아니다.
use crate::engine;
use crate::market::{self, BASE, MARKETS};
use crate::news;
use crate::py::*;
use chrono::{Datelike, Duration, NaiveDate};
use serde_json::{json, Map, Value};

pub const STRATS: [(&str, &str); 4] = [("favg", "외인평단"), ("ichi", "일목균형표"), ("boll", "볼린저 밴드 돌파"), ("ma", "이동평균 교차")];
const WARM: usize = 90; // 계산 시작일 앞에 붙이는 일봉 수 (일목균형표 52 + 26 일)

fn why(key: &str) -> [&'static str; 2] {
    match key {
        "ichi" => ["구름대 위 · 전환선 > 기준선 · 종가 > 기준선", "종가가 기준선 아래로 이탈"],
        "boll" => ["종가가 볼린저 상단 (20, 2σ) 돌파", "종가가 20일선 아래로 이탈"],
        _ => ["5일선이 20일선을 상향 돌파", "5일선이 20일선을 하향 돌파"],
    }
}

pub fn strat_name(key: &str) -> Option<&'static str> {
    STRATS.iter().find(|x| x.0 == key).map(|x| x.1)
}

fn arr(v: &Value) -> Vec<Value> {
    v.as_array().cloned().unwrap_or_default()
}

fn gi(r: &Value, k: &str) -> i64 {
    as_i(&r[k]).unwrap_or(0)
}

/// 0 이면 종가 (거래 정지일은 고가 · 저가가 0)
fn or_close(r: &Value, k: &str) -> i64 {
    match gi(r, k) {
        0 => gi(r, "close"),
        x => x,
    }
}

// ------------------------------------------------------------ 전략 타점
/// 최근 n 일 (최고 + 최저) / 2
fn mid(h: &[i64], l: &[i64], n: usize) -> Vec<Option<f64>> {
    (0..h.len())
        .map(|i| {
            if i + 1 < n {
                return None;
            }
            let (a, b) = (h[i + 1 - n..=i].iter().max().unwrap(), l[i + 1 - n..=i].iter().min().unwrap());
            Some((a + b) as f64 / 2.0)
        })
        .collect()
}

type Conds = (Vec<Option<bool>>, Vec<Option<bool>>);

/// 날마다 (매수 조건, 매도 조건) - 자료가 모자라면 None
fn conds(rows: &[&Value], key: &str) -> Conds {
    let c: Vec<i64> = rows.iter().map(|r| gi(r, "close")).collect();
    let n = c.len();
    let (mut buy, mut sell) = (vec![None; n], vec![None; n]);
    match key {
        "ichi" => {
            let h: Vec<i64> = rows.iter().map(|r| or_close(r, "high")).collect();
            let l: Vec<i64> = rows.iter().map(|r| or_close(r, "low")).collect();
            let (conv, base, long) = (mid(&h, &l, 9), mid(&h, &l, 26), mid(&h, &l, 52));
            for i in 0..n {
                let (Some(cv), Some(bs)) = (conv[i], base[i]) else { continue };
                let cl = c[i] as f64;
                sell[i] = Some(cl < bs);
                if i < 26 {
                    continue;
                }
                let j = i - 26; // 선행스팬은 26 일 앞으로 그린다
                if let (Some(a), Some(b), Some(d)) = (conv[j], base[j], long[j]) {
                    let top = ((a + b) / 2.0).max(d);
                    buy[i] = Some(cl > top && cv > bs && cl > bs);
                }
            }
        }
        "boll" => {
            for i in 19..n {
                let w = &c[i - 19..=i];
                let (s, q) = (w.iter().sum::<i64>(), w.iter().map(|x| x * x).sum::<i64>());
                let sd = ((20 * q - s * s) as f64).sqrt() / 20.0;
                let (cl, m) = (c[i] as f64, s as f64 / 20.0);
                buy[i] = Some(cl > m + 2.0 * sd);
                sell[i] = Some(cl < m);
            }
        }
        _ => {
            for i in 19..n {
                let (a, b) = (c[i - 4..=i].iter().sum::<i64>() * 4, c[i - 19..=i].iter().sum::<i64>());
                buy[i] = Some(a > b);
                sell[i] = Some(a < b);
            }
        }
    }
    (buy, sell)
}

/// rows 안의 타점 목록 (i = rows 기준). warm = rows 앞에 붙일 일봉 (지표 준비용, 타점은 내지 않음)
pub fn signals(rows: &[Value], key: &str, warm: &[Value]) -> Vec<Value> {
    let all: Vec<&Value> = warm.iter().chain(rows.iter()).collect();
    let w = warm.len();
    let (buy, sell) = conds(&all, key);
    let mut out = Vec::new();
    for i in w.max(1)..all.len() {
        let t = if buy[i] == Some(true) && buy[i - 1] == Some(false) {
            0
        } else if sell[i] == Some(true) && sell[i - 1] == Some(false) {
            1
        } else {
            continue;
        };
        out.push(json!({"i": i - w, "date": all[i]["date"], "type": (if t == 0 { "BUY" } else { "SELL" }), "why": (why(key)[t]),
                        "close": all[i]["close"], "score": 0}));
    }
    out
}

/// 계산 시작일 앞의 일봉 (3 년 일봉에서). 못 받으면 빈 목록
fn warm(code: &str, first: &str) -> Vec<Value> {
    let Ok(d) = engine::period_rows(code, "day", 21600) else { return Vec::new() };
    let v: Vec<Value> = arr(&d["rows"]).into_iter().filter(|r| vstr(&r["date"]).as_str() < first).collect();
    v[v.len().saturating_sub(WARM)..].to_vec()
}

fn code_of(v: &Value) -> String {
    py_strip(&str_or(v)).to_uppercase()
}

pub fn strategies(code: &Value) -> Result<Value, String> {
    let code = code_of(code);
    if !engine::is_kr(&code) {
        return Err("ValueError: 타점 전략은 국내 종목만 됩니다.".into());
    }
    let s = engine::load_settings();
    let rows = arr(&engine::fetch_rows(&code, &vstr(&s["start"]), 600)?["rows"]);
    if rows.is_empty() {
        return Err("ValueError: 일별 자료가 없습니다.".into());
    }
    let r = engine::analyze(&rows, &s["rule"]);
    let wm = warm(&code, &vstr(&rows[0]["date"]));
    let cost = as_f(&r["rule"]["cost_pct"]).unwrap_or(0.0);
    let mut items = Vec::new();
    for (key, name) in STRATS {
        let (sg, bt) = if key == "favg" {
            let sg: Vec<Value> = arr(&r["signals"])
                .iter()
                .map(|x| json!({"i": x["i"], "date": x["date"], "type": x["type"], "why": x["why"], "close": x["close"], "score": x["score"]}))
                .collect();
            (sg, r["backtest"].clone())
        } else {
            let sg = signals(&rows, key, &wm);
            let bt = engine::backtest_of(&rows, &sg, cost);
            (sg, bt)
        };
        let last = sg.last().cloned().unwrap_or(Value::Null);
        items.push(json!({"key": key, "name": name, "signals": sg, "backtest": bt, "last": last}));
    }
    Ok(json!({"code": code, "from": rows[0]["date"], "to": rows[rows.len() - 1]["date"], "days": rows.len(), "warm": wm.len(), "items": items}))
}

/// 확정된 마지막 거래일에 난 타점. 오늘 일봉은 15:40 뒤부터, 외인평단은 외국인 순매수가 나온 날까지만 본다
pub fn last_signal(code: &str, strat: &str) -> Result<Option<Value>, String> {
    let s = engine::load_settings();
    let mut rows = arr(&engine::fetch_rows(code, &vstr(&s["start"]), 600)?["rows"]);
    if rows.last().map_or(false, |r| vstr(&r["date"]) == kst_ymd(0)) && kst_fmt("%H%M", 0).as_str() < "1540" {
        rows.pop();
    }
    if strat == "favg" {
        while rows.last().map_or(false, |r| !r.get("has_flow").map_or(true, truthy)) {
            rows.pop();
        }
    }
    if rows.is_empty() {
        return Ok(None);
    }
    let sg = if strat == "favg" {
        arr(&engine::analyze(&rows, &s["rule"])["signals"])
    } else {
        signals(&rows, strat, &warm(code, &vstr(&rows[0]["date"])))
    };
    Ok(sg.last().filter(|x| as_i(&x["i"]) == Some(rows.len() as i64 - 1)).cloned())
}

// ------------------------------------------------------------ 조건검색
/// RSI (와일더 평활) 마지막 값 - 차트 (chart.js rsi) 와 같은 식
pub fn rsi(c: &[i64], n: usize) -> Option<f64> {
    if c.len() <= n {
        return None;
    }
    let (mut ag, mut al, nf) = (0.0_f64, 0.0_f64, n as f64);
    for i in 1..c.len() {
        let d = c[i] - c[i - 1];
        let (g, l) = (d.max(0) as f64, (-d).max(0) as f64);
        if i <= n {
            ag += g / nf;
            al += l / nf;
        } else {
            ag = (ag * (nf - 1.0) + g) / nf;
            al = (al * (nf - 1.0) + l) / nf;
        }
    }
    Some(if al == 0.0 { 100.0 } else { 100.0 - 100.0 / (1.0 + ag / al) })
}

fn ago(sg: &[Value], n: usize) -> Value {
    match sg.last() {
        Some(x) => json!({"type": x["type"], "date": x["date"], "ago": n as i64 - 1 - as_i(&x["i"]).unwrap_or(0)}),
        None => Value::Null,
    }
}

/// 한 종목의 조건검색 값 (마지막 날 기준)
pub fn metrics(rows: &[Value], rule: &Value) -> Map<String, Value> {
    let r = engine::analyze(rows, rule);
    let (st, bt, n) = (&r["state"], &r["backtest"], rows.len());
    let c: Vec<i64> = rows.iter().map(|x| gi(x, "close")).collect();
    let last = c[n - 1];
    let top = rows.iter().map(|x| or_close(x, "high")).max().unwrap_or(0);
    let ret = |k: usize| {
        if n > k && c[n - 1 - k] != 0 { fnum(pyround((last as f64 / c[n - 1 - k] as f64 - 1.0) * 100.0, 2)) } else { Value::Null }
    };
    let mut sig = Map::new();
    sig.insert("favg".into(), ago(&arr(&r["signals"]), n));
    for (key, _) in &STRATS[1..] {
        sig.insert((*key).into(), ago(&signals(rows, key, &[]), n));
    }
    let v = json!({"date": st["date"], "close": last, "zone": st["zone"], "gap": st["gap"], "checks": st["checks"], "score": arr(&st["checks"]).len(),
        "vratio": st["vratio"], "mfi": st["mfi"], "rsi": fopt(rsi(&c, 14).map(|x| pyround(x, 1))), "ret5": ret(5), "ret20": ret(20),
        "high": if top != 0 { fnum(pyround((last as f64 / top as f64 - 1.0) * 100.0, 2)) } else { Value::Null }, "sig": Value::Object(sig),
        "bt": {"count": bt["count"], "win_rate": bt["win_rate"], "total": bt["total"], "buy_hold": bt["buy_hold"], "mdd": bt["mdd"]}});
    v.as_object().cloned().unwrap_or_default()
}

/// 시가총액 상위 n 종목 (ETF · ETN 뺌). 일별 자료는 30 분 동안 다시 받지 않는다
pub fn screen(mk: &str, n: i64) -> Result<Value, String> {
    let mk = if MARKETS.contains(&mk) { mk } else { "KOSPI" };
    let n = n.clamp(20, 200) as usize;
    let mut big: Vec<Value> = Vec::new();
    for page in 1..5 {
        let got = arr(&market::get(&format!("{BASE}/stocks/marketValue/{mk}?page={page}&pageSize=100"), 600)?["stocks"]);
        let end = got.is_empty();
        big.extend(got.into_iter().filter(|x| getd(x, "stockEndType", json!("stock")) == json!("stock")));
        if big.len() >= n || end {
            break;
        }
    }
    big.truncate(n);
    let s = engine::load_settings();
    let start = vstr(&s["start"]);
    let res = par_map(&big, 12, |x| {
        let t = market::stock(x);
        let rows = arr(&engine::fetch_rows(&vstr(&t["code"]), &start, 1800).ok()?["rows"]);
        if rows.is_empty() {
            return None;
        }
        let mut o = Map::new();
        for k in ["code", "name", "price", "ratio", "mcap"] {
            o.insert(k.into(), t[k].clone());
        }
        o.extend(metrics(&rows, &s["rule"]));
        Some(Value::Object(o))
    });
    let ok: Vec<Value> = res.iter().flatten().cloned().collect();
    let st: Vec<Value> = STRATS.iter().map(|(k, v)| json!({"key": k, "name": v})).collect();
    Ok(json!({"market": mk, "n": big.len(), "count": ok.len(), "failed": res.len() - ok.len(), "start": start, "strats": st, "rows": ok}))
}

// ------------------------------------------------------------ 목표가 · 투자의견 · 리포트
pub fn stock_info(code: &Value) -> Result<Value, String> {
    let code = code_of(code);
    if !engine::is_kr(&code) {
        return Err("ValueError: 목표가 · 리포트는 국내 종목만 됩니다.".into());
    }
    let n = 10usize;
    let j = market::get(&format!("{BASE}/stock/{code}/integration"), 600)?;
    let c = or_obj(&get(&j, "consensusInfo"));
    let deal = arr(&get(&j, "dealTrendInfos"));
    let px = deal.first().and_then(|d| market::n(&get(d, "closePrice")));
    let day = deal.first().map(|d| json!(market::date(&get(d, "bizdate")))).unwrap_or(json!(""));
    let target = market::n(&get(&c, "priceTargetMean"));
    let raw: Vec<Value> = arr(&market::get(&format!("{BASE}/research/stock/{code}?pageSize={n}&page=1"), 1800)?).into_iter().take(n).collect();
    let reports = par_map(&raw, 6, |x| {
        let rid = get(x, "researchId");
        let id = vstr(&rid);
        let d = market::get(&format!("{BASE}/research/company/{id}"), 86400).map(|d| or_obj(&get(&d, "researchContent"))).unwrap_or(json!({}));
        json!({"id": rid, "title": getd(x, "title", json!("")), "broker": getd(x, "brokerName", json!("")), "date": market::date(&get(x, "writeDate")),
               "opinion": or(&get(&d, "opinion"), json!("")), "goal": fopt(market::n(&get(&d, "goalPrice")).filter(|g| *g != 0.0)),
               "url": format!("https://m.stock.naver.com/research/company/{id}"), "pdf": or(&get(&d, "attachUrl"), json!(""))})
    });
    let up = match (target.filter(|t| *t != 0.0), px.filter(|p| *p != 0.0)) {
        (Some(t), Some(p)) => fnum(pyround((t / p - 1.0) * 100.0, 1)),
        _ => Value::Null,
    };
    Ok(json!({"code": code, "name": getd(&j, "stockName", json!("")), "close": fopt(px), "close_date": day, "target": fopt(target),
              "opinion": fopt(market::n(&get(&c, "recommMean"))), "date": market::date(&get(&c, "createDate")), "upside": up, "reports": reports}))
}

// ------------------------------------------------------------ 일정
const DISC: [(&str, &[&str]); 5] = [
    ("실적", &["잠정)실적", "잠정실적", "실적공시", "실적 공시", "매출액또는손익"]),
    ("IR", &["기업설명회", "IR개최"]),
    ("주총", &["주주총회"]),
    ("배당", &["배당", "주주명부폐쇄", "기준일"]),
    ("증자", &["유상증자", "무상증자", "전환사채"]),
];

pub fn disc_kind(t: &str) -> Option<&'static str> {
    DISC.iter().find(|(_, ws)| ws.iter().any(|w| t.contains(w))).map(|x| x.0)
}

/// 12 월 결산 상장사의 정기보고서 제출 기한 가운데 오늘 이후 3 개 (주말이면 다음 월요일)
pub fn report_due(today: NaiveDate) -> Vec<Value> {
    let mut out: Vec<(NaiveDate, String)> = Vec::new();
    for y in [today.year(), today.year() + 1] {
        for (name, ey, m, d, add) in [(format!("사업보고서 ({} 년)", y - 1), y - 1, 12, 31, 90), ("1분기보고서".to_string(), y, 3, 31, 45),
                                      ("반기보고서".to_string(), y, 6, 30, 45), ("3분기보고서".to_string(), y, 9, 30, 45)] {
            let mut t = NaiveDate::from_ymd_opt(ey, m, d).unwrap() + Duration::days(add);
            t += Duration::days(match t.weekday().num_days_from_monday() { 5 => 2, 6 => 1, _ => 0 });
            if t >= today {
                out.push((t, name));
            }
        }
    }
    out.sort_by_key(|x| x.0);
    out.into_iter().take(3).map(|(t, n)| json!({"date": t.format("%Y-%m-%d").to_string(), "name": n})).collect()
}

pub fn calendar() -> Result<Value, String> {
    let today = kst_fmt("%Y-%m-%d", 0);
    let due = NaiveDate::parse_from_str(&today, "%Y-%m-%d").map(report_due).unwrap_or_default();
    let (mut ipo, mut wait, mut errors): (Vec<Value>, i64, Vec<String>) = (Vec::new(), 0, Vec::new());
    match market::get(&format!("{BASE}/stocks/ipo?page=1&pageSize=60"), 1800) {
        Ok(j) => {
            for x in arr(&get(&j, "ipoCoInfos")) {
                let d = |k: &str| market::date(&get(&x, k));
                let (a, b, c) = (d("poStartDate"), d("poEndDate"), d("listedDueDate"));
                if a.is_empty() && c.is_empty() {
                    wait += 1;
                } else if a.as_str().max(b.as_str()).max(c.as_str()) >= today.as_str() {
                    let p = |k: &str| fopt(market::n(&get(&x, k)));
                    let t = |k: &str| or(&get(&x, k), json!(""));
                    ipo.push(json!({"name": getd(&x, "itemName", json!("")), "biz": t("bizCategory"), "status": t("ipoStatus"), "price": p("poPrice"),
                        "lo": p("expectedPoStart"), "hi": p("expectedPoEnd"), "start": a, "end": b, "list": c, "manager": t("leadManager")}));
                }
            }
            ipo.sort_by_key(|x| vstr(&or(&x["start"], x["list"].clone())));
        }
        Err(e) => errors.push(format!("공모주: {}", e.split(':').next().unwrap_or(""))),
    }
    let ks: Vec<Value> = arr(&engine::load_settings()["stocks"]).into_iter().filter(|x| engine::is_kr(&vstr(&x["code"]))).take(40).collect();
    let got = par_map(&ks, 8, |x| {
        let j = news::disclosures(&vstr(&x["code"]), &json!(1), &json!(30)).ok()?;
        Some(arr(&j["items"]).into_iter().filter_map(|mut it| {
            let k = disc_kind(&vstr(&it["title"]))?;
            it["code"] = x["code"].clone();
            it["name"] = x["name"].clone();
            it["kind"] = json!(k);
            Some(it)
        }).collect::<Vec<Value>>())
    });
    let bad = got.iter().filter(|g| g.is_none()).count();
    if bad > 0 {
        errors.push(format!("공시: {bad} 종목 못 받음"));
    }
    let mut disc: Vec<Value> = got.into_iter().flatten().flatten().collect();
    disc.sort_by(|a, b| vstr(&b["time"]).cmp(&vstr(&a["time"])));
    disc.truncate(60);
    Ok(json!({"today": today, "due": due, "ipo": ipo, "ipo_wait": wait, "disc": disc, "errors": errors}))
}
