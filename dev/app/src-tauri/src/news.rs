//! 뉴스 · 시황 뉴스 · 공시 · 현재가 (sfm_news.py 를 옮김) - 네이버 금융 모바일 자료, 키 필요 없음.
//! 화면에는 제목 · 언론사 · 시각 · 짧은 요약만 보이고, 본문은 원문 주소 (네이버 뉴스) 를 열어 본다.
//! 공시 본문은 KOSCOM 공시 HTML 을 받아 스크립트 · 이벤트 속성을 지운 뒤, 화면의 sandbox 틀 안에 보인다.
use crate::net;
use crate::py::*;
use regex::Regex;
use serde_json::{json, Map, Value};
use std::sync::LazyLock;

const BASE: &str = "https://m.stock.naver.com/api";
const MARKET_CATS: [(&str, &str); 3] = [("mainnews", "주요 뉴스"), ("flashnews", "속보"), ("ranknews", "많이 본 뉴스")];

// 파이썬 re 의 \s (유니코드 공백 + \x1c ~ \x1f)
static RE_TAG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"<[^>]+>").unwrap());
static RE_WS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[\s\x1c-\x1f]+").unwrap());
static RE_NOND: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\D").unwrap());
static RE_SCRIPT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?is)<script.*?</script>").unwrap());
// meta refresh · 틀 · 개체도 지움 (파이썬판 sfm_news.disclosure_body 와 같음, 2026-12-13 검토 P14)
static RE_FRAME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?is)<iframe\b.*?</iframe\s*>|<object\b.*?</object\s*>").unwrap());
static RE_EMBED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)</?(?:meta|iframe|object|embed|base)\b[^>]*>").unwrap());
static RE_ON: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"(?i)[\s\x1c-\x1f]on\w+[\s\x1c-\x1f]*=[\s\x1c-\x1f]*("[^"]*"|'[^']*'|[^\s\x1c-\x1f>]+)"#).unwrap());

fn get(url: &str, ttl: u64) -> Result<Value, String> {
    net::get_json_cached(url, ttl, 12)
}

/// '202612100038' · '20261210003614' · '2026-12-09T07:55:37' → '2026-12-10 00:38'
fn dt(s: &Value) -> String {
    let raw = str_or(s);
    let d = RE_NOND.replace_all(&raw, "").into_owned();
    if d.chars().count() < 12 {
        return raw;
    }
    let c: Vec<char> = d.chars().collect();
    let p = |a: usize, b: usize| c[a..b].iter().collect::<String>();
    format!("{}-{}-{} {}:{}", p(0, 4), p(4, 6), p(6, 8), p(8, 10), p(10, 12))
}

/// 태그를 지우고 빈칸을 하나로, n 자보다 길면 잘라서 … 를 붙인다
fn short(t: &Value, n: usize) -> String {
    let s = str_or(t);
    let s = RE_TAG.replace_all(&s, "");
    let s = RE_WS.replace_all(&s, " ");
    let s = py_strip(&s);
    if s.chars().count() <= n {
        s.to_string()
    } else {
        format!("{}…", py_rstrip(&take_chars(s, n)))
    }
}

fn list(v: &Value) -> Vec<Value> {
    if truthy(v) { v.as_array().cloned().unwrap_or_default() } else { vec![] }
}

fn qs(size: &Value, page: &Value) -> String {
    urlencode(&[("pageSize", py_num_str(size)), ("page", py_num_str(page))])
}

/// 종목 뉴스 (국내 6 자리 코드)
pub fn stock_news(code: &str, page: &Value, size: &Value) -> Result<Value, String> {
    let raw = get(&format!("{BASE}/news/stock/{}?{}", quote(code), qs(size, page)), 120)?;
    let mut out = Vec::new();
    for grp in list(&raw) {
        for it in list(&get_any(&grp, "items")) {
            let url = or(
                &get_any(&it, "mobileNewsUrl"),
                json!(format!("https://n.news.naver.com/mnews/article/{}/{}", vstr(&getd(&it, "officeId", json!(""))), vstr(&getd(&it, "articleId", json!(""))))),
            );
            out.push(json!({"title": short(&or(&get_any(&it, "titleFull"), get_any(&it, "title")), 200),
                "office": getd(&it, "officeName", json!("")), "time": dt(&get_any(&it, "datetime")),
                "summary": short(&get_any(&it, "body"), 110), "url": url}));
        }
    }
    Ok(json!({"code": code, "items": out}))
}

fn get_any(o: &Value, k: &str) -> Value {
    o.get(k).cloned().unwrap_or(Value::Null)
}

/// 시황 뉴스: mainnews = 주요 뉴스, flashnews = 속보, ranknews = 많이 본 뉴스
pub fn market_news(cat: &Value, page: &Value, size: &Value) -> Result<Value, String> {
    let cat = match cat.as_str() {
        Some(c) if MARKET_CATS.iter().any(|x| x.0 == c) => c.to_string(),
        _ => "mainnews".to_string(),
    };
    let q = urlencode(&[("category", cat.clone()), ("pageSize", py_num_str(size)), ("page", py_num_str(page))]);
    let raw = get(&format!("{BASE}/news/list?{q}"), 90)?;
    let items: Vec<Value> = list(&raw)
        .iter()
        .map(|it| {
            json!({"title": short(&get_any(it, "tit"), 200), "office": getd(it, "ohnm", json!("")), "time": dt(&get_any(it, "dt")),
                "summary": short(&get_any(it, "subcontent"), 110),
                "url": format!("https://n.news.naver.com/mnews/article/{}/{}", vstr(&getd(it, "oid", json!(""))), vstr(&getd(it, "aid", json!(""))))})
        })
        .collect();
    let mut cats = serde_json::Map::new();
    for (k, v) in MARKET_CATS {
        cats.insert(k.into(), json!(v));
    }
    let name = MARKET_CATS.iter().find(|x| x.0 == cat).map(|x| x.1).unwrap_or("");
    Ok(json!({"cat": cat, "name": name, "cats": Value::Object(cats), "items": items}))
}

/// 공시 목록 (국내)
pub fn disclosures(code: &str, page: &Value, size: &Value) -> Result<Value, String> {
    let raw = get(&format!("{BASE}/stock/{}/disclosure?{}", quote(code), qs(size, page)), 300)?;
    let items: Vec<Value> = list(&raw)
        .iter()
        .map(|it| {
            json!({"id": get_any(it, "disclosureId"), "title": getd(it, "title", json!("")), "time": dt(&get_any(it, "datetime")),
                   "by": getd(it, "author", json!(""))})
        })
        .collect();
    Ok(json!({"code": code, "items": items}))
}

/// 공시 본문 HTML (스크립트 · 이벤트 속성은 지움 - 화면에서도 sandbox 틀 안에 보인다)
pub fn disclosure_body(code: &str, did: &Value) -> Result<Value, String> {
    let n = as_i(did).filter(|_| !matches!(did, Value::Null))
        .ok_or_else(|| format!("ValueError: invalid literal for int() with base 10: '{}'", vstr(did)))?;
    let raw = get(&format!("{BASE}/stock/{}/disclosure/{n}", quote(code)), 3600)?;
    let html = str_or(&get_any(&or_obj(&get_any(&or_obj(&raw), "disclosure")), "contents"));
    let html = RE_SCRIPT.replace_all(&html, "");
    let html = RE_FRAME.replace_all(&html, "");
    let html = RE_EMBED.replace_all(&html, "");
    let html = RE_ON.replace_all(&html, "");
    Ok(json!({"code": code, "id": did, "html": html}))
}

/// KRX 호가 가격 단위 (2023-01-25 개편, 유가증권 · 코스닥 같음). ETF · ETN 은 5 원 (2,000 원 미만 1 원)
pub fn tick_size(p: i64, etf: bool) -> i64 {
    if etf {
        return if p < 2000 { 1 } else { 5 };
    }
    for (lim, t) in [(2000, 1), (5000, 5), (20000, 10), (50000, 50), (200000, 100), (500000, 500)] {
        if p < lim {
            return t;
        }
    }
    1000
}

/// 상한가 · 하한가 = 기준가 (전일 종가) ± 30 %, 상한가는 호가 단위 미만 버림 · 하한가는 올림 (정수 계산, 파이썬 // 와 같음)
pub fn price_limits(prev: i64, etf: bool) -> (Option<i64>, Option<i64>) {
    if prev <= 0 {
        return (None, None);
    }
    let fl = |a: i64, b: i64| a.div_euclid(b); // 파이썬 a // b
    let t = tick_size(fl(prev * 13, 10), etf);
    let up = fl(prev * 13, 10 * t) * t;
    let t = tick_size(-fl(-prev * 7, 10), etf);
    let dn = -fl(-prev * 7, 10 * t) * t;
    (Some(up), Some(dn))
}

/// 파이썬 _int: int(float(str(x).replace(",", ""))), 실패하면 0
fn int_(x: &Value) -> i64 {
    pyfloat_c(x).filter(|v| v.is_finite()).map(|v| v.trunc() as i64).unwrap_or(0)
}

/// 파이썬 (rows or []) - 글자 price · qty 와 숫자 p · q
fn lv(rows: &Value) -> Value {
    Value::Array(
        list(rows)
            .iter()
            .map(|r| json!({"price": getd(r, "price", json!("")), "qty": getd(r, "count", json!("")), "rate": getd(r, "rate", json!(0)),
                            "p": int_(&get_any(r, "price")), "q": int_(&get_any(r, "count"))}))
            .collect(),
    )
}

static RE_LEV: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"2X|3X|레버리지").unwrap());

/// 상한가 · 하한가 · 호가 단위 · KRX / NXT 체결가 · 중간가 (자료가 없으면 null) - 파이썬 _board_extra
fn board_extra(c: &str, integ: &Value, ask: &Value, rt: &Value) -> Map<String, Value> {
    let etf = matches!(vstr(&getd(integ, "stockEndType", json!(""))).to_lowercase().as_str(), "etf" | "etn");
    let prev = int_(&get_any(ask, "lastClosePrice"));
    let (mut up, mut dn) = price_limits(prev, etf);
    if etf && RE_LEV.is_match(&vstr(&getd(integ, "stockName", json!("")))) {
        // 레버리지 · 2 배 인버스 ETF 는 제한폭이 배율만큼 넓어 (다음 금융 값과 다름) 표시 안 함
        up = None;
        dn = None;
    }
    let krx = if truthy(&get_any(rt, "closePrice")) {
        Some(json!({"price": int_(&get_any(rt, "closePrice")), "vol": int_(&get_any(rt, "accumulatedTradingVolume")),
                    "status": getd(rt, "marketStatus", json!(""))}))
    } else {
        None
    };
    // 넥스트레이드 (NXT) 체결가 · 거래량 - 대상 종목이 아니면 자료 없음 (받기 실패도 null)
    let nxt = get(&format!("https://polling.finance.naver.com/api/realtime/domestic/NXT/stock/{c}"), 4)
        .ok()
        .and_then(|d| {
            let ds = d.as_object()?.get("datas").cloned().unwrap_or(Value::Null);
            let n = if truthy(&ds) { ds.as_array()?.first()?.clone() } else { json!({}) };
            let n = n.as_object()?.clone();
            let n = Value::Object(n);
            if truthy(&get_any(&n, "closePrice")) {
                Some(json!({"price": int_(&get_any(&n, "closePrice")), "vol": int_(&get_any(&n, "accumulatedTradingVolume")),
                            "status": getd(&n, "marketStatus", json!(""))}))
            } else {
                None
            }
        });
    let mi = or_obj(&get_any(ask, "middleInfo"));
    let mid = if truthy(&get_any(&mi, "price")) {
        Some(json!({"price": int_(&get_any(&mi, "price")), "sell": int_(&get_any(&mi, "sellCount")), "buy": int_(&get_any(&mi, "buyCount"))}))
    } else {
        None
    };
    let tp = match &krx {
        Some(k) => k["price"].as_i64().unwrap_or(0),
        None => if prev != 0 { prev } else { 1 },
    };
    let n_of = |k: &str| list(&get_any(ask, k)).len();
    let mut m = Map::new();
    m.insert("upper".into(), json!(up));
    m.insert("lower".into(), json!(dn));
    m.insert("tick".into(), json!(tick_size(tp, etf)));
    m.insert("etf".into(), json!(etf));
    m.insert("krx".into(), krx.unwrap_or(Value::Null));
    m.insert("nxt".into(), nxt.unwrap_or(Value::Null));
    m.insert("mid".into(), mid.unwrap_or(Value::Null));
    m.insert("levels".into(), json!(n_of("sellInfo").max(n_of("buyInfos"))));
    m
}

fn name_of(v: &Value) -> Value {
    or(&get_any(&or_obj(v), "name"), json!(""))
}

/// 현재가 창: 당일 시세 (전일 · 시가 · 고가 · 저가 · 거래량 · 대금 · 시총 · 외인소진율 · 52 주) + 호가 (네이버 공개 = 매도 · 매수 각 5 단계)
/// + 상한가 · 하한가 (계산) · 호가 단위 · KRX 체결가 · NXT 체결가 (넥스트레이드 대상 종목만) · 중간가
pub fn quote_board(code: &str) -> Result<Value, String> {
    let c = quote(code);
    let integ = or_obj(&get(&format!("{BASE}/stock/{c}/integration"), 10)?);
    let ask = or_obj(&get(&format!("{BASE}/stock/{c}/askingPrice"), 5)?);
    let info: Vec<Value> = list(&get_any(&integ, "totalInfos"))
        .iter()
        .map(|t| json!({"key": getd(t, "key", json!("")), "value": getd(t, "value", json!("")),
                        "dir": name_of(&get_any(t, "compareToPreviousPrice"))}))
        .collect();
    // 실시간 현재가 · 등락 · 장 상태 (네이버 polling)
    let rt = get(&format!("https://polling.finance.naver.com/api/realtime/domestic/stock/{c}"), 4)
        .ok()
        .map(|d| {
            let a = list(&get_any(&d, "datas"));
            a.first().cloned().unwrap_or_else(|| json!({}))
        })
        .unwrap_or_else(|| json!({}));
    let out = json!({"code": code, "name": getd(&integ, "stockName", json!("")), "info": info,
        "price": getd(&rt, "closePrice", json!("")), "change": getd(&rt, "compareToPreviousClosePrice", json!("")),
        "ratio": getd(&rt, "fluctuationsRatio", json!("")),
        "dir": name_of(&get_any(&rt, "compareToPreviousPrice")),
        "market": getd(&rt, "marketStatus", json!("")),
        "sell": lv(&get_any(&ask, "sellInfo")), "buy": lv(&get_any(&ask, "buyInfos")),
        "total_sell": getd(&ask, "totalSell", json!("")), "total_buy": getd(&ask, "totalBuy", json!("")),
        "prev": get_any(&ask, "lastClosePrice"), "time": now_fmt("%H:%M:%S")});
    // 상한가 · 하한가 · 호가 단위 · KRX / NXT 체결가 · 중간가 (파이썬 **_board_extra)
    let mut out = out;
    if let Some(o) = out.as_object_mut() {
        o.extend(board_extra(&c, &integ, &ask, &rt));
    }
    Ok(out)
}

/// 호가창 정보 칸 2 쪽 · 1 분 선 그림 (2026-12-13 v0.9.12, 파이썬 sfm_news.quote_more 와 같음): 52 주 최고 · 최저와 날짜 (다음 금융) ·
/// 5 · 20 거래일 고가 · 저가 (네이버 일봉, 오늘 포함) · 최근 두 거래일 정규장 (09:00 ~ 15:30) 1 분 종가. 받지 못한 자료는 null · 빈 목록
pub fn quote_more(code: &str) -> Result<Value, String> {
    let c = quote(code);
    let url = format!("https://finance.daum.net/api/quotes/A{c}?summary=false&changeStatistics=true");
    let referer = format!("https://finance.daum.net/quotes/A{c}");
    let d = net::cached(&url, 60, || {
        let b = net::fetch(&url, None, &[("Referer", referer.as_str())], 12, None)?;
        net::parse_json(&String::from_utf8_lossy(&b))
    })
    .map(|v| or_obj(&v))
    .unwrap_or_else(|_| json!({}));
    let pos = |k: &str| { let v = int_(&get_any(&d, k)); if v != 0 { json!(v) } else { Value::Null } };
    let ds = |k: &str| { let v = get_any(&d, k); json!(if truthy(&v) { vstr(&v) } else { String::new() }) };
    let mut out = Map::new();
    out.insert("code".into(), json!(code));
    out.insert("hi52".into(), pos("high52wPrice"));
    out.insert("hi52d".into(), ds("high52wDate"));
    out.insert("lo52".into(), pos("low52wPrice"));
    out.insert("lo52d".into(), ds("low52wDate"));
    let rows: Vec<crate::engine::Bar> = crate::engine::fetch_ohlcv(code, &kst_fmt("%Y%m%d", 45), &kst_fmt("%Y%m%d", 0))
        .map(|m| m.into_values().collect())
        .unwrap_or_default();
    for n in [5usize, 20] {
        let r = &rows[rows.len().saturating_sub(n)..];
        out.insert(format!("hi{n}"), r.iter().map(|x| x.high).max().map_or(Value::Null, |v| json!(v)));
        out.insert(format!("lo{n}"), r.iter().map(|x| x.low).min().map_or(Value::Null, |v| json!(v)));
    }
    let bars = crate::live::minute_bars(code, 1, 6).unwrap_or_default();
    let mut days: std::collections::BTreeMap<String, (Vec<i64>, Vec<i64>)> = std::collections::BTreeMap::new();
    for b in &bars {
        let t = vstr(&b["t"]);
        let hm = if t.chars().count() >= 12 { int_(&json!(slice_chars(&t, 8, 12))) } else { 0 };
        if (900..=1530).contains(&hm) {
            let g = days.entry(slice_chars(&t, 0, 8)).or_default();
            g.0.push(hm);
            g.1.push(int_(&b["c"]));
        }
    }
    let n = days.len();
    let last: Vec<Value> = days.into_iter().skip(n.saturating_sub(2)).map(|(k, (t, c))| json!({"date": k, "t": t, "c": c})).collect();
    out.insert("days".into(), Value::Array(last));
    out.insert("time".into(), json!(now_fmt("%H:%M:%S")));
    Ok(Value::Object(out))
}

// ---- 1 분 단위 체결 (2026-12-12 v0.9.10, sfm_news.trades_1m 을 옮김) - 건별 (틱) 체결은 공개 출처가 없어 (2026-12-11 조사) 1 분 단위만
static RE_HM: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(\d{1,2}):(\d{2})").unwrap());

/// '19:59:00' · '2026-12-11 19:59:00' → '19:59' (없으면 '') - 파이썬 _hm
fn hm(s: &str) -> String {
    match RE_HM.captures(s) {
        Some(m) => format!("{:02}:{}", m[1].parse::<u32>().unwrap_or(0), &m[2]),
        None => String::new(),
    }
}

/// 1 분 단위 체결 (다음 금융 공개 자료, 키 필요 없음, 최근 것이 먼저): 시각 · 그 분 마지막 체결가 · 전일 대비 (원 · %) ·
/// 그 1 분 거래량 · 거래대금 · 누적 거래량. 09:00 ~ 15:30 밖의 시각은 NXT (넥스트레이드) 시간대라 nxt = true
pub fn trades_1m(code: &str, n: &Value) -> Result<Value, String> {
    let c = quote(code);
    let n = { let k = int_(n); if k == 0 { 30 } else { k } }.min(100).max(1);
    let url = format!("https://finance.daum.net/api/quote/A{c}/times?symbolCode=A{c}&page=1&perPage={n}&pagination=true");
    let referer = format!("https://finance.daum.net/quotes/A{c}");
    let raw = or_obj(&net::cached(&url, 15, || {
        let b = net::fetch(&url, None, &[("Referer", referer.as_str())], 12, None)?;
        net::parse_json(&String::from_utf8_lossy(&b))
    })?);
    let rows: Vec<Value> = list(&get_any(&raw, "data"))
        .iter()
        .map(|r| {
            let tt = get_any(r, "tradeTime");
            let t = hm(&str_or(if truthy(&tt) { &tt } else { &r["date"] }));
            let h = int_(&json!(t.replace(':', "")));
            let d = get_any(r, "date");
            json!({"time": t, "date": take_chars(&if truthy(&d) { vstr(&d) } else { String::new() }, 10),
                   "price": int_(&get_any(r, "tradePrice")), "change": int_(&get_any(r, "changePrice")),
                   "rate": fnum(pyfloat_c(&get_any(r, "changeRate")).unwrap_or(0.0) * 100.0),
                   "dir": if truthy(&get_any(r, "change")) { vstr(&get_any(r, "change")) } else { String::new() },
                   "vol": int_(&get_any(r, "periodTradeVolume")), "amt": int_(&get_any(r, "periodTradePrice")),
                   "acc": int_(&get_any(r, "accTradeVolume")), "nxt": !t.is_empty() && !(900..=1530).contains(&h)})
        })
        .collect();
    Ok(json!({"code": code, "items": rows, "total": int_(&get_any(&raw, "totalCount")), "time": now_fmt("%H:%M:%S")}))
}
