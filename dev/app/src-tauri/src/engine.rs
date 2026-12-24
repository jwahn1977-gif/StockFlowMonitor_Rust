//! StockFlowMonitor 계산 모듈 (sfm_core.py 를 옮김) - 자료 수집 · 투자자별 매수평단 · 거래량 / 자금 흐름 지표 · 타점 · 백테스트.
//! 자료 출처: 네이버 금융 (일봉 · 투자자별 순매수 수량). 평단은 '순매수량 x 종가' 로 만든 추정값이다 (실제 체결 단가가 아니다).
use crate::net;
use crate::py::*;
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

static ROOT: OnceLock<PathBuf> = OnceLock::new();
/// 설정 파일을 읽고 고쳐 쓰는 동안 잠금 (파이썬판 _lock)
pub static LOCK: Mutex<()> = Mutex::new(());

pub fn set_root(p: PathBuf) {
    let _ = ROOT.set(p);
}

/// 프로그램 자료 위치: 정해 둔 곳 → SFM_ROOT → exe 폴더
pub fn root() -> PathBuf {
    if let Some(p) = ROOT.get() {
        return p.clone();
    }
    if let Ok(e) = std::env::var("SFM_ROOT") {
        if !e.is_empty() {
            return PathBuf::from(e);
        }
    }
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|x| x.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."))
}

pub fn data_dir() -> PathBuf {
    root().join("data")
}

pub fn config_path() -> PathBuf {
    root().join("config").join("settings.json")
}

pub fn default_settings() -> Value {
    json!({
        "start": "20260601",
        "stocks": [
            {"code": "005930", "name": "삼성전자"},
            {"code": "000660", "name": "SK하이닉스"},
            {"code": "006400", "name": "삼성SDI"},
            {"code": "034020", "name": "두산에너빌리티"},
            {"code": "066570", "name": "LG전자"}
        ],
        "rule": {
            "flat_days": 1,
            "near_pct": 2.0,
            "vol_window": 20,
            "vol_mult": 1.2,
            "flow_days": 5,
            "mfi_days": 14,
            "exit_pct": 0.0,
            "min_score": 0,
            "cost_pct": 0.25
        }
    })
}

/// 국내 종목 코드 (6 자리, 숫자로 시작) 인가 - 미국 종목은 AAPL.O 꼴
pub fn is_kr(code: &str) -> bool {
    code.chars().count() == 6 && code.chars().next().map_or(false, |c| c.is_ascii_digit())
}

fn read_settings_obj(p: &std::path::Path) -> Option<Map<String, Value>> {
    let t = std::fs::read_to_string(p).ok()?;
    match serde_json::from_str::<Value>(t.trim_start_matches('\u{feff}')) {
        Ok(Value::Object(u)) => Some(u),
        _ => None,
    }
}

fn bak_path(p: &std::path::Path) -> PathBuf {
    let mut b = p.as_os_str().to_owned();
    b.push(".bak");
    PathBuf::from(b)
}

pub fn load_settings() -> Value {
    let mut s = default_settings();
    let p = config_path();
    // 깨진 설정 → 마지막으로 잘 저장된 .bak (관심 종목이 사라지지 않게, 2026-12-12 검토 R1 · P4)
    let got = if p.exists() { read_settings_obj(&p).or_else(|| read_settings_obj(&bak_path(&p))) } else { None };
    {
        if let Some(u) = got {
            for (k, v) in u {
                if k == "rule" {
                    if let (Some(r), Value::Object(vm)) = (s["rule"].as_object_mut(), v) {
                        for (a, b) in vm {
                            r.insert(a, b);
                        }
                    }
                } else {
                    s[k.as_str()] = v;
                }
            }
        }
    }
    s
}

pub fn save_settings(s: &Value) -> Result<(), String> {
    let p = config_path();
    // 들여쓰기 1 칸 - 파이썬판 json.dump(indent=1) 와 같은 바이트 (2026-12-13 두 판 비교: .bak 글자 비교에서 드러남)
    //   to_string_pretty (2 칸) 의 줄 앞 공백을 반으로 - 문자열 안 줄바꿈은 \n 으로 바뀌어 있어 줄 앞은 들여쓰기뿐
    let txt = serde_json::to_string_pretty(s).map_err(|e| e.to_string())?.lines()
        .map(|l| { let n = l.len() - l.trim_start_matches(' ').len(); format!("{}{}", " ".repeat(n / 2), &l[n..]) })
        .collect::<Vec<_>>().join("\n");
    if read_settings_obj(&p).is_some() {
        let _ = std::fs::copy(&p, bak_path(&p));            // 바꾸기 전의 잘 읽히는 판을 .bak 으로
    }
    write_text_atomic(&p, &txt)                              // .tmp + rename (검토 R1)
}

/// 규칙 값의 허용 범위 (2026-12-12 검토 P5: 기간 0 → 0 으로 나누기). 파이썬 sfm_core.RULE_RANGE 와 같음
const RULE_RANGE: [(&str, f64, f64); 9] = [("flat_days", 1.0, 60.0), ("near_pct", 0.0, 50.0), ("vol_window", 1.0, 250.0),
    ("vol_mult", 0.0, 20.0), ("flow_days", 1.0, 250.0), ("mfi_days", 1.0, 250.0), ("exit_pct", -50.0, 50.0), ("min_score", 0.0, 10.0),
    ("cost_pct", 0.0, 5.0)];

/// 규칙 값을 기본값의 형 (정수 · 실수) 으로 바꾸고 범위 안으로 묶는다. 바꿀 수 없는 값은 기본값 (파이썬 clean_rule)
pub fn clean_rule(rule: &Value) -> Value {
    let def = default_settings()["rule"].clone();
    let mut r = def.clone();
    if let Some(m) = rule.as_object() {
        for (k, v) in m {
            let Some(d) = def.get(k) else {
                r[k.as_str()] = v.clone();
                continue;
            };
            let Some(x) = as_f(v) else { continue };
            if x.is_nan() {
                continue;
            }
            let (lo, hi) = RULE_RANGE.iter().find(|t| t.0 == k).map(|t| (t.1, t.2)).unwrap_or((x, x));
            if d.is_i64() || d.is_u64() {
                if !x.is_finite() {
                    continue;
                }
                r[k.as_str()] = json!((x.trunc()).clamp(lo, hi) as i64);
            } else {
                r[k.as_str()] = fnum(x.clamp(lo, hi));
            }
        }
    }
    r
}

// ---------------------------------------------------------------- 자료 수집
fn num(v: &Value) -> Result<i64, String> {
    // 파이썬 _num: '+1,234' · '-' · '' → 정수 (없는 값은 0 으로 봄)
    if v.is_null() {
        return Ok(0);
    }
    let s = vstr(v).replace(',', "").replace('+', "");
    let s = s.trim();
    if s.is_empty() || s == "-" {
        return Ok(0);
    }
    s.parse::<f64>()
        .map(|x| x.trunc() as i64)
        .map_err(|_| format!("ValueError: could not convert string to float: '{s}'"))
}

#[derive(Clone, Debug)]
pub struct Bar {
    pub date: String,
    pub open: i64,
    pub high: i64,
    pub low: i64,
    pub close: i64,
    pub volume: i64,
}

/// 일봉 [날짜, 시가, 고가, 저가, 종가, 거래량]
pub fn fetch_ohlcv(code: &str, start: &str, end: &str) -> Result<BTreeMap<String, Bar>, String> {
    let url = format!(
        "https://api.finance.naver.com/siseJson.naver?symbol={code}&requestType=1&startTime={start}&endTime={end}&timeframe=day"
    );
    let txt = net::get_text(&url, 15)?.trim().replace('\'', "\"");
    let rows: Value = serde_json::from_str(&txt).map_err(|e| format!("JSONDecodeError: {e}"))?;
    let rows = rows.as_array().ok_or("TypeError: 일봉 자료 꼴이 다름")?;
    let mut out = BTreeMap::new();
    let gi = |r: &Value, k: usize| as_i(&r[k]).ok_or_else(|| "ValueError: 일봉 숫자".to_string());
    for r in rows.iter().skip(1) {
        let d = vstr(&r[0]);
        out.insert(
            d.clone(),
            Bar { date: d, open: gi(r, 1)?, high: gi(r, 2)?, low: gi(r, 3)?, close: gi(r, 4)?, volume: gi(r, 5)? },
        );
    }
    Ok(out)
}

#[derive(Clone, Debug)]
pub struct Inv {
    pub frgn: i64,
    pub inst: i64,
    pub indiv: i64,
    pub hold: String,
}

/// 투자자별 순매수 수량 (외국인 · 기관 · 개인), 최신부터 start 까지 거슬러 받는다
pub fn fetch_investor(code: &str, start: &str) -> Result<HashMap<String, Inv>, String> {
    let mut out = HashMap::new();
    let mut cursor = String::new();
    for _ in 0..80 {
        let mut url = format!("https://m.stock.naver.com/api/stock/{code}/trend?pageSize=60");
        if !cursor.is_empty() {
            url.push_str("&bizdate=");
            url.push_str(&cursor);
        }
        let rows = net::get_json(&url, 15)?;
        let rows = match rows.as_array() {
            Some(a) if !a.is_empty() => a.clone(),
            _ => break,
        };
        for r in &rows {
            let hold = match &r["foreignerHoldRatio"] {
                Value::Null => String::new(),
                v => vstr(v).replace('%', ""),
            };
            out.insert(
                vstr(&r["bizdate"]),
                Inv {
                    frgn: num(&r["foreignerPureBuyQuant"])?,
                    inst: num(&r["organPureBuyQuant"])?,
                    indiv: num(&r["individualPureBuyQuant"])?,
                    hold,
                },
            );
        }
        let last = vstr(&rows[rows.len() - 1]["bizdate"]);
        if last.as_str() <= start || last == cursor {
            break;
        }
        cursor = last;
        std::thread::sleep(Duration::from_millis(150));
    }
    Ok(out)
}

fn read_json(p: &PathBuf) -> Result<Value, String> {
    let t = std::fs::read_to_string(p).map_err(|e| format!("OSError: {e}"))?;
    serde_json::from_str(t.trim_start_matches('\u{feff}')).map_err(|e| format!("JSONDecodeError: {e}"))
}

/// 종목 일별 자료를 받아 data\<code>_<start>.json 에 둔다. 최근에 받은 것이 있으면 그것을 쓴다
pub fn fetch_rows(code: &str, start: &str, use_cache_sec: u64) -> Result<Value, String> {
    let dd = data_dir();
    let _ = std::fs::create_dir_all(&dd);
    let path = dd.join(format!("{code}_{start}.json"));
    if use_cache_sec > 0 && path.exists() {
        let age = std::fs::metadata(&path).ok().and_then(|m| m.modified().ok()).and_then(|t| t.elapsed().ok());
        if let Some(a) = age {
            if a.as_secs_f64() < use_cache_sec as f64 {
                if let Ok(d) = read_json(&path) {
                    return Ok(d);
                }
            }
        }
    }
    let end = kst_fmt("%Y%m%d", 0);
    let got = fetch_ohlcv(code, start, &end).and_then(|px| fetch_investor(code, start).map(|inv| (px, inv)));
    let (px, inv) = match got {
        Ok(x) => x,
        Err(e) => {
            if path.exists() {
                // 접속 실패 - 이전에 받은 자료
                let mut d = read_json(&path)?;
                d["stale"] = Value::Bool(true);
                return Ok(d);
            }
            return Err(e);
        }
    };
    let mut rows = Vec::new();
    for (d, b) in &px {
        if d.as_str() < start {
            continue;
        }
        let i = inv.get(d);
        let mut r = json!({"date": b.date, "open": b.open, "high": b.high, "low": b.low, "close": b.close,
                           "volume": b.volume, "has_flow": i.is_some()});
        match i {
            Some(i) => {
                r["frgn"] = json!(i.frgn);
                r["inst"] = json!(i.inst);
                r["indiv"] = json!(i.indiv);
                r["hold"] = json!(i.hold);
            }
            None => {
                r["frgn"] = json!(0);
                r["inst"] = json!(0);
                r["indiv"] = json!(0);
                r["hold"] = json!("");
            }
        }
        rows.push(r);
    }
    let data = json!({"code": code, "start": start, "fetched": now_fmt("%Y-%m-%d %H:%M:%S"), "rows": rows});
    if let Ok(t) = serde_json::to_string(&data) {
        let _ = write_text_atomic(&path, &t);                // 검토 R1 · P7
    }
    Ok(data)
}

// ---------------------------------------------------------------- 일봉 · 주봉 · 월봉 시세 (일반 차트 · 주 / 월 보기)
/// 받는 기간 (년): 일봉 3 년 (일반 차트) · 주봉 10 년 (약 520 봉) · 월봉 20 년 (240 봉)
pub const PERIOD_YEARS: [(&str, i64); 3] = [("day", 3), ("week", 10), ("month", 20)];

pub fn period_years(unit: &str) -> Option<i64> {
    PERIOD_YEARS.iter().find(|x| x.0 == unit).map(|x| x.1)
}

/// 일봉 · 주봉 · 월봉 [날짜, 시가, 고가, 저가, 종가, 거래량] (수정주가). 날짜 = 그 날 · 그 주 · 그 달의 마지막 거래일.
/// 네이버 siseJson timeframe=day · week · month (파이썬 fetch_period)
pub fn fetch_period(code: &str, unit: &str) -> Result<Vec<Value>, String> {
    let years = period_years(unit).ok_or_else(|| format!("ValueError: unit 은 day · week · month: {unit}"))?;
    let end = kst_fmt("%Y%m%d", 0);
    let y: i64 = end[..4].parse().map_err(|_| "ValueError: 날짜".to_string())?;
    let start = format!("{:04}0101", y - years);
    let url = format!(
        "https://api.finance.naver.com/siseJson.naver?symbol={code}&requestType=1&startTime={start}&endTime={end}&timeframe={unit}"
    );
    let txt = net::get_text(&url, 15)?.trim().replace('\'', "\"");
    let rows: Value = serde_json::from_str(&txt).map_err(|e| format!("JSONDecodeError: {e}"))?;
    let rows = rows.as_array().ok_or("TypeError: 시세 자료 꼴이 다름")?;
    let gi = |r: &Value, k: usize| as_i(&r[k]).ok_or_else(|| "TypeError: 시세 숫자".to_string());
    let mut out = Vec::new();
    for r in rows.iter().skip(1) {
        out.push(json!({"date": vstr(&r[0]), "open": gi(r, 1)?, "high": gi(r, 2)?, "low": gi(r, 3)?, "close": gi(r, 4)?,
                        "volume": gi(r, 5)?}));
    }
    Ok(out)
}

/// 주봉 · 월봉 · 일봉을 받아 data\<code>_<unit>.json 에 둔다 (10 분 안에 받은 것이 있으면 그것, 받기 실패면 이전 것 + stale)
pub fn period_rows(code: &str, unit: &str, use_cache_sec: u64) -> Result<Value, String> {
    let dd = data_dir();
    let _ = std::fs::create_dir_all(&dd);
    let path = dd.join(format!("{code}_{unit}.json"));
    if use_cache_sec > 0 && path.exists() {
        let age = std::fs::metadata(&path).ok().and_then(|m| m.modified().ok()).and_then(|t| t.elapsed().ok());
        if age.map_or(false, |a| a.as_secs_f64() < use_cache_sec as f64) {
            if let Ok(d) = read_json(&path) {
                return Ok(d);                                // 깨진 캐시면 새로 받음 (검토 R5)
            }
        }
    }
    let rows = match fetch_period(code, unit) {
        Ok(r) => r,
        Err(e) => {
            if path.exists() {
                let mut d = read_json(&path)?;
                d["stale"] = Value::Bool(true);
                return Ok(d);
            }
            return Err(e);
        }
    };
    let data = json!({"code": code, "unit": unit, "fetched": now_fmt("%Y-%m-%d %H:%M:%S"), "rows": rows});
    write_text_atomic(&path, &pydumps(&data, false))?;     // 검토 R1 · P7
    Ok(data)
}

// ---------------------------------------------------------------- 매수평단
/// 누적 순매수 보유량 Q 와 가중평균 단가.
/// 순매수한 날: 평단 = (평단 x Q + 종가 x 순매수량) / (Q + 순매수량)
/// 순매도한 날: 평단 그대로, Q 만 줄어든다. Q 가 0 이하가 되면 0 으로 두고 다음 순매수에서 새로 시작한다.
pub fn avg_cost_series(prices: &[f64], nets: &[f64]) -> (Vec<Option<f64>>, Vec<f64>) {
    let mut avg: Option<f64> = None;
    let mut q = 0.0_f64;
    let (mut oa, mut oq) = (Vec::with_capacity(prices.len()), Vec::with_capacity(prices.len()));
    for (&p, &n) in prices.iter().zip(nets.iter()) {
        if n > 0.0 {
            match avg {
                Some(a) if q > 0.0 => {
                    avg = Some((a * q + p * n) / (q + n));
                    q += n;
                }
                _ => {
                    avg = Some(p);
                    q = n;
                }
            }
        } else if n < 0.0 {
            q = (q + n).max(0.0);
        }
        oa.push(avg);
        oq.push(q);
    }
    (oa, oq)
}

// ---------------------------------------------------------------- 거래량 · 자금 흐름
pub fn sma(xs: &[f64], n: usize) -> Vec<Option<f64>> {
    let n = n.max(1);
    let mut out = Vec::with_capacity(xs.len());
    let mut s = 0.0;
    for i in 0..xs.len() {
        s += xs[i];
        if i >= n {
            s -= xs[i - n];
        }
        out.push(if i + 1 >= n { Some(s / n as f64) } else { None });
    }
    out
}

pub fn rolling_sum(xs: &[f64], n: usize) -> Vec<f64> {
    let mut out = Vec::with_capacity(xs.len());
    let mut s = 0.0;
    for i in 0..xs.len() {
        s += xs[i];
        if i >= n {
            s -= xs[i - n];
        }
        out.push(s);
    }
    out
}

pub fn obv(closes: &[i64], vols: &[i64]) -> Vec<i64> {
    let mut out = Vec::with_capacity(closes.len());
    let mut v = 0i64;
    for i in 0..closes.len() {
        if i > 0 && closes[i] > closes[i - 1] {
            v += vols[i];
        } else if i > 0 && closes[i] < closes[i - 1] {
            v -= vols[i];
        }
        out.push(v);
    }
    out
}

/// 자금 흐름 지수 (Money Flow Index, 0 ~ 100)
pub fn mfi(h: &[f64], l: &[f64], c: &[f64], v: &[f64], n: usize) -> Vec<Option<f64>> {
    let tp: Vec<f64> = (0..c.len()).map(|i| (h[i] + l[i] + c[i]) / 3.0).collect();
    let (mut pos, mut neg) = (vec![0.0], vec![0.0]);
    for i in 1..tp.len() {
        let mf = tp[i] * v[i];
        pos.push(if tp[i] > tp[i - 1] { mf } else { 0.0 });
        neg.push(if tp[i] < tp[i - 1] { mf } else { 0.0 });
    }
    pos.truncate(tp.len());
    neg.truncate(tp.len());
    let (ps, ns) = (rolling_sum(&pos, n), rolling_sum(&neg, n));
    (0..tp.len())
        .map(|i| {
            if i < n {
                None
            } else if ns[i] == 0.0 {
                Some(100.0)
            } else {
                Some(100.0 - 100.0 / (1.0 + ps[i] / ns[i]))
            }
        })
        .collect()
}

// ---------------------------------------------------------------- 분석
fn rd(xs: &[Option<f64>], k: usize) -> Vec<Option<f64>> {
    xs.iter().map(|x| x.map(|v| pyround(v, k))).collect()
}

fn rdf(xs: &[f64], k: usize) -> Vec<Option<f64>> {
    xs.iter().map(|&v| Some(pyround(v, k))).collect()
}

fn arr(xs: &[Option<f64>]) -> Value {
    Value::Array(xs.iter().map(|x| fopt(*x)).collect())
}

fn hold_num(v: &Value) -> Option<f64> {
    // 외국인 보유 비율 (%) 글자 → 숫자, 없으면 None
    let s = vstr(v).replace('%', "").replace(',', "");
    s.trim().parse::<f64>().ok().filter(|x| x.is_finite()).map(|x| pyround(x, 2))
}

struct Sig {
    i: usize,
    date: String,
    kind: &'static str,
    score: usize,
}

/// 확인 조건 '60일선 위' · 'CMF 유입' 의 기간 (0.9.14)
const TREND_DAYS: usize = 60;
const CMF_DAYS: usize = 20;

/// 차이킨 자금 흐름 (Chaikin Money Flow, -1 ~ 1) - 파이썬 sfm_core.cmf 와 같은 식
pub fn cmf(h: &[f64], l: &[f64], c: &[f64], v: &[f64], n: usize) -> Vec<Option<f64>> {
    let mf: Vec<f64> = (0..c.len())
        .map(|i| if h[i] > l[i] { ((c[i] - l[i]) - (h[i] - c[i])) / (h[i] - l[i]) * v[i] } else { 0.0 })
        .collect();
    let (a, b) = (rolling_sum(&mf, n), rolling_sum(v, n));
    (0..c.len()).map(|i| if i + 1 >= n && b[i] != 0.0 { Some(a[i] / b[i]) } else { None }).collect()
}

/// 일별 자료 → 평단 · 지표 · 신호 · 백테스트
pub fn analyze(rows: &[Value], rule: &Value) -> Value {
    let rr = clean_rule(rule);                               // 범위 검사 (검토 P5)
    let gf = |k: &str| as_f(&rr[k]).unwrap_or(0.0);
    let (flat_days, vol_window, vol_mult, flow_days, mfi_days, exit_pct) =
        (gf("flat_days"), gf("vol_window") as usize, gf("vol_mult"), gf("flow_days") as usize, gf("mfi_days") as usize, gf("exit_pct"));
    let min_score = gf("min_score").trunc() as i64;
    let cost_pct = gf("cost_pct");

    let n = rows.len();
    let gi = |r: &Value, k: &str| as_i(&r[k]).unwrap_or(0);
    let dates: Vec<String> = rows.iter().map(|r| vstr(&r["date"])).collect();
    let ci: Vec<i64> = rows.iter().map(|r| gi(r, "close")).collect();
    let hi: Vec<i64> = rows.iter().map(|r| gi(r, "high")).collect();
    let li: Vec<i64> = rows.iter().map(|r| gi(r, "low")).collect();
    let oi: Vec<i64> = rows.iter().map(|r| gi(r, "open")).collect();
    let vi: Vec<i64> = rows.iter().map(|r| gi(r, "volume")).collect();
    let fr: Vec<i64> = rows.iter().map(|r| gi(r, "frgn")).collect();
    let ins: Vec<i64> = rows.iter().map(|r| gi(r, "inst")).collect();
    let ind: Vec<i64> = rows.iter().map(|r| gi(r, "indiv")).collect();
    let tf = |x: &[i64]| x.iter().map(|&v| v as f64).collect::<Vec<f64>>();
    let (c, h, l, v) = (tf(&ci), tf(&hi), tf(&li), tf(&vi));

    let (fa, fq) = avg_cost_series(&c, &tf(&fr));
    let (ia, iq) = avg_cost_series(&c, &tf(&ins));
    let (pa, pq) = avg_cost_series(&c, &tf(&ind));
    let tp: Vec<f64> = (0..n).map(|i| (h[i] + l[i] + c[i]) / 3.0).collect();
    let value: Vec<f64> = (0..n).map(|i| tp[i] * v[i]).collect();
    let vma = sma(&v, vol_window);
    let vratio: Vec<Option<f64>> = (0..n)
        .map(|i| match vma[i] {
            Some(m) if m != 0.0 => Some(v[i] / m),
            _ => None,
        })
        .collect();
    let f_amt: Vec<f64> = (0..n).map(|i| (fr[i] * ci[i]) as f64).collect();
    let i_amt: Vec<f64> = (0..n).map(|i| (ins[i] * ci[i]) as f64).collect();
    let p_amt: Vec<f64> = (0..n).map(|i| (ind[i] * ci[i]) as f64).collect();
    let f_flow = rolling_sum(&f_amt, flow_days);
    let i_flow = rolling_sum(&i_amt, flow_days);
    let f_cum = rolling_sum(&f_amt, n + 1);
    let i_cum = rolling_sum(&i_amt, n + 1);
    let p_cum = rolling_sum(&p_amt, n + 1);
    let ob = obv(&ci, &vi);
    let mf = mfi(&h, &l, &c, &v, mfi_days);
    let ma_t = sma(&c, TREND_DAYS);
    let cm = cmf(&h, &l, &c, &v, CMF_DAYS);

    let mut signals: Vec<Value> = Vec::new();
    let mut sigs: Vec<Sig> = Vec::new();
    let mut flat = 0.0_f64; // 외인평단이 오르지 않고 멈춰 있던 일수
    let mut was_below = false; // 전날 종가가 외인평단 아래였는가
    let mut last_chk: Vec<&str> = Vec::new(); // 마지막 날의 확인 조건 (조건검색, 0.9.15)
    for i in 0..n {
        let a = fa[i];
        let prev = if i > 0 { fa[i - 1] } else { None };
        let net = fr[i];
        let restart = a.is_some() && net > 0 && (i == 0 || fq[i - 1] <= 0.0); // 보유량 0 뒤 새로 시작
        let rising = match (a, prev) {
            (Some(a), Some(p)) => a > p + 1e-9 && !restart,
            _ => false,
        };
        let gap = match a {
            Some(a) if a != 0.0 => Some((c[i] / a - 1.0) * 100.0),
            _ => None,
        };
        let below = match a {
            Some(a) => c[i] < a * (1.0 - exit_pct / 100.0),
            None => false,
        };
        let mut chk: Vec<&str> = Vec::new();
        if let Some(vr) = vratio[i] {
            if vr >= vol_mult {
                chk.push("거래량");
            }
        }
        if f_flow[i] > 0.0 {
            chk.push("외인 자금 유입");
        }
        if i > 0 {
            if let (Some(m), Some(mp)) = (mf[i], mf[i - 1]) {
                if m > mp && m < 80.0 {
                    chk.push("MFI 상승");
                }
            }
        }
        if i > 0 && ob[i] > ob[i - 1] {
            chk.push("OBV 상승");
        }
        if ma_t[i].map_or(false, |m| c[i] > m) {               // 여기부터 0.9.14 - 타점은 그대로, 확인 조건만 늘림
            chk.push("60일선 위");
        }
        if f_flow[i] > 0.0 && i_flow[i] > 0.0 {
            chk.push("외인·기관 동반");
        }
        if cm[i].map_or(false, |x| x > 0.0) {
            chk.push("CMF 유입");
        }
        let mut sig: Option<(&'static str, &'static str)> = None;
        if a.is_some() {
            if below && !was_below {
                sig = Some(("SELL", "종가가 외인평단 아래로 이탈"));
            } else if !below && rising && flat >= flat_days {
                sig = Some(("BUY", "외인평단 상승 시작 (순매수 재개)"));
            } else if !below && restart {
                sig = Some(("BUY", "외인 순매수 재개 (평단 새로 시작)"));
            } else if !below && was_below {
                sig = Some(("BUY", "종가가 외인평단을 상향 돌파"));
            }
        }
        if let Some((kind, why)) = sig {
            let vr = match vratio[i] {
                Some(x) if x != 0.0 => fnum(pyround(x, 2)),
                _ => Value::Null,
            };
            signals.push(json!({
                "i": i, "date": dates[i], "type": kind, "why": why, "close": ci[i],
                "avg": pyround_i(a.unwrap()), "gap": fopt(gap.map(|g| pyround(g, 2))),
                "vratio": vr, "flow": pyround_i(f_flow[i]), "mfi": fopt(mf[i].map(|m| pyround(m, 1))),
                "checks": &chk, "score": chk.len()
            }));
            sigs.push(Sig { i, date: dates[i].clone(), kind, score: chk.len() });
        }
        flat = if rising { 0.0 } else { flat + 1.0 };
        was_below = below;
        last_chk = chk;
    }

    let (f_avg, i_avg, p_avg) = (rd(&fa, 0), rd(&ia, 0), rd(&pa, 0));
    let vratio_r = rd(&vratio, 2);
    let f_flow_r = rdf(&f_flow, 0);
    let mfi_r = rd(&mf, 1);
    let has_flow: Vec<Value> = rows.iter().map(|r| r.get("has_flow").cloned().unwrap_or(Value::Bool(true))).collect();

    let mut series = Map::new();
    series.insert("date".into(), json!(dates));
    series.insert("open".into(), json!(oi));
    series.insert("high".into(), json!(hi));
    series.insert("low".into(), json!(li));
    series.insert("close".into(), json!(ci));
    series.insert("volume".into(), json!(vi));
    series.insert("value".into(), arr(&rdf(&value, 0)));
    series.insert("frgn".into(), json!(fr));
    series.insert("inst".into(), json!(ins));
    series.insert("indiv".into(), json!(ind));
    series.insert("has_flow".into(), Value::Array(has_flow.clone()));
    series.insert("f_avg".into(), arr(&f_avg));
    series.insert("i_avg".into(), arr(&i_avg));
    series.insert("p_avg".into(), arr(&p_avg));
    series.insert("f_q".into(), arr(&rdf(&fq, 0)));
    series.insert("i_q".into(), arr(&rdf(&iq, 0)));
    series.insert("p_q".into(), arr(&rdf(&pq, 0)));
    series.insert("vma".into(), arr(&rd(&vma, 0)));
    series.insert("vratio".into(), arr(&vratio_r));
    series.insert("f_amt".into(), arr(&rdf(&f_amt, 0)));
    series.insert("f_flow".into(), arr(&f_flow_r));
    series.insert("f_cum".into(), arr(&rdf(&f_cum, 0)));
    series.insert("i_cum".into(), arr(&rdf(&i_cum, 0)));
    series.insert("p_cum".into(), arr(&rdf(&p_cum, 0)));
    series.insert("obv".into(), json!(ob));
    series.insert("mfi".into(), arr(&mfi_r));
    series.insert("i_amt".into(), arr(&rdf(&i_amt, 0)));
    series.insert("p_amt".into(), arr(&rdf(&p_amt, 0)));
    series.insert("hold".into(), arr(&rows.iter().map(|r| hold_num(&r["hold"])).collect::<Vec<_>>()));

    // ---- 지금 상태 (반올림된 series 로 - 파이썬판 current_state 와 같음)
    let state = if n == 0 {
        json!({})
    } else {
        let i = n - 1;
        let a = f_avg[i];
        let cc = c[i];
        let gap = match a {
            Some(a) if a != 0.0 => Some((cc / a - 1.0) * 100.0),
            _ => None,
        };
        let (zone, text) = match a {
            None => ("none", "외인평단 없음 (기간 안에 외국인 순매수가 없음)"),
            Some(a) if cc < a * (1.0 - exit_pct / 100.0) => ("below",   // 타점 (SELL) 과 같은 문턱 (2026-12-13 검토 P9)
                "종가가 외인평단 아래 - 규칙의 손절 조건 구간"),
            Some(a) => {
                let rising = i > 0 && f_avg[i - 1].map_or(false, |p| a > p);
                if rising {
                    ("rising", "종가가 외인평단 위 · 평단 상승 중 - 규칙의 보유 조건 구간")
                } else {
                    ("above", "종가가 외인평단 위 · 평단 멈춤 - 평단이 다시 오르는지 관찰")
                }
            }
        };
        json!({"date": dates[i], "close": ci[i], "f_avg": fopt(a), "i_avg": fopt(i_avg[i]), "p_avg": fopt(p_avg[i]),
               "gap": fopt(gap.map(|g| pyround(g, 2))), "zone": zone, "text": text,
               "vratio": fopt(vratio_r[i]), "f_flow": fopt(f_flow_r[i]), "mfi": fopt(mfi_r[i]),
               "frgn": fr[i], "has_flow": has_flow[i], "checks": last_chk, "last_signal": signals.last().cloned().unwrap_or(Value::Null)})
    };

    let bt = backtest(&dates, &oi, &ci, &sigs, min_score, cost_pct);
    json!({"series": Value::Object(series), "signals": signals, "state": state, "backtest": bt, "rule": rr})
}

/// 타점 다음 거래일 시가에 사고판다 (외국인 순매수는 장 마감 뒤 확정, 0.9.14). 왕복 비용 cost_pct % 는 팔 때 한 번에 뺀다.
/// 시가가 0 인 날 (거래 정지) 은 종가. 파이썬 sfm_core.backtest 와 같음
fn backtest(dates: &[String], open: &[i64], close: &[i64], signals: &[Sig], min_score: i64, cost_pct: f64) -> Value {
    let n = close.len();
    let keep = 1.0 - cost_pct / 100.0;
    let px_at = |j: usize| if open[j] != 0 { open[j] } else { close[j] };
    let mut trades: Vec<Value> = Vec::new();
    let mut rets: Vec<f64> = Vec::new();
    let mut spans: Vec<(usize, usize, i64, f64)> = Vec::new();  // 산 날 · 판 날 (보유 중 = n) · 산 값 · 비용 뺀 배율
    let mut pos: Option<(&Sig, usize, i64)> = None;
    let mut pending = Value::Null;
    let mut close_trade = |p: (&Sig, usize, i64), j: usize, px: i64, is_open: bool| {
        let (s, i0, px0) = p;
        let g = px as f64 / px0 as f64 * keep;
        let r = pyround((g - 1.0) * 100.0, 2);
        trades.push(json!({"in": dates[i0], "in_px": px0, "out": dates[j], "out_px": px, "ret": r,
                           "days": j - i0, "score": s.score, "open": is_open}));
        rets.push(r);
        spans.push((i0, if is_open { n } else { j }, px0, g));
    };
    for s in signals {
        let j = s.i + 1;
        if s.kind == "BUY" && pos.is_none() && s.score as i64 >= min_score {
            if j < n {
                pos = Some((s, j, px_at(j)));
            } else {
                pending = json!({"type": "BUY", "date": s.date});   // 마지막 날 타점 - 다음 거래일 시가 예정
            }
        } else if s.kind == "SELL" {
            if let Some(p) = pos {
                if j < n {
                    close_trade(p, j, px_at(j), false);
                    pos = None;
                } else {
                    pending = json!({"type": "SELL", "date": s.date});
                }
            }
        }
    }
    if let Some(p) = pos {
        close_trade(p, n - 1, close[n - 1], true);
    }
    // 최대 낙폭: 날마다 종가로 잰 자산이 그때까지의 최고에서 가장 많이 내려간 %
    let (mut eq, mut peak, mut mdd, mut k) = (1.0_f64, 1.0_f64, 0.0_f64, 0usize);
    let (mut h_peak, mut h_mdd) = (0.0_f64, 0.0_f64);
    for i in 0..n {
        let c = close[i] as f64;
        if k < spans.len() && spans[k].1 == i {
            eq *= spans[k].3;
            k += 1;
        }
        let m = if k < spans.len() && spans[k].0 <= i { eq * (c / spans[k].2 as f64) } else { eq };
        peak = peak.max(m);
        mdd = mdd.min(m / peak - 1.0);
        h_peak = h_peak.max(c);
        h_mdd = h_mdd.min(if h_peak != 0.0 { c / h_peak - 1.0 } else { 0.0 });
    }
    let wins = rets.iter().filter(|&&r| r > 0.0).count();
    let mut total = 1.0;
    for r in &rets {
        total *= 1.0 + r / 100.0;
    }
    let bh = if n == 0 { 0.0 } else { (close[n - 1] as f64 / close[0] as f64 * keep - 1.0) * 100.0 };
    let cnt = rets.len();
    let sum = pysum(rets.iter().copied()); // 파이썬 sum() 과 같은 보정 합산
    json!({
        "trades": trades, "count": cnt,
        "win_rate": if cnt > 0 { fnum(pyround(100.0 * wins as f64 / cnt as f64, 1)) } else { Value::Null },
        "avg_ret": if cnt > 0 { fnum(pyround(sum / cnt as f64, 2)) } else { Value::Null },
        "worst": if cnt > 0 { fnum(rets.iter().cloned().fold(f64::INFINITY, f64::min)) } else { Value::Null },
        "best": if cnt > 0 { fnum(rets.iter().cloned().fold(f64::NEG_INFINITY, f64::max)) } else { Value::Null },
        "total": pyround((total - 1.0) * 100.0, 2), "buy_hold": pyround(bh, 2),
        "mdd": pyround(mdd * 100.0, 2), "hold_mdd": pyround(h_mdd * 100.0, 2), "cost_pct": cost_pct, "pending": pending
    })
}

/// 다른 전략의 타점 목록 (screen::signals) 으로 백테스트 (0.9.15)
pub fn backtest_of(rows: &[Value], signals: &[Value], cost_pct: f64) -> Value {
    let gi = |k: &str| rows.iter().map(|r| as_i(&r[k]).unwrap_or(0)).collect::<Vec<i64>>();
    let dates: Vec<String> = rows.iter().map(|r| vstr(&r["date"])).collect();
    let sg: Vec<Sig> = signals
        .iter()
        .map(|s| Sig { i: as_i(&s["i"]).unwrap_or(0) as usize, date: vstr(&s["date"]), kind: if s["type"] == json!("BUY") { "BUY" } else { "SELL" }, score: 0 })
        .collect();
    backtest(&dates, &gi("open"), &gi("close"), &sg, 0, cost_pct)
}

pub fn run(code: &str, start: Option<&str>, rule: Option<&Value>, cache_sec: u64) -> Result<Value, String> {
    let s = load_settings();
    let st = match start {
        Some(x) if !x.is_empty() => x.to_string(),
        _ => vstr(&s["start"]),
    };
    let data = fetch_rows(code, &st, cache_sec)?;
    let rows = data["rows"].as_array().cloned().unwrap_or_default();
    let mut res = analyze(&rows, rule.unwrap_or(&s["rule"]));
    res["code"] = json!(code);
    res["fetched"] = data["fetched"].clone();
    res["stale"] = data.get("stale").cloned().unwrap_or(Value::Bool(false));
    res["start"] = data["start"].clone();
    Ok(res)
}
