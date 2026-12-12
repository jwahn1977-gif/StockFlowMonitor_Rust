//! 일자별 브리핑 보고서 (sfm_brief.py 를 옮김).
//! 1) 규칙 기반 본문: 그날의 가격 · 거래량 · 투자자별 수급 · 매수평단 · 자금 흐름 지표 · 타점 · 분봉 흐름 · 관찰 포인트.
//! 2) AI 해설 (선택): Claude · Gemini · GPT 중 하나. 키는 config\ai_keys.json 또는 환경 변수에서 읽는다.
//!    본문의 숫자만 보내고, 계산은 하지 않게 한다 (숫자는 모두 규칙 기반 본문 값).
//! 보고서는 data\briefing\<코드>_<일자>.md 로 저장한다. 투자 판단 참고용이며 투자 권유가 아니다.
use crate::engine;
use crate::live;
use crate::net;
use crate::py::*;
use serde_json::{json, Map, Value};
use std::path::PathBuf;

/// (이름, 환경 변수, 기본 모델, 표시 이름)
pub const PROVIDERS: [(&str, &str, &str, &str); 3] = [
    ("claude", "ANTHROPIC_API_KEY", "claude-sonnet-5-5", "Claude"),
    ("gemini", "GEMINI_API_KEY", "gemini-2.5-flash", "Gemini"),
    ("gpt", "OPENAI_API_KEY", "gpt-4.1-mini", "GPT"),
];

fn key_path() -> PathBuf {
    engine::root().join("config").join("ai_keys.json")
}

fn brief_dir() -> PathBuf {
    engine::data_dir().join("briefing")
}

// ---------------------------------------------------------------- 숫자 표기
fn n0(x: &Value) -> String {
    match x.as_f64() {
        None => "-".into(),
        Some(v) => fmt_comma(v, 0),
    }
}

fn pct(x: Option<f64>) -> String {
    match x {
        None => "-".into(),
        Some(v) => format!("{:+.2}%", v),
    }
}

fn eok(x: Option<f64>) -> String {
    match x {
        None => "-".into(),
        Some(v) => format!("{} 억 원", fmt_comma(v / 1e8, 0)),
    }
}

fn dfmt(s: &str) -> String {
    format!("{}-{}-{}", slice_chars(s, 0, 4), slice_chars(s, 4, 6), slice_chars(s, 6, 8))
}

fn qty(x: &Value) -> String {
    match x.as_f64() {
        None => "-".into(),
        Some(v) => {
            let s = if v > 0.0 { "순매수" } else if v < 0.0 { "순매도" } else { "0" };
            format!("{s} {} 주", fmt_comma(v.abs(), 0))
        }
    }
}

fn f(v: &Value) -> Option<f64> {
    v.as_f64()
}

// ---------------------------------------------------------------- 분봉 요약
struct Intra {
    open: Value,
    high: Value,
    high_t: String,
    low: Value,
    low_t: String,
    am_ret: Option<f64>,
    pm_ret: Option<f64>,
    vol_am: f64,
    vol_pm: f64,
}

/// 그날 30 분봉 흐름 (최근 약 2 주 안의 날만 받을 수 있다)
fn intraday_summary(code: &str, date: &str) -> Option<Intra> {
    let bars: Vec<Value> = live::minute_bars(code, 30, 16)
        .ok()?
        .into_iter()
        .filter(|b| {
            let t = vstr(&b["t"]);
            let hm = slice_chars(&t, 8, 12);
            t.starts_with(date) && "0900" <= hm.as_str() && hm.as_str() < "1530" // 정규장만 (시간외 제외)
        })
        .collect();
    if bars.is_empty() {
        return None;
    }
    let num = |b: &Value, k: &str| as_f(&b[k]).unwrap_or(0.0);
    let (mut hi, mut lo) = (&bars[0], &bars[0]);
    for b in &bars[1..] {
        if num(b, "h") > num(hi, "h") {
            hi = b;
        }
        if num(b, "l") < num(lo, "l") {
            lo = b;
        }
    }
    let (first, _last) = (&bars[0], &bars[bars.len() - 1]);
    let am: Vec<&Value> = bars.iter().filter(|b| slice_chars(&vstr(&b["t"]), 8, 12).as_str() < "1200").collect();
    let pm: Vec<&Value> = bars.iter().filter(|b| slice_chars(&vstr(&b["t"]), 8, 12).as_str() >= "1200").collect();
    let hhmm = |b: &Value| {
        let t = vstr(&b["t"]);
        format!("{}:{}", slice_chars(&t, 8, 10), slice_chars(&t, 10, 12))
    };
    Some(Intra {
        open: first["o"].clone(),
        high: hi["h"].clone(),
        high_t: hhmm(hi),
        low: lo["l"].clone(),
        low_t: hhmm(lo),
        am_ret: am.last().map(|x| (num(x, "c") / num(first, "o") - 1.0) * 100.0),
        pm_ret: pm.last().map(|x| (num(x, "c") / num(pm[0], "o") - 1.0) * 100.0),
        vol_am: pysum(am.iter().map(|b| num(b, "v"))),
        vol_pm: pysum(pm.iter().map(|b| num(b, "v"))),
    })
    .map(|x| {
        let _ = &x.open;
        x
    })
}

// ---------------------------------------------------------------- 규칙 기반 본문
struct F {
    code: Value,
    name: Value,
    date: String,
    v: Map<String, Value>,
    signals: Vec<Value>,
    last_signal: Option<Value>,
    obv_up: bool,
    flow_days: i64,
}

impl F {
    fn g(&self, k: &str) -> &Value {
        self.v.get(k).unwrap_or(&Value::Null)
    }
    fn n(&self, k: &str) -> Option<f64> {
        self.g(k).as_f64()
    }
}

fn facts(res: &Value, i: usize) -> F {
    let s = &res["series"];
    let rule = &res["rule"];
    let gj = |k: &str, j: i64| -> Value {
        let a = s[k].as_array();
        match a {
            Some(a) if j >= 0 && (j as usize) < a.len() => a[j as usize].clone(),
            _ => Value::Null,
        }
    };
    let ii = i as i64;
    let g = |k: &str| gj(k, ii);
    let c = f(&g("close")).unwrap_or(0.0);
    let pc = f(&gj("close", ii - 1)).filter(|x| *x != 0.0);
    let chg = pc.map(|p| (c / p - 1.0) * 100.0);
    let fa = g("f_avg");
    let gap = |a: &Value| f(a).filter(|x| *x != 0.0).map(|a| (c / a - 1.0) * 100.0);
    let fd = as_i(&rule["flow_days"]).unwrap_or(5);
    let lo = (ii - fd + 1).max(0) as usize;
    let sum5 = |k: &str| -> f64 {
        let a = s[k].as_array().cloned().unwrap_or_default();
        pysum(a.iter().skip(lo).take(i + 1 - lo.min(i + 1)).map(|x| x.as_f64().unwrap_or(0.0)))
    };
    let sigs = res["signals"].as_array().cloned().unwrap_or_default();
    let sig_today: Vec<Value> = sigs.iter().filter(|x| x["i"].as_i64() == Some(ii)).cloned().collect();
    let last_signal = sigs.iter().filter(|x| x["i"].as_i64().map_or(false, |k| k < ii)).last().cloned();
    let obv = |j: usize| s["obv"][j].as_f64().unwrap_or(0.0);
    let obv_up = i > 0 && obv(i) > obv(i - 1);
    let amt = |k: &str| -> Value {
        let q = g(k);
        let q = if truthy(&q) { q } else { json!(0) };
        match (q.as_i64(), g("close").as_i64()) {
            (Some(a), Some(b)) => json!(a * b),
            _ => fnum(q.as_f64().unwrap_or(0.0) * c),
        }
    };
    let mut v = Map::new();
    for k in ["open", "high", "low", "close", "volume", "vma", "vratio", "value", "has_flow", "frgn", "inst", "indiv", "f_flow",
              "i_avg", "p_avg", "f_q", "i_q", "p_q", "mfi"] {
        v.insert(k.into(), g(k));
    }
    v.insert("f_avg".into(), fa.clone());
    v.insert("f_avg_prev".into(), gj("f_avg", ii - 1));
    v.insert("prev".into(), gj("close", ii - 1));
    v.insert("chg".into(), fopt(chg));
    v.insert("frgn_amt".into(), amt("frgn"));
    v.insert("inst_amt".into(), amt("inst"));
    v.insert("indiv_amt".into(), amt("indiv"));
    v.insert("frgn5".into(), json!(sum5("frgn")));
    v.insert("inst5".into(), json!(sum5("inst")));
    v.insert("indiv5".into(), json!(sum5("indiv")));
    v.insert("f_gap".into(), fopt(gap(&fa)));
    v.insert("i_gap".into(), fopt(gap(&g("i_avg"))));
    v.insert("p_gap".into(), fopt(gap(&g("p_avg"))));
    v.insert("mfi_prev".into(), gj("mfi", ii - 1));
    F {
        code: res["code"].clone(),
        name: res.get("name").cloned().unwrap_or(res["code"].clone()),
        date: vstr(&g("date")),
        v,
        signals: sig_today,
        last_signal,
        obv_up,
        flow_days: fd,
    }
}

fn zone_text(fx: &F) -> String {
    let (fa, c) = (fx.n("f_avg"), fx.n("close").unwrap_or(0.0));
    let Some(fa) = fa else {
        return "외인평단 없음 (계산 시작일 뒤로 외국인 순매수가 없음)".into();
    };
    if c < fa {
        return "종가가 외인평단 아래 - 규칙의 손절 조건 구간".into();
    }
    if let Some(p) = fx.n("f_avg_prev") {
        if fa > p {
            return "종가가 외인평단 위 · 외인평단 상승 - 규칙의 보유 조건 구간".into();
        }
    }
    "종가가 외인평단 위 · 외인평단 멈춤 - 평단이 다시 오르는지 관찰".into()
}

fn watch_points(fx: &F) -> Vec<String> {
    let mut pts = Vec::new();
    let c = fx.n("close").unwrap_or(0.0);
    if let Some(fa) = fx.n("f_avg").filter(|x| *x != 0.0) {
        if c < fa {
            pts.push(format!("외인평단 {} 원 회복 여부 (지금보다 {}) - 회복하면 규칙의 매수 조건 '외인평단 상향 돌파'.",
                             fmt_comma(fa, 0), pct(Some((fa / c - 1.0) * 100.0))));
        } else {
            pts.push(format!("외인평단 {} 원 지지 여부 (지금보다 {}) - 종가가 아래로 내려가면 규칙의 손절 조건.",
                             fmt_comma(fa, 0), pct(Some((fa / c - 1.0) * 100.0))));
        }
    }
    if truthy(fx.g("has_flow")) {
        let fr = fx.n("frgn").unwrap_or(0.0);
        let rising = matches!((fx.n("f_avg"), fx.n("f_avg_prev")), (Some(a), Some(p)) if a > p);
        if fr > 0.0 && rising {
            pts.push("외국인 순매수로 외인평단이 올라감 - 다음 날도 순매수가 이어지는지.".into());
        } else if fr < 0.0 {
            pts.push("외국인 순매도 - 순매도에서는 평단이 그대로이고 보유량만 줄어듦. 순매수 전환 시점이 다음 매수 조건.".into());
        }
    }
    if let Some(vr) = fx.n("vratio") {
        if vr >= 1.5 {
            pts.push(format!("거래량이 20 일 평균의 {:.2} 배 - 가격 움직임에 거래가 실림.", vr));
        } else if vr < 0.7 {
            pts.push(format!("거래량이 20 일 평균의 {:.2} 배 - 거래가 적어 신호의 신뢰도가 낮음.", vr));
        }
    }
    if let Some(m) = fx.n("mfi") {
        if m >= 80.0 {
            pts.push(format!("MFI {:.1} - 과매수 구간 (80 이상).", m));
        } else if m <= 20.0 {
            pts.push(format!("MFI {:.1} - 과매도 구간 (20 이하).", m));
        }
    }
    pts
}

fn sig_kind(s: &Value) -> &'static str {
    if s["type"] == json!("BUY") { "▲ 매수" } else { "▼ 손절" }
}

fn checks(s: &Value) -> String {
    let c: Vec<String> = s["checks"].as_array().cloned().unwrap_or_default().iter().map(vstr).collect();
    let j = c.join(" · ");
    if j.is_empty() { "없음".into() } else { j }
}

fn to_markdown(fx: &F, intra: &Option<Intra>, ai: Option<(&str, &str)>) -> String {
    let mut l: Vec<String> = Vec::new();
    let n0k = |k: &str| n0(fx.g(k));
    l.push(format!("# {} ({}) 일자별 브리핑 - {}", vstr(&fx.name), vstr(&fx.code), dfmt(&fx.date)));
    l.push(String::new());
    l.push(format!("**요약**: 종가 {} 원 ({}) · {}.", n0k("close"), pct(fx.n("chg")), zone_text(fx)));
    if !fx.signals.is_empty() {
        l.push(String::new());
        for s in &fx.signals {
            l.push(format!("**오늘 타점**: {} - {} (확인 조건 {} 개: {})", sig_kind(s), vstr(&s["why"]), as_i(&s["score"]).unwrap_or(0), checks(s)));
        }
    }
    l.push(String::new());
    l.push("## 1. 가격 · 거래량".into());
    l.push(String::new());
    l.push("| 항목 | 값 |".into());
    l.push("|---|---|".into());
    l.push(format!("| 시가 · 고가 · 저가 · 종가 | {} · {} · {} · {} |", n0k("open"), n0k("high"), n0k("low"), n0k("close")));
    l.push(format!("| 전일 대비 | {} (전일 종가 {}) |", pct(fx.n("chg")), n0k("prev")));
    l.push(format!("| 거래량 | {} 주 (20 일 평균의 {} 배) |", n0k("volume"),
                   fx.n("vratio").map(|v| format!("{v:.2}")).unwrap_or_else(|| "-".into())));
    l.push(format!("| 거래대금 (추정) | {} |", eok(fx.n("value"))));
    if let Some(x) = intra {
        l.push(format!("| 장중 고가 / 저가 시각 | {} ({}) / {} ({}) |", n0(&x.high), x.high_t, n0(&x.low), x.low_t));
        l.push(format!("| 오전 / 오후 등락 (30 분봉) | {} / {} |", pct(x.am_ret), pct(x.pm_ret)));
        let tot = x.vol_am + x.vol_pm;
        let tot = if tot == 0.0 { 1.0 } else { tot };
        l.push(format!("| 오전 / 오후 거래량 비중 | {:.0}% / {:.0}% |", 100.0 * x.vol_am / tot, 100.0 * x.vol_pm / tot));
    }
    l.push(String::new());
    l.push("## 2. 투자자별 수급".into());
    l.push(String::new());
    if !truthy(fx.g("has_flow")) {
        l.push("이날 투자자별 수급은 아직 없습니다 (장 마감 뒤 반영).".into());
    } else {
        l.push(format!("| 투자자 | 이날 | 금액 (추정) | 최근 {} 일 누적 |", fx.flow_days));
        l.push("|---|---|---|---|".into());
        for (nm, k) in [("외국인", "frgn"), ("기관", "inst"), ("개인", "indiv")] {
            l.push(format!("| {} | {} | {} | {} |", nm, qty(fx.g(k)), eok(fx.n(&format!("{k}_amt"))), qty(fx.g(&format!("{k}5")))));
        }
    }
    l.push(String::new());
    l.push("## 3. 투자자별 매수평단".into());
    l.push(String::new());
    l.push("| 투자자 | 매수평단 | 종가 대비 | 누적 보유량 (계산 시작일부터) |".into());
    l.push("|---|---|---|---|".into());
    for (nm, a, gp, q) in [("외국인", "f_avg", "f_gap", "f_q"), ("기관", "i_avg", "i_gap", "i_q"), ("개인", "p_avg", "p_gap", "p_q")] {
        l.push(format!("| {} | {} | {} | {} 주 |", nm, n0k(a), pct(fx.n(gp)), n0k(q)));
    }
    if let (Some(a), Some(p)) = (fx.n("f_avg"), fx.n("f_avg_prev")) {
        l.push(String::new());
        l.push(format!("외인평단 변화: {} → {} ({} 원).", fmt_comma(p, 0), fmt_comma(a, 0), fmt_comma_sign(a - p, 0)));
    }
    l.push(String::new());
    l.push("## 4. 자금 흐름 지표".into());
    l.push(String::new());
    l.push("| 지표 | 값 |".into());
    l.push("|---|---|".into());
    l.push(format!("| 외국인 {} 일 순매수 금액 | {} |", fx.flow_days, eok(fx.n("f_flow"))));
    let ms = |k: &str| if fx.g(k).is_null() { "-".to_string() } else { py_num_str(fx.g(k)) };
    l.push(format!("| MFI (자금 흐름 지수) | {} (전일 {}) |", ms("mfi"), ms("mfi_prev")));
    l.push(format!("| OBV | {} |", if fx.obv_up { "상승" } else { "하락 · 보합" }));
    l.push(String::new());
    l.push("## 5. 타점".into());
    l.push(String::new());
    if !fx.signals.is_empty() {
        for s in &fx.signals {
            l.push(format!("- {}: {}. 종가 {} · 외인평단 {} · 괴리 {} · 확인 조건 {}", sig_kind(s), vstr(&s["why"]), n0(&s["close"]), n0(&s["avg"]),
                           pct(s["gap"].as_f64()), checks(s)));
        }
    } else {
        l.push("- 이날 타점 없음.".into());
    }
    if let Some(ls) = &fx.last_signal {
        l.push(format!("- 직전 타점: {} {} - {} (종가 {})", dfmt(&vstr(&ls["date"])), sig_kind(ls), vstr(&ls["why"]), n0(&ls["close"])));
    }
    l.push(String::new());
    l.push("## 6. 관찰 포인트".into());
    l.push(String::new());
    let pts = watch_points(fx);
    if pts.is_empty() {
        l.push("- 특이 사항 없음.".into());
    }
    for p in pts {
        l.push(format!("- {p}"));
    }
    if let Some((text, label)) = ai {
        if !text.is_empty() {
            l.push(String::new());
            l.push(format!("## 7. AI 해설 ({label})"));
            l.push(String::new());
            l.push(py_strip(text).to_string());
        }
    }
    l.push(String::new());
    l.push("---".into());
    l.push(format!("평단 · 금액은 순매수량 × 종가로 만든 추정값입니다. 자료: 네이버 금융. 투자 판단 참고용이며 투자 권유가 아닙니다. 만든 시각 {}.",
                   now_fmt("%Y-%m-%d %H:%M")));
    l.join("\n")
}

// ---------------------------------------------------------------- AI 해설
fn load_keys() -> Value {
    read_json_file(&key_path()).filter(|v| v.is_object()).unwrap_or_else(|| json!({}))
}

fn ai_key(p: &str) -> String {
    let env = PROVIDERS.iter().find(|x| x.0 == p).map(|x| x.1).unwrap_or("");
    let d = load_keys();
    let k = d.get("keys").and_then(|k| k.get(p)).cloned().unwrap_or(Value::Null);
    let s = if truthy(&k) { vstr(&k) } else { std::env::var(env).unwrap_or_default() };
    py_strip(&s).to_string()
}

pub fn ai_status() -> Value {
    let d = load_keys();
    let prov = getd(&d, "provider", json!("claude"));
    let mut ps = Map::new();
    for (p, env, model, label) in PROVIDERS {
        let k = ai_key(p);
        let n = k.chars().count();
        let m = d.get("models").and_then(|m| m.get(p)).cloned().unwrap_or(json!(model));
        ps.insert(p.into(), json!({"label": label, "model": m, "has_key": !k.is_empty(), "env": env,
                                   "key_hint": if n > 8 { format!("…{}", slice_chars(&k, n - 4, n)) } else { String::new() }}));
    }
    json!({"provider": prov, "providers": Value::Object(ps)})
}

pub fn save_ai(provider: &str, model: &Value, key: &Value) -> Result<Value, String> {
    let mut d = load_keys();
    d["provider"] = json!(provider);
    if truthy(model) {
        if !d.get("models").map_or(false, |m| m.is_object()) {
            d["models"] = json!({});
        }
        d["models"][provider] = model.clone();
    }
    if truthy(key) {
        if !d.get("keys").map_or(false, |m| m.is_object()) {
            d["keys"] = json!({});
        }
        d["keys"][provider] = json!(py_strip(&vstr(key)));
    }
    write_json_file(&key_path(), &d, true)?;
    Ok(ai_status())
}

fn post(url: &str, body: &Value, headers: &[(&str, &str)]) -> Result<Value, String> {
    let mut h = vec![("Content-Type", "application/json")];
    h.extend_from_slice(headers);
    let raw = net::fetch(url, Some(pydumps(body, false).as_bytes()), &h, 90, None)?;
    serde_json::from_slice(&raw).map_err(|e| format!("JSONDecodeError: {e}"))
}

const SYSTEM: &str = "너는 한국 주식 시장의 수급 분석 보조자다. 주어진 브리핑 숫자만 근거로 한국어로 해설한다. \
숫자를 새로 계산하거나 지어내지 않는다. 매수 · 매도를 권하지 않고, 규칙상 어떤 조건 구간인지와 \
가격 · 거래량 · 투자자 수급 · 외인평단의 관계를 설명한다. 문단 3 ~ 5 개, 각 2 ~ 3 문장. \
마지막에 '확인할 것' 목록 3 개 이하.";

fn ai_comment(report_md: &str) -> Result<(String, String), String> {
    let st = ai_status();
    let p = vstr(&st["provider"]);
    let Some(&(_, env, _, label)) = PROVIDERS.iter().find(|x| x.0 == p) else {
        return Err(format!("KeyError: '{p}'"));
    };
    let key = ai_key(&p);
    if key.is_empty() {
        return Err(format!("RuntimeError: {label} API 키가 없습니다 (AI 설정에 넣거나 환경 변수 {env})."));
    }
    let model = vstr(&st["providers"][p.as_str()]["model"]);
    let prompt = format!("다음 일자별 브리핑을 해설해 줘.\n\n{report_md}");
    let text = match p.as_str() {
        "claude" => {
            let r = post("https://api.anthropic.com/v1/messages",
                &json!({"model": model, "max_tokens": 1500, "system": SYSTEM, "messages": [{"role": "user", "content": prompt}]}),
                &[("x-api-key", &key), ("anthropic-version", "2023-06-01")])?;
            r["content"].as_array().cloned().unwrap_or_default().iter()
                .filter(|b| b["type"] == json!("text")).map(|b| vstr(&getd(b, "text", json!("")))).collect::<String>()
        }
        "gemini" => {
            let r = post(&format!("https://generativelanguage.googleapis.com/v1beta/models/{model}:generateContent"),
                &json!({"systemInstruction": {"parts": [{"text": SYSTEM}]}, "contents": [{"role": "user", "parts": [{"text": prompt}]}]}),
                &[("x-goog-api-key", &key)])?;
            let mut t = String::new();
            for c in r["candidates"].as_array().cloned().unwrap_or_default() {
                for pt in c["content"]["parts"].as_array().cloned().unwrap_or_default() {
                    t.push_str(&vstr(&getd(&pt, "text", json!(""))));
                }
            }
            t
        }
        _ => {
            let auth = format!("Bearer {key}");
            let r = post("https://api.openai.com/v1/chat/completions",
                &json!({"model": model, "messages": [{"role": "system", "content": SYSTEM}, {"role": "user", "content": prompt}]}),
                &[("Authorization", &auth)])?;
            // 파이썬 r["choices"][0]["message"]["content"] (없으면 KeyError · 빈 목록이면 IndexError, null 이면 해설 없음)
            let ch = r.get("choices").ok_or_else(|| "KeyError: 'choices'".to_string())?;
            let c0 = ch.get(0).ok_or_else(|| "IndexError: list index out of range".to_string())?;
            let m = c0.get("message").ok_or_else(|| "KeyError: 'message'".to_string())?;
            match m.get("content").ok_or_else(|| "KeyError: 'content'".to_string())? {
                Value::Null => String::new(),
                c => vstr(c),
            }
        }
    };
    Ok((text, format!("{label} · {model}")))
}

// ---------------------------------------------------------------- 만들기
pub fn make(code: &str, date: &Value, use_ai: bool) -> Result<Value, String> {
    let s = engine::load_settings();
    let st = vstr(&s["start"]);
    let mut res = engine::run(code, Some(&st), Some(&s["rule"]), 600)?;
    res["name"] = s["stocks"].as_array().and_then(|a| a.iter().find(|x| vstr(&x["code"]) == code)).map(|x| x["name"].clone()).unwrap_or(json!(code));
    let dates: Vec<Value> = res["series"]["date"].as_array().cloned().unwrap_or_default();
    if dates.is_empty() {
        return Err("IndexError: list index out of range".into());
    }
    let i = dates.iter().position(|d| d == date).unwrap_or(dates.len() - 1);
    let fx = facts(&res, i);
    let intra = intraday_summary(code, &fx.date);
    let mut md = to_markdown(&fx, &intra, None);
    let mut ai_err = Value::Null;
    if use_ai {
        match ai_comment(&md) {
            Ok((text, label)) => md = to_markdown(&fx, &intra, Some((&text, &label))),
            Err(e) => {
                let (t, m) = e.split_once(": ").unwrap_or(("Exception", &e));
                ai_err = json!(format!("{t}: {}", take_chars(m, 300)));
            }
        }
    }
    let dir = brief_dir();
    std::fs::create_dir_all(&dir).map_err(|e| format!("OSError: {e}"))?;
    let path = dir.join(format!("{code}_{}.md", fx.date));
    // 파이썬판 (Windows 글자 모드) 과 같은 줄 끝
    let body = if cfg!(windows) { md.replace('\n', "\r\n") } else { md.clone() };
    std::fs::write(&path, body).map_err(|e| format!("OSError: {e}"))?;
    let rev: Vec<Value> = dates.iter().rev().cloned().collect();
    Ok(json!({"ok": true, "markdown": md, "path": path_str(&path), "date": fx.date, "dates": rev, "ai_error": ai_err}))
}
