//! 전투력 상황판 (sfm_power.py 를 옮김, v0.9.17). 값은 파이썬판과 같아야 한다 (tests\compare_full.py).
//! 종목마다 능력치 6 개 (추세 · 수급 · 거래 힘 · 재무 · 가치 · 안정, 0 ~ 100). 비중을 곱해 합치는 일은 화면 (power.js) 이 한다.
//! 지금 상태를 모은 점수이고 매수 · 매도 추천이 아니다.
use crate::engine;
use crate::fin;
use crate::market::{self, BASE};
use crate::py::*;
use crate::screen;
use crate::us;
use serde_json::{json, Map, Value};

const TOP: [(&str, usize); 2] = [("코스피", 100), ("코스닥", 50)];
const FIN: [&str; 5] = ["은행", "증권", "손해보험", "생명보험", "카드"]; // 부채비율을 보지 않는 업종
const DAYS: usize = 60; // 이만큼 일별 자료가 있어야 점수를 매긴다

fn arr(v: &Value) -> Vec<Value> {
    v.as_array().cloned().unwrap_or_default()
}

/// x 가 a 이면 0, b 이면 100 (사이는 곧은 선, 밖은 잘라 냄). a > b 이면 작을수록 높은 점수
pub fn lin(x: Option<f64>, a: f64, b: f64) -> Option<f64> {
    x.map(|x| ((x - a) / (b - a) * 100.0).min(100.0).max(0.0))
}

/// (값, 비중) 의 가중 평균 - 값이 없는 항목은 빼고 나머지 비중으로
pub fn wavg(ps: &[(Option<f64>, f64)]) -> Option<f64> {
    let ps: Vec<(f64, f64)> = ps.iter().filter_map(|(v, w)| v.map(|v| (v, *w))).collect();
    let t: f64 = ps.iter().map(|x| x.1).sum();
    if t != 0.0 { Some(pysum(ps.iter().map(|(v, w)| v * w)) / t) } else { None }
}

fn pre<I: IntoIterator<Item = f64>>(xs: I) -> Vec<f64> {
    let mut out = vec![0.0_f64];
    for x in xs {
        out.push(out[out.len() - 1] + x);
    }
    out
}

/// 하루의 점수 [추세, 수급, 거래 힘, 안정] 과 근거 값
pub struct Day {
    pub s: [Option<f64>; 4],
    pub r: Vec<(&'static str, Option<f64>)>,
}

/// 날마다 점수 - DAYS 일이 찬 날부터, 앞은 None
pub fn price_stats(rows: &[Value]) -> Vec<Option<Day>> {
    let n = rows.len();
    let col = |k: &str| rows.iter().map(|r| as_f(&r[k]).unwrap_or(0.0)).collect::<Vec<f64>>();
    let (c, v, frgn, inst) = (col("close"), col("volume"), col("frgn"), col("inst"));
    let fill = |x: Vec<f64>| x.iter().zip(&c).map(|(a, b)| if *a != 0.0 { *a } else { *b }).collect::<Vec<f64>>(); // 거래 정지일은 고가 · 저가가 0
    let (h, l) = (fill(col("high")), fill(col("low")));
    let (fa, _) = engine::avg_cost_series(&c, &frgn);
    let (cm, mf) = (engine::cmf(&h, &l, &c, &v, 20), engine::mfi(&h, &l, &c, &v, 14));
    let pc = pre(c.iter().copied());
    let pv = pre((0..n).map(|i| c[i] * v[i]));
    let pn = pre((0..n).map(|i| (frgn[i] + inst[i]) * c[i]));
    let lr: Vec<f64> = (0..n).map(|i| if i > 0 && c[i] > 0.0 && c[i - 1] > 0.0 { (c[i] / c[i - 1]).ln() } else { 0.0 }).collect();
    let mx = |x: &[f64]| x.iter().copied().fold(f64::MIN, f64::max);
    let mn = |x: &[f64]| x.iter().copied().fold(f64::MAX, f64::min);
    (0..n)
        .map(|i| {
            if i + 1 < DAYS {
                return None;
            }
            let k = c[i];
            let (m20, m60) = ((pc[i + 1] - pc[i - 19]) / 20.0, (pc[i + 1] - pc[i - 59]) / 60.0);
            if m20 == 0.0 || m60 == 0.0 {
                return None;
            }
            let (hi, lo) = (mx(&h[i - 59..=i]), mn(&l[i - 59..=i]));
            let (d20, m2060) = (Some(k / m20 - 1.0), Some(m20 / m60 - 1.0));
            let tr = wavg(&[(lin(d20, -0.10, 0.10), 35.0), (lin(m2060, -0.10, 0.10), 35.0), (if hi > lo { lin(Some(k), lo, hi) } else { None }, 30.0)]);
            let (v20, v5) = (pv[i + 1] - pv[i - 19], pv[i + 1] - pv[i - 4]);
            let r20 = if v20 > 0.0 { Some((pn[i + 1] - pn[i - 19]) / v20) } else { None };
            let r5 = if v5 > 0.0 { Some((pn[i + 1] - pn[i - 4]) / v5) } else { None };
            let gap = fa[i].filter(|a| *a != 0.0).map(|a| k / a - 1.0);
            let fl = wavg(&[(lin(r20, -0.10, 0.10), 50.0), (lin(r5, -0.15, 0.15), 25.0), (lin(gap, -0.10, 0.10), 25.0)]);
            let vs = |up: bool| pysum((i - 19..=i).filter(|&j| if up { c[j] > c[j - 1] } else { c[j] < c[j - 1] }).map(|j| v[j]));
            let (up, dn) = (vs(true), vs(false));
            let us = if up + dn != 0.0 { Some(up / (up + dn)) } else { None };
            let en = wavg(&[(lin(cm[i], -0.25, 0.25), 40.0), (lin(mf[i], 20.0, 80.0), 30.0), (lin(us, 0.3, 0.7), 30.0)]);
            let xs = &lr[i - 19..=i];
            let mu = pysum(xs.iter().copied()) / 20.0;
            let vol = (pysum(xs.iter().map(|x| (x - mu) * (x - mu))) / 19.0).sqrt() * 252.0_f64.sqrt();
            let dd = k / mx(&c[i - 59..=i]) - 1.0;
            let st = wavg(&[(lin(Some(vol), 0.90, 0.20), 60.0), (lin(Some(dd), -0.40, 0.0), 40.0)]);
            Some(Day {
                s: [tr, fl, en, st],
                r: vec![("d20", d20), ("m2060", m2060), ("pos60", if hi > lo { Some((k - lo) / (hi - lo)) } else { None }), ("r20", r20), ("r5", r5),
                        ("gap", gap), ("cmf", cm[i]), ("mfi", mf[i]), ("us", us), ("vol", Some(vol)), ("dd", Some(dd))],
            })
        })
        .collect()
}

fn r4(x: Option<f64>) -> Value {
    fopt(x.map(|x| pyround(x, 4)))
}

/// 재무 점수와 근거. 추정치는 빼고 값이 있는 마지막 기간을 쓴다
pub fn quality(f: &Value, bank: bool) -> (Option<f64>, Map<String, Value>) {
    let last = |kind: &str, title: &str| -> Vec<(String, f64)> {
        let t = &f[kind];
        let rs = arr(&t["rows"]);
        let Some(row) = rs.iter().find(|r| r["title"] == json!(title)) else { return Vec::new() };
        arr(&t["periods"]).iter().filter(|p| !truthy(&p["est"])).filter_map(|p| {
            let k = vstr(&p["key"]);
            row["values"].get(&k).and_then(|v| v.as_f64()).map(|v| (k, v))
        }).collect()
    };
    let end = |kind: &str, title: &str| last(kind, title).last().map(|x| x.1);
    let (mut g, mut gt) = (None, None);
    let op = last("quarter", "영업이익");
    if let Some((k, v)) = op.last() {
        let pk = format!("{}{}", slice_chars(k, 0, 4).parse::<i64>().unwrap_or(0) - 1, k.chars().skip(4).collect::<String>());
        if let Some(prev) = op.iter().find(|x| x.0 == pk).map(|x| x.1) {
            // 1 년 전이 적자면 배율이 뜻이 없어 점수만 위 · 아래 끝으로
            g = Some(if prev > 0.0 { v / prev - 1.0 } else if *v > 0.0 { 1.0 } else { -1.0 });
            gt = if prev <= 0.0 { Some(if *v > 0.0 { "up" } else { "loss" }) } else if *v < 0.0 { Some("down") } else { None };
        }
    }
    let (roe, opm) = (end("annual", "ROE"), end("annual", "영업이익률"));
    let debt = if bank { None } else { end("annual", "부채비율") };
    let mut m = Map::new();
    for (k, v) in [("roe", r4(roe)), ("opm", r4(opm)), ("debt", r4(debt)), ("g", r4(g)), ("gt", json!(gt))] {
        m.insert(k.into(), v);
    }
    (wavg(&[(lin(roe, 0.0, 20.0), 30.0), (lin(opm, 0.0, 20.0), 25.0), (lin(debt, 200.0, 40.0), 20.0), (lin(g, -0.3, 0.5), 25.0)]), m)
}

fn num(v: &Value) -> Option<f64> {
    if v.is_null() { None } else { market::n(&json!(vstr(v).replace('배', "").replace('원', ""))) }
}

/// 가치 점수와 근거 (추정 PER · EPS 가 있으면 그것부터)
pub fn value(info: &Value, close: f64) -> (Option<f64>, Map<String, Value>) {
    let t: std::collections::HashMap<String, Value> = arr(&get(info, "totalInfos")).iter().map(|x| (vstr(&get(x, "key")), get(x, "value"))).collect();
    let q = |k: &str| t.get(k).and_then(num);
    let nz = |x: Option<f64>| x.filter(|v| *v != 0.0);
    let (per, eps) = (nz(q("추정PER")).or_else(|| q("PER")), nz(q("추정EPS")).or_else(|| q("EPS")));
    let (pbr, dy) = (q("PBR"), q("배당수익률"));
    let up = nz(num(&get(&or_obj(&get(info, "consensusInfo")), "priceTargetMean"))).filter(|_| close != 0.0).map(|t| t / close - 1.0);
    let loss = eps.map_or(false, |e| e < 0.0);
    let mut m = Map::new();
    for (k, v) in [("per", r4(per)), ("pbr", r4(pbr)), ("div", r4(dy)), ("up", r4(up)), ("loss", json!(loss))] {
        m.insert(k.into(), v);
    }
    if per.is_none() && pbr.is_none() && up.is_none() && dy.is_none() && !loss {
        return (None, m);
    }
    let ps = if loss { Some(0.0) } else { lin(per, 30.0, 6.0) };
    (wavg(&[(ps, 35.0), (lin(pbr, 4.0, 0.5), 25.0), (lin(up, 0.0, 0.5), 25.0), (lin(Some(dy.unwrap_or(0.0)), 0.0, 5.0), 15.0)]), m)
}

/// 한 종목. 자료가 DAYS 일보다 짧으면 None
fn one(code: &str, group: &str, start: &str, rule: &Value) -> Result<Option<Value>, String> {
    let rows = arr(&engine::fetch_rows(code, start, 1800)?["rows"]);
    let ps = price_stats(&rows);
    let Some(p) = ps.last().and_then(|x| x.as_ref()) else { return Ok(None) };
    let mut r = Map::new();
    for (k, v) in &p.r {
        r.insert((*k).into(), r4(*v));
    }
    let (mut miss, mut q, mut v) = (0, None, None);
    match fin::summary(&json!(code)) {
        Ok(f) => {
            let (a, b) = quality(&f, FIN.contains(&group));
            q = a;
            r.extend(b);
        }
        Err(_) => miss += 1,
    }
    match market::get(&format!("{BASE}/stock/{code}/integration"), 1800) {
        Ok(j) => {
            let (a, b) = value(&j, as_f(&rows[rows.len() - 1]["close"]).unwrap_or(0.0));
            v = a;
            r.extend(b);
        }
        Err(_) => miss += 1,
    }
    let sg = arr(&engine::analyze(&rows, rule)["signals"]);
    let sell = sg.last().filter(|x| x["type"] == json!("SELL")).map(|x| rows.len() as i64 - 1 - as_i(&x["i"]).unwrap_or(0));
    let c: Vec<i64> = rows.iter().map(|x| as_i(&x["close"]).unwrap_or(0)).collect();
    let r1 = |x: Option<f64>| fopt(x.map(|x| pyround(x, 1)));
    let h: Vec<Value> = ps[ps.len().saturating_sub(21)..].iter().flatten().map(|d| json!(d.s.map(|x| x.map(pyround_i)))).collect();
    Ok(Some(json!({"c": code, "date": rows[rows.len() - 1]["date"], "st": [r1(p.s[0]), r1(p.s[1]), r1(p.s[2]), r1(q), r1(v), r1(p.s[3])],
        "h": h, "rsi": r1(screen::rsi(&c, 14)), "sell": sell, "miss": miss, "r": r})))
}

/// [[코드, 업종], ...] (한 번에 40 까지) → rows · short (자료가 짧음) · failed (받기 실패)
pub fn rows(items: &Value) -> Result<Value, String> {
    let s = engine::load_settings();
    // 규칙 설정의 시작일. 너무 가까우면 (60 거래일이 안 차면) 200 일쯤 앞 달의 1 일
    let start = vstr(&s["start"]).min(format!("{}01", slice_chars(&kst_ymd(200), 0, 6)));
    let jobs: Vec<(String, String)> = arr(items).iter().take(40).map(|x| (vstr(&x[0]).trim().to_uppercase(), vstr(&x[1]))).filter(|x| engine::is_kr(&x.0)).collect();
    let res = par_map(&jobs, 12, |x| one(&x.0, &x.1, &start, &s["rule"]));
    let (mut ok, mut short, mut failed) = (Vec::new(), Vec::new(), Vec::new());
    for (j, r) in jobs.iter().zip(res) {
        match r {
            Ok(Some(v)) => ok.push(v),
            Ok(None) => short.push(j.0.clone()),
            Err(_) => failed.push(j.0.clone()),
        }
    }
    Ok(json!({"rows": ok, "short": short, "failed": failed}))
}

/// 대상 종목 목록 (시가총액 큰 순서) 과 두 시장의 20 일 동향
pub fn base(extra: &Value) -> Result<Value, String> {
    let (every, trend) = std::thread::scope(|sc| {
        let t = sc.spawn(|| market::market_trend(20));
        let e = us::kr_every();
        (e, t.join().unwrap_or_else(|_| Err("RuntimeError: 시장 동향".into())))
    });
    let (every, trend) = (arr(&every?), trend?);
    if every.is_empty() {
        return Err("ValueError: 종목 목록을 받지 못했습니다. 잠시 뒤 다시 해 주세요.".into());
    }
    let want: Vec<String> = arr(extra).iter().map(|c| vstr(c).trim().to_uppercase()).filter(|c| engine::is_kr(c)).take(60).collect();
    let mut left = TOP;
    let mut out: Vec<Value> = Vec::new();
    for x in &every {
        let i = if x["sub"] == json!("코스피") { 0 } else { 1 };
        if left[i].1 > 0 {
            left[i].1 -= 1;
        } else if !want.contains(&vstr(&x["code"])) {
            continue;
        }
        out.push(json!({"c": x["code"], "n": x["name"], "m": if i == 0 { "KOSPI" } else { "KOSDAQ" }, "g": x["group"],
            "cap": pyround(x["cap"].as_f64().unwrap_or(0.0) / 1e8, 1), "px": x["price"], "pct": x["pct"]}));
    }
    let mut skipped: Vec<String> = Vec::new();
    for c in want {
        if !out.iter().any(|x| x["c"] == json!(c)) && !skipped.contains(&c) {
            skipped.push(c);
        }
    }
    Ok(json!({"time": kst_fmt("%Y-%m-%d %H:%M", 0), "stocks": out, "skipped": skipped, "market": trend["markets"]}))
}
