//! 매매동향 · 시장 동향 (sfm_market.py 를 옮김) - 네이버 증권 · 한국거래소 KRX · 금융투자협회 공개 자료 (키 필요 없음).
//! 오류: 일부러 낸 한국어 안내는 글 그대로, 그 밖은 "종류: 내용" (화면 기능 _mk 규칙).
//! 자료는 투자 판단 참고용이며 시세는 늦을 수 있다. 매수 · 매도 추천은 하지 않는다.
use crate::net;
use crate::py::*;
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

pub(crate) const BASE: &str = "https://m.stock.naver.com/api";
const PC_API: &str = "https://stock.naver.com/api";
pub(crate) const MARKETS: [&str; 2] = ["KOSPI", "KOSDAQ"];
const RANK: [(&str, &str); 5] =
    [("up", "상승률"), ("down", "하락률"), ("quantTop", "거래량"), ("priceTop", "거래대금"), ("marketValue", "시가총액")];

pub(crate) fn get(url: &str, ttl: u64) -> Result<Value, String> {
    net::get_json_cached(url, ttl, 10)
}

/// '+3,409' · '-9,306' · '45.98%' · 182400 → 숫자, 빈 값 · '-' → None
pub(crate) fn n(v: &Value) -> Option<f64> {
    if v.is_null() {
        return None;
    }
    let t = vstr(v).replace(',', "").replace('%', "").replace('+', "");
    let t = py_strip(&t);
    if t.is_empty() || t == "-" || t == "N/A" {
        return None;
    }
    parse_pyfloat(t)
}

fn z(v: &Value) -> f64 {
    n(v).unwrap_or(0.0)
}

pub(crate) fn date(v: &Value) -> String {
    let s = str_or(v);
    let d: String = s.chars().filter(|c| c.is_ascii_digit()).take(8).collect();
    if d.len() == 8 {
        format!("{}-{}-{}", &d[..4], &d[4..6], &d[6..8])
    } else {
        s
    }
}

/// 원 → 억 원 (소수 1 자리)
fn eok(won: f64) -> f64 {
    pyround(won / 1e8, 1)
}

fn dir(v: &Value) -> Value {
    match v {
        Value::Object(o) if !o.is_empty() => o.get("name").cloned().unwrap_or(json!("")), // 파이썬 (x or {}).get("name", "")
        _ => json!(""),
    }
}

fn arr(v: &Value) -> Vec<Value> {
    v.as_array().cloned().unwrap_or_default()
}

fn now() -> String {
    now_fmt("%H:%M:%S")
}

// ------------------------------------------------------------ 종목 매매동향
/// 최근 days 일 (1 ~ 60) 투자자별 순매수. rows = 최신부터
pub fn stock_flow(code: &str, days: i64) -> Result<Value, String> {
    let code = py_strip(code).to_uppercase();
    let days = days.clamp(1, 60) as usize;
    let raw = get(&format!("{BASE}/stock/{code}/trend?pageSize={days}"), 120)?;
    let raw: Vec<Value> = arr(&raw).into_iter().take(days).collect();
    let mut rows = Vec::new();
    let mut holds: Vec<f64> = Vec::new();
    for r in &raw {
        let px = z(&r["closePrice"]);
        let chg = z(&r["compareToPreviousClosePrice"]);
        let prev = px - chg;
        let (f, i, p) = (z(&r["foreignerPureBuyQuant"]), z(&r["organPureBuyQuant"]), z(&r["individualPureBuyQuant"]));
        let hold = n(&r["foreignerHoldRatio"]);
        rows.push(json!({"date": date(&r["bizdate"]), "close": px, "chg": chg,
            "ratio": if prev != 0.0 { fnum(pyround(chg / prev * 100.0, 2)) } else { Value::Null },
            "dir": dir(&r["compareToPreviousPrice"]), "vol": z(&r["accumulatedTradingVolume"]), "hold": fopt(hold),
            "f": f, "i": i, "p": p, "fa": eok(f * px), "ia": eok(i * px), "pa": eok(p * px)}));
        if let Some(h) = hold {
            holds.push(h);
        }
    }
    let s = |k: &str| pysum(rows.iter().map(|x| x[k].as_f64().unwrap_or(0.0)));
    let sum = json!({"f": s("f"), "i": s("i"), "p": s("p"), "fa": pyround(s("fa"), 1), "ia": pyround(s("ia"), 1), "pa": pyround(s("pa"), 1),
        "hold": fopt(holds.first().copied()),
        "hold_chg": if holds.len() > 1 { fnum(pyround(holds[0] - holds[holds.len() - 1], 2)) } else { Value::Null }});
    let (from, to) = ends(&rows);
    Ok(json!({"code": code, "days": rows.len(), "rows": rows, "sum": sum, "from": from, "to": to}))
}

fn ends(rows: &[Value]) -> (Value, Value) {
    match (rows.last(), rows.first()) {
        (Some(a), Some(b)) => (a["date"].clone(), b["date"].clone()),
        _ => (json!(""), json!("")),
    }
}

// ------------------------------------------------------------ 시장 동향 (KOSPI · KOSDAQ)
fn deal(d: &Value) -> Value {
    let d = or_obj(d);
    json!({"date": date(&get_v(&d, "bizdate")), "p": z(&get_v(&d, "personalValue")),
           "f": z(&get_v(&d, "foreignValue")), "i": z(&get_v(&d, "institutionalValue"))})
}

fn get_v(o: &Value, k: &str) -> Value {
    o.get(k).cloned().unwrap_or(Value::Null)
}

fn one_market(m: &str, days: usize, today: &str) -> Result<Value, String> {
    let integ = get(&format!("{BASE}/index/{m}/integration"), 30)?;
    let basic = get(&format!("{BASE}/index/{m}/basic"), 15)?;
    let prices = get(&format!("{BASE}/index/{m}/price?pageSize={days}&page=1"), 120)?;
    let pg = or_obj(&get_v(&integ, "programTrendInfo"));
    let ud = or_obj(&get_v(&integ, "upDownStockInfo"));
    let prs: Vec<Value> = arr(&prices).into_iter().take(days).collect();
    let rows: Vec<Result<Value, String>> = par_map(&prs, 8, |pr| {
        let d = take_chars(&str_get(pr, "localTradedAt"), 10).replace('-', "");
        // 지난 날은 바뀌지 않으므로 오래 둔다. 오늘은 장중에 바뀐다.
        let t = get(&format!("{BASE}/index/{m}/trend?bizdate={d}"), if d.as_str() >= today { 60 } else { 86400 })?;
        let mut x = deal(&t);
        x["date"] = json!(date(&json!(d)));
        x["close"] = fopt(n(&get_v(pr, "closePrice")));
        x["ratio"] = fopt(n(&get_v(pr, "fluctuationsRatio")));
        x["dir"] = dir(&get_v(pr, "compareToPreviousPrice"));
        Ok(x)
    });
    let rows: Vec<Value> = rows.into_iter().collect::<Result<_, _>>()?;
    let mut updown = Map::new();
    for (k, s) in [("upper", "upperCount"), ("rise", "riseCount"), ("steady", "steadyCount"), ("fall", "fallCount"), ("lower", "lowerCount")] {
        updown.insert(k.into(), json!(z(&get_v(&ud, s)).trunc() as i64));
    }
    Ok(json!({"name": m,
        "index": {"price": fopt(n(&get_v(&basic, "closePrice"))), "chg": fopt(n(&get_v(&basic, "compareToPreviousClosePrice"))),
                  "ratio": fopt(n(&get_v(&basic, "fluctuationsRatio"))), "dir": dir(&get_v(&basic, "compareToPreviousPrice")),
                  "status": getd(&basic, "marketStatus", json!("")),
                  "time": take_chars(&str_get(&basic, "localTradedAt"), 16).replace('T', " ")},
        "deal": deal(&get_v(&integ, "dealTrendInfo")),
        "program": {"date": date(&get_v(&pg, "bizdate")), "arb": z(&get_v(&pg, "indexDifferenceReal")),
                    "nonarb": z(&get_v(&pg, "indexBiDifferenceReal")), "total": z(&get_v(&pg, "indexTotalReal"))},
        "updown": Value::Object(updown),
        "daily": rows}))
}

/// 두 시장의 오늘 · 일별 매매동향. 금액 단위 = 억 원 (네이버 표기 그대로)
pub fn market_trend(days: i64) -> Result<Value, String> {
    let days = days.clamp(1, 25) as usize;
    let today = kst_ymd(0);
    let res = par_map(&MARKETS, 2, |m| one_market(m, days, &today));
    let mut out = Map::new();
    for (m, r) in MARKETS.iter().zip(res) {
        out.insert((*m).into(), r?);
    }
    Ok(json!({"time": now(), "unit": "억 원", "markets": Value::Object(out)}))
}

// ------------------------------------------------------------ 순위 · 테마
pub(crate) fn stock(x: &Value) -> Value {
    json!({"code": getd(x, "itemCode", json!("")), "name": getd(x, "stockName", json!("")),
        "etf": getd(x, "stockEndType", json!("stock")) != json!("stock"),
        "price": fopt(n(&or(&get_v(x, "closePriceRaw"), get_v(x, "closePrice")))),
        "chg": fopt(n(&or(&get_v(x, "compareToPreviousClosePriceRaw"), get_v(x, "compareToPreviousClosePrice")))),
        "ratio": fopt(n(&get_v(x, "fluctuationsRatio"))), "dir": dir(&get_v(x, "compareToPreviousPrice")),
        "vol": fopt(n(&or(&get_v(x, "accumulatedTradingVolumeRaw"), get_v(x, "accumulatedTradingVolume")))),
        "value": eok(z(&get_v(x, "accumulatedTradingValueRaw"))), "mcap": eok(z(&get_v(x, "marketValueRaw")))})
}

/// kind = up · down · quantTop · priceTop · marketValue. etf = false 면 ETF · ETN 을 뺀다
pub fn market_rank(kind: &str, market: &str, n_: i64, etf: bool) -> Result<Value, String> {
    let Some((_, title)) = RANK.iter().find(|(k, _)| *k == kind) else {
        return Err(format!("순위 종류: {}", RANK.iter().map(|x| x.0).collect::<Vec<_>>().join(", ")));
    };
    let market = if MARKETS.contains(&market) { market } else { "KOSPI" };
    let nn = n_.clamp(5, 100) as usize;
    let j = get(&format!("{BASE}/stocks/{kind}/{market}?page=1&pageSize={}", if etf { nn } else { 100 }), 20)?;
    let mut items: Vec<Value> = arr(&getd(&j, "stocks", json!([]))).iter().map(stock).collect();
    if !etf {
        items.retain(|x| x["etf"] != json!(true));
    }
    items.truncate(nn);
    Ok(json!({"kind": kind, "title": title, "market": market, "items": items,
              "status": getd(&j, "marketStatus", json!("")), "time": now()}))
}

pub fn themes(n_: i64) -> Result<Value, String> {
    let nn = n_.clamp(5, 100);
    let j = get(&format!("{BASE}/stocks/theme?page=1&pageSize={nn}"), 60)?;
    let items: Vec<Value> = arr(&getd(&j, "groups", json!([])))
        .iter()
        .map(|g| {
            json!({"no": get_v(g, "no"), "name": getd(g, "name", json!("")), "ratio": fopt(n(&get_v(g, "changeRate"))),
                "rise": z(&get_v(g, "riseCount")).trunc() as i64, "fall": z(&get_v(g, "fallCount")).trunc() as i64,
                "steady": z(&get_v(g, "steadyCount")).trunc() as i64, "count": z(&get_v(g, "totalCount")).trunc() as i64})
        })
        .collect();
    Ok(json!({"total": get_v(&j, "totalCount"), "time": now(), "items": items}))
}

pub fn theme_stocks(no: i64, n_: i64) -> Result<Value, String> {
    let nn = n_.clamp(5, 100);
    let j = get(&format!("{BASE}/stocks/theme/{no}?page=1&pageSize={nn}"), 30)?;
    let gi = or_obj(&get_v(&j, "groupInfo"));
    let mut desc = get_v(&j, "themeDescription");
    if desc.is_object() {
        desc = or(&get_v(&desc, "description"), or(&get_v(&desc, "content"), json!("")));
    }
    let why = or_obj(&get_v(&j, "themeItemInfoMap")); // 종목마다 테마에 들어간 까닭 (편입 사유)
    let items: Vec<Value> = arr(&getd(&j, "stocks", json!([])))
        .iter()
        .map(|x| {
            let mut s = stock(x);
            let w = why.get(vstr(&s["code"])).cloned().unwrap_or(json!(""));
            s["why"] = json!(take_chars(py_strip(&str_or(&w)), 240));
            s
        })
        .collect();
    Ok(json!({"no": no, "name": getd(&gi, "name", json!("")), "ratio": fopt(n(&get_v(&gi, "changeRate"))),
              "desc": take_chars(&str_or(&desc), 400), "items": items, "time": now()}))
}

// ------------------------------------------------------------ 외국인 · 기관 순매수 상위 (시가총액 상위 100 종목 기준)
static FLOW: LazyLock<Mutex<HashMap<(String, i64), (Instant, Vec<Value>)>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

fn flow_one(x: &Value, days: i64) -> Option<Value> {
    let code = vstr(&getd(x, "itemCode", json!("")));
    let rows = get(&format!("{BASE}/stock/{code}/trend?pageSize={days}"), 300).ok()?;
    let rows: Vec<Value> = rows.as_array()?.iter().take(days as usize).cloned().collect();
    let (mut fa, mut ia, mut pa, mut fq, mut iq) = (0.0, 0.0, 0.0, 0.0, 0.0);
    for r in &rows {
        let px = z(&get_v(r, "closePrice"));
        let (f, i, p) = (z(&get_v(r, "foreignerPureBuyQuant")), z(&get_v(r, "organPureBuyQuant")), z(&get_v(r, "individualPureBuyQuant")));
        fa += f * px;
        ia += i * px;
        pa += p * px;
        fq += f;
        iq += i;
    }
    let mut s = stock(x);
    s["fa"] = json!(eok(fa));
    s["ia"] = json!(eok(ia));
    s["pa"] = json!(eok(pa));
    s["fq"] = json!(fq);
    s["iq"] = json!(iq);
    s["from"] = json!(rows.last().map(|r| date(&r["bizdate"])).unwrap_or_default());
    s["to"] = json!(rows.first().map(|r| date(&r["bizdate"])).unwrap_or_default());
    Some(s)
}

/// 시가총액 상위 100 종목 (ETF · ETN 뺌) 의 최근 days 일 순매수 금액 (날마다 수량 × 그날 종가 합, 추정 억 원)
pub fn flow_rank(market: &str, days: i64, n_: i64) -> Result<Value, String> {
    let market = if MARKETS.contains(&market) { market } else { "KOSPI" };
    let days = days.clamp(1, 20);
    let nn = n_.clamp(5, 50) as usize;
    let key = (market.to_string(), days);
    let hit = FLOW.lock().unwrap().get(&key).filter(|h| h.0.elapsed() < Duration::from_secs(300)).map(|h| h.1.clone());
    let res = match hit {
        Some(r) => r,
        None => {
            let mut big: Vec<Value> = Vec::new();
            for page in [1, 2] {
                let j = get(&format!("{BASE}/stocks/marketValue/{market}?page={page}&pageSize=100"), 600)?;
                big.extend(arr(&getd(&j, "stocks", json!([]))).into_iter().filter(|x| getd(x, "stockEndType", json!("stock")) == json!("stock")));
                if big.len() >= 100 {
                    break;
                }
            }
            big.truncate(100);
            let res: Vec<Value> = par_map(&big, 12, |x| flow_one(x, days)).into_iter().flatten().collect();
            FLOW.lock().unwrap().insert(key, (Instant::now(), res.clone()));
            res
        }
    };
    let by = |k: &str, rev: bool| -> Vec<Value> {
        let mut v = res.clone();
        v.sort_by(|a, b| {
            let (x, y) = (a[k].as_f64().unwrap_or(0.0), b[k].as_f64().unwrap_or(0.0));
            if rev { y.partial_cmp(&x) } else { x.partial_cmp(&y) }.unwrap_or(std::cmp::Ordering::Equal)
        });
        v.truncate(nn);
        v
    };
    let froms: Vec<String> = res.iter().map(|x| vstr(&x["from"])).filter(|s| !s.is_empty()).collect();
    let tos: Vec<String> = res.iter().map(|x| vstr(&x["to"])).filter(|s| !s.is_empty()).collect();
    Ok(json!({"market": market, "days": days, "count": res.len(), "time": now(),
        "from": froms.iter().min().cloned().unwrap_or_default(), "to": tos.iter().max().cloned().unwrap_or_default(),
        "f_buy": by("fa", true), "f_sell": by("fa", false), "i_buy": by("ia", true), "i_sell": by("ia", false)}))
}

// ------------------------------------------------------------ 거래원 (네이버 증권 PC 새 화면 자료)
/// 가장 최근 거래일 거래원. 매도 상위 · 매수 상위 = 그쪽 수량이 0 보다 큰 증권사를 많은 순으로 n 곳.
/// 외국계 추정 = 외국계 증권사 창구 합
pub fn broker_trades(code: &str, n_: i64) -> Result<Value, String> {
    let code = py_strip(code).to_uppercase();
    let j = get(&format!("{PC_API}/stockSecurity/items/v2/domestic/{code}/broker-trades"), 60)?;
    let rows: Vec<(Value, f64, f64)> = arr(&or(&get_v(&j, "items"), json!([])))
        .iter()
        .map(|x| {
            let name = or(&get_v(x, "brokerDisplayName"), or(&get_v(x, "brokerName"), json!(str_get(x, "brokerNo"))));
            (name, z(&get_v(x, "askVolume")), z(&get_v(x, "bidVolume")))
        })
        .collect();
    let nn = n_.clamp(1, 10) as usize;
    let top = |sell: bool| -> Vec<Value> {
        let mut v: Vec<&(Value, f64, f64)> = rows.iter().filter(|r| if sell { r.1 } else { r.2 } > 0.0).collect();
        v.sort_by(|a, b| {
            let (x, y) = if sell { (a.1, b.1) } else { (a.2, b.2) };
            y.partial_cmp(&x).unwrap_or(std::cmp::Ordering::Equal)
        });
        v.into_iter().take(nn).map(|r| json!({"name": r.0, "qty": if sell { r.1 } else { r.2 }})).collect()
    };
    let fe = or_obj(&get_v(&j, "foreignEstimate"));
    let (fs, fb) = (z(&get_v(&fe, "askVolume")), z(&get_v(&fe, "bidVolume")));
    let net = n(&get_v(&fe, "netVolume"));
    let foreign = if truthy(&fe) { json!({"sell": fs, "buy": fb, "net": net.unwrap_or(fb - fs)}) } else { Value::Null };
    Ok(json!({"code": code, "date": date(&get_v(&j, "tradingDateKst")), "sell": top(true), "buy": top(false),
              "foreign": foreign, "time": now()}))
}

// ------------------------------------------------------------ 공매도 (한국거래소 KRX 공매도 화면 자료, 로그인 필요 없음)
const KRX: &str = "https://data.krx.co.kr";
const KRX_JSON: &str = "https://data.krx.co.kr/comm/bldAttendant/getJsonData.cmd";
const KRX_UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Chrome/131 Safari/537.36";

fn krx_page(sid: &str, isu: &str) -> String {
    format!("{KRX}/comm/srt/srtLoader/index.cmd?screenId={sid}&isuCd={isu}")
}

static KRX_SESSION: LazyLock<Mutex<Option<(Instant, std::sync::Arc<net::Jar>)>>> = LazyLock::new(|| Mutex::new(None));
static ISIN: LazyLock<Mutex<HashMap<String, Value>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

/// KRX 화면을 한 번 열어 세션 쿠키 (JSESSIONID) 를 받는다. 10 분 동안 다시 씀
fn krx_open(fresh: bool) -> Result<std::sync::Arc<net::Jar>, String> {
    let mut s = KRX_SESSION.lock().unwrap();
    if let Some((t, j)) = s.as_ref() {
        if !fresh && t.elapsed() < Duration::from_secs(600) {
            return Ok(j.clone());
        }
    }
    let jar = std::sync::Arc::new(net::Jar::new());
    for sid in ["MDCSTAT301", "MDCSTAT305"] {
        net::fetch(&krx_page(sid, "005930"), None, &[("User-Agent", KRX_UA)], 12, Some(&jar))?;
    }
    *s = Some((Instant::now(), jar.clone()));
    Ok(jar)
}

/// KRX getJsonData (화면 screen 의 bld). 세션이 끊겨 HTML 이 오면 한 번 새 세션으로 다시
fn krx_post(screen: &str, data: &[(&str, String)], ttl: u64) -> Result<Value, String> {
    let mut m = Map::new();
    for (k, v) in data {
        m.insert((*k).into(), json!(v));
    }
    let key = format!("krx|{screen}|{}", pydumps(&Value::Object(m), true));
    net::cached(&key, ttl, || {
        let mut kv: Vec<(&str, String)> = data.to_vec();
        kv.push(("locale", "ko_KR".into()));
        kv.push(("csvxls_isNo", "false".into()));
        let body = urlencode(&kv);
        let referer = krx_page(screen, "005930");
        let hdr = [("User-Agent", KRX_UA), ("Referer", referer.as_str()), ("X-Requested-With", "XMLHttpRequest"),
                   ("Accept", "application/json, text/javascript, */*; q=0.01"),
                   ("Content-Type", "application/x-www-form-urlencoded; charset=UTF-8")];
        let mut raw = String::new();
        for fresh in [false, true] {
            raw = krx_open(fresh)
                .and_then(|j| net::fetch(KRX_JSON, Some(body.as_bytes()), &hdr, 15, Some(j.as_ref())))
                .map(|b| String::from_utf8_lossy(&b).into_owned())
                .unwrap_or_default();
            if raw.trim_start_matches(py_isspace).starts_with('{') {
                break;
            }
        }
        if !raw.trim_start_matches(py_isspace).starts_with('{') {
            return Err("한국거래소 (KRX) 자료를 받지 못했습니다 (점검 중이거나 접속 제한)".to_string());
        }
        net::parse_json(&raw)
    })
}

/// 6 자리 종목 코드 → 표준 코드 (KR7…). KRX 공매도 종목 찾기 자료
fn isin(code: &str) -> Result<Value, String> {
    if let Some(v) = ISIN.lock().unwrap().get(code) {
        return Ok(v.clone());
    }
    let j = krx_post("MDCSTAT301", &[("bld", "dbms/comm/finder/finder_srtisu".into()), ("mktsel", "ALL".into()), ("searchText", code.into())], 86400)?;
    let hit = arr(&getd(&j, "block1", json!([]))).into_iter().find(|b| get_v(b, "short_code") == json!(code));
    let Some(h) = hit else {
        return Err(format!("한국거래소 공매도 종목 찾기에 없는 종목입니다: {code}"));
    };
    let v = h["full_code"].clone();
    ISIN.lock().unwrap().insert(code.to_string(), v.clone());
    Ok(v)
}

/// 최근 days 거래일 (5 ~ 60) 공매도. rows = 최신부터.
/// 순보유 잔고는 보고 의무 때문에 2 거래일쯤 늦게 나옴 (없으면 None)
pub fn short_sell(code: &str, days: i64) -> Result<Value, String> {
    let code = py_strip(code).to_uppercase();
    let days = days.clamp(5, 60);
    let isin = isin(&code)?;
    let back = (days as f64 * 1.6).trunc() as i64 + 14;
    let rng: Vec<(&str, String)> = vec![("isuCd", vstr(&isin)), ("isuCd2", code.clone()), ("strtDd", kst_ymd(back)), ("endDd", kst_ymd(0)),
                                        ("share", "1".into()), ("money", "1".into())];
    let mut a = rng.clone();
    a.push(("bld", "dbms/MDC_OUT/STAT/srt/MDCSTAT30102_OUT".into()));
    a.push(("searchType", "2".into()));
    let tr = arr(&getd(&krx_post("MDCSTAT301", &a, 300)?, "OutBlock_1", json!([])));
    let mut b = rng.clone();
    b.push(("bld", "dbms/MDC_OUT/STAT/srt/MDCSTAT30502_OUT".into()));
    b.push(("searchType", "2".into()));
    b.push(("mktTpCd", "1".into()));
    let bl = arr(&getd(&krx_post("MDCSTAT305", &b, 600)?, "OutBlock_1", json!([])));
    let mut bal: HashMap<String, Value> = HashMap::new();
    for x in &bl {
        bal.insert(date(&get_v(x, "RPT_DUTY_OCCR_DD")), x.clone());
    }
    let mut rows: Vec<Value> = Vec::new();
    for r in &tr {
        let vol = z(&get_v(r, "ACC_TRDVOL"));
        if vol <= 0.0 {
            continue; // 장 시작 전 · 쉬는 날 (모두 0)
        }
        let d = date(&get_v(r, "TRD_DD"));
        let bb = or_obj(&bal.get(&d).cloned().unwrap_or(Value::Null));
        rows.push(json!({"date": d, "qty": z(&get_v(r, "CVSRTSELL_TRDVOL")), "amt": eok(z(&get_v(r, "CVSRTSELL_TRDVAL"))), "vol": vol,
            "ratio": fopt(n(&get_v(r, "TRDVOL_WT"))), "excpt": z(&get_v(r, "UPTICKRULE_EXCPT_TRDVOL")),
            "bal": fopt(n(&get_v(&bb, "BAL_QTY"))),
            "bal_amt": if truthy(&get_v(&bb, "BAL_AMT")) { json!(eok(z(&get_v(&bb, "BAL_AMT")))) } else { Value::Null },
            "bal_ratio": fopt(n(&get_v(&bb, "BAL_RTO")))}));
    }
    rows.sort_by(|a, b| vstr(&b["date"]).cmp(&vstr(&a["date"])));
    rows.truncate(days as usize);
    let mut last = rows.iter().find(|r| !r["bal"].is_null()).cloned();
    if last.is_none() && !bl.is_empty() {
        // 잔고가 거래 자료 기간 밖에만 있을 때 (파이썬 max = 처음 나온 가장 큰 것)
        let mut best = &bl[0];
        for x in &bl[1..] {
            if date(&get_v(x, "RPT_DUTY_OCCR_DD")) > date(&get_v(best, "RPT_DUTY_OCCR_DD")) {
                best = x;
            }
        }
        last = Some(json!({"date": date(&get_v(best, "RPT_DUTY_OCCR_DD")), "bal": fopt(n(&get_v(best, "BAL_QTY"))),
                           "bal_amt": eok(z(&get_v(best, "BAL_AMT"))), "bal_ratio": fopt(n(&get_v(best, "BAL_RTO")))}));
    }
    let qty = pysum(rows.iter().map(|r| r["qty"].as_f64().unwrap_or(0.0)));
    let vol = pysum(rows.iter().map(|r| r["vol"].as_f64().unwrap_or(0.0)));
    let l = |k: &str| last.as_ref().map(|x| x[k].clone()).unwrap_or(Value::Null);
    let (from, to) = ends(&rows);
    Ok(json!({"code": code, "isin": isin, "days": rows.len(), "rows": rows, "from": from, "to": to,
        "sum": {"qty": qty, "amt": pyround(pysum(rows.iter().map(|r| r["amt"].as_f64().unwrap_or(0.0))), 1),
                "ratio": if vol != 0.0 { fnum(pyround(qty / vol * 100.0, 2)) } else { Value::Null },
                "bal": l("bal"), "bal_amt": l("bal_amt"), "bal_ratio": l("bal_ratio"), "bal_date": l("date")},
        "time": now()}))
}

// ------------------------------------------------------------ 증시 자금 (금융투자협회 종합통계 freesis, 하루 늦게 나옴)
const KOFIA: &str = "https://freesis.kofia.or.kr/meta/getMetaDataList.do";
// 칸 이름은 금융투자협회 공식 화면 (증시자금추이 STATSCU0100000060 · 신용공여 잔고 추이 STATSCU0100000070) 과 값을 대조해 확인
const FUND_COLS: [(&str, &[(&str, &str)]); 2] = [
    ("STATSCU0100000060BO", &[("TMPV2", "deposit"), ("TMPV3", "deriv"), ("TMPV4", "rp"), ("TMPV5", "misu"), ("TMPV6", "bandae"), ("TMPV7", "bandae_ratio")]),
    ("STATSCU0100000070BO", &[("TMPV2", "credit"), ("TMPV3", "credit_kospi"), ("TMPV4", "credit_kosdaq"), ("TMPV5", "lend"),
                              ("TMPV6", "lend_kospi"), ("TMPV7", "lend_kosdaq"), ("TMPV8", "ipo_loan"), ("TMPV9", "stock_loan")]),
];

/// 금융투자협회 통계 하나 (일간). 값 단위 백만 원 (비중은 %)
fn kofia(obj: &str, days: i64) -> Result<Value, String> {
    let back = (days as f64 * 1.6).trunc() as i64 + 14;
    let q = json!({"tmpV40": "1000000", "tmpV41": "1", "tmpV1": "D", "tmpV45": kst_ymd(back), "tmpV46": kst_ymd(0), "OBJ_NM": obj});
    let key = format!("kofia|{}", pydumps(&q, true));
    net::cached(&key, 1800, || {
        let body = pydumps(&json!({"dmSearch": q}), false);
        let hdr = [("User-Agent", KRX_UA), ("Content-Type", "application/json; charset=UTF-8"), ("Referer", "https://freesis.kofia.or.kr/"),
                   ("Accept", "application/json")];
        let fail = || "금융투자협회 자료를 받지 못했습니다 (점검 중이거나 접속 제한)".to_string();
        let raw = net::fetch(KOFIA, Some(body.as_bytes()), &hdr, 15, None).map_err(|_| fail())?;
        let d = net::parse_json(&String::from_utf8_lossy(&raw)).map_err(|_| fail())?;
        if !d.is_object() {
            return Err(fail());
        }
        Ok(or(&get_v(&d, "ds1"), json!([])))
    })
}

/// 최근 days 일 (5 ~ 60) 증시 자금. 금액은 억 원 (백만 원 ÷ 100), bandae_ratio 는 %. rows = 최신부터
pub fn market_funds(days: i64) -> Result<Value, String> {
    let days = days.clamp(5, 60);
    let mut by: Map<String, Value> = Map::new();
    for (obj, cols) in FUND_COLS {
        for r in arr(&kofia(obj, days)?) {
            let d = date(&get_v(&r, "TMPV1"));
            if d.chars().count() != 10 {
                continue;
            }
            let row = by.entry(d.clone()).or_insert_with(|| json!({"date": d}));
            for (k, name) in cols.iter() {
                let v = n(&get_v(&r, k));
                row[*name] = match v {
                    None => Value::Null,
                    Some(x) if *name == "bandae_ratio" => fnum(x),
                    Some(x) => fnum(pyround(x / 100.0, 1)),
                };
            }
        }
    }
    let names: Vec<&str> = FUND_COLS.iter().flat_map(|(_, c)| c.iter().map(|x| x.1)).collect();
    let mut keys: Vec<String> = by.keys().cloned().collect();
    keys.sort_by(|a, b| b.cmp(a));
    keys.truncate(days as usize);
    let rows: Vec<Value> = keys
        .iter()
        .map(|d| {
            let mut m = Map::new();
            for nm in &names {
                m.insert((*nm).into(), Value::Null);
            }
            for (k, v) in by[d].as_object().unwrap() {
                m.insert(k.clone(), v.clone());
            }
            Value::Object(m)
        })
        .collect();
    let mut chg = Map::new();
    if rows.len() >= 2 {
        for k in ["deposit", "credit", "credit_kospi", "credit_kosdaq", "misu"] {
            let (a, b, c) = (rows[0][k].as_f64(), rows[1][k].as_f64(), rows[rows.len() - 1][k].as_f64());
            let d = |x: Option<f64>, y: Option<f64>| match (x, y) {
                (Some(x), Some(y)) => fnum(pyround(x - y, 1)),
                _ => Value::Null,
            };
            chg.insert(k.into(), json!({"day": d(a, b), "period": d(a, c)}));
        }
    }
    let (from, to) = ends(&rows);
    Ok(json!({"unit": "억 원", "days": rows.len(), "rows": rows, "chg": Value::Object(chg), "from": from, "to": to, "time": now()}))
}
