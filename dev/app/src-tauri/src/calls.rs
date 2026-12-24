//! 화면에서 부르는 기능 (sfm_app.py 의 Api 를 옮김). 돌려주는 값은 모두 JSON.
//! 파이썬판 v0.9.9 (API 는 v0.9.7 과 같음) 의 화면 기능 전부 (일봉 분석 · 주 / 월 / 일반 차트 · 관심 종목 · 장중 감시 · 시장 동향 · 미국 · 재무 ·
//! 뉴스 · 공시 · 호가창 · 브리핑 · AI 해설 · 알림 · 계좌 평단 · 주문 계산). 실제 주문 기능은 없다 (계산 · 기록 · 알림만).
use crate::engine;
use crate::py::*;
use crate::{alert, brief, fin, live, market, news, portfolio, power, screen, store, us};
use serde_json::{json, Map, Value};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

pub const VERSION: &str = "0.9.17-RS";   // 판 번호를 올릴 때 Cargo.toml · tauri.conf.json · package.json · build_apk.bat 과 같이 (2026-12-13 빠뜨린 것 고침)

fn arg(args: &[Value], i: usize) -> &Value {
    args.get(i).unwrap_or(&Value::Null)
}

fn opt_str(v: &Value) -> Option<String> {
    if truthy(v) { Some(vstr(v)) } else { None }
}

fn ok(r: Value) -> Value {
    json!({"ok": true, "result": r})
}

fn wrap(r: Result<Value, String>) -> Value {
    match r {
        Ok(v) => ok(v),
        Err(e) => json!({"ok": false, "error": e}),
    }
}

/// 파이썬 _mk: 한국어 안내는 글 그대로, 그 밖은 "종류: 내용"
fn wrap_mk(r: Result<Value, String>) -> Value {
    wrap(r.map_err(|e| {
        let m = err_msg(&e);
        if has_hangul(&m) { m } else { e }
    }))
}

/// 파이썬 _fin · _pf · _alert: ValueError 는 내용만, 그 밖은 "종류: 내용"
fn wrap_ve(r: Result<Value, String>) -> Value {
    wrap(r.map_err(|e| e.strip_prefix("ValueError: ").map(str::to_string).unwrap_or(e)))
}

/// 인자가 없을 때만 기본값 (파이썬 기본 인자)
fn argd(args: &[Value], i: usize, d: Value) -> Value {
    args.get(i).cloned().unwrap_or(d)
}

fn locked<T>(f: impl FnOnce() -> T) -> T {
    let _g = engine::LOCK.lock().unwrap_or_else(|e| e.into_inner());
    f()
}

/// 숫자 인자 (없으면 기본값)
fn int_or(v: &Value, d: i64) -> i64 {
    if v.is_null() { d } else { as_i(v).unwrap_or(d) }
}

/// str(code or "").strip().upper()[:20]
fn code_norm(v: &Value) -> String {
    let s = if truthy(v) { vstr(v) } else { String::new() };
    take_chars(&s.trim().to_uppercase(), 20)
}

fn stocks(s: &Value) -> Vec<Value> {
    s["stocks"].as_array().cloned().unwrap_or_default()
}

fn str_list(v: &Value) -> Vec<String> {
    v.as_array().map(|a| a.iter().map(vstr).collect()).unwrap_or_default()
}

/// 설정을 잠그고 읽어 고친 뒤 저장
fn edit<F: FnOnce(&mut Value) -> Value>(f: F) -> Value {
    let _g = engine::LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut s = engine::load_settings();
    let out = f(&mut s);
    if let Err(e) = engine::save_settings(&s) {
        return json!({"ok": false, "error": e});
    }
    out
}

fn analyze(code: &str, refresh: bool, name: Option<String>) -> Value {
    let s = engine::load_settings();
    let st = vstr(&s["start"]);
    match engine::run(code, Some(&st), Some(&s["rule"]), if refresh { 0 } else { 600 }) {
        Ok(mut r) => {
            let nm = stocks(&s)
                .iter()
                .find(|x| vstr(&x["code"]) == code)
                .map(|x| x["name"].clone())
                .unwrap_or_else(|| json!(name.unwrap_or_else(|| code.to_string())));
            r["name"] = nm;
            ok(r)
        }
        Err(e) => json!({"ok": false, "error": e}),
    }
}

/// 관심 종목 목록: 국내 = 평단 분석 상태 (4 종목씩 함께 받음), 미국 = 시범판에서는 가격 없음. 그룹도 함께
fn overview(refresh: bool) -> Value {
    let s = engine::load_settings();
    let (start, rule) = (vstr(&s["start"]), s["rule"].clone());
    let all = stocks(&s);
    let kr: Vec<Value> = all.iter().filter(|x| engine::is_kr(&vstr(&x["code"]))).cloned().collect();
    let next = AtomicUsize::new(0);
    let res: Mutex<Map<String, Value>> = Mutex::new(Map::new());
    std::thread::scope(|sc| {
        for _ in 0..4usize.min(kr.len().max(1)) {
            sc.spawn(|| loop {
                let k = next.fetch_add(1, Ordering::SeqCst);
                if k >= kr.len() {
                    break;
                }
                let st = &kr[k];
                let code = vstr(&st["code"]);
                let o = match engine::run(&code, Some(&start), Some(&rule), if refresh { 0 } else { 600 }) {
                    Ok(r) => {
                        let mut bt = r["backtest"].as_object().cloned().unwrap_or_default();
                        bt.shift_remove("trades"); // 키 차례 그대로 (remove 는 마지막 키를 빈자리로 옮김)
                        json!({"code": code, "name": st["name"], "market": "KR", "state": r["state"], "bt": Value::Object(bt),
                               "fetched": r["fetched"], "stale": r["stale"]})
                    }
                    Err(e) => json!({"code": code, "name": st["name"], "market": "KR", "error": e}),
                };
                res.lock().unwrap().insert(code, o);
            });
        }
    });
    let mut res = res.into_inner().unwrap();
    if !kr.is_empty() {
        // 목록 줄의 당일 시세 (시가 · 고가 · 저가 · 현재가 · 등락 · 거래량 · 시장) - 한 번에 받음, 실패하면 q 없음
        if let Ok(qs) = live::quotes(&kr.iter().map(|x| vstr(&x["code"])).collect::<Vec<_>>()) {
            for q in qs {
                if let Some(o) = q.get("code").and_then(|c| res.get_mut(&vstr(c))) {
                    o["q"] = q;
                }
            }
        }
    }
    let usl: Vec<&Value> = all.iter().filter(|x| !engine::is_kr(&vstr(&x["code"]))).collect();
    if !usl.is_empty() {
        let q: Vec<Value> = us::us_quotes(&usl.iter().map(|x| vstr(&x["code"])).collect::<Vec<_>>()).unwrap_or_default();
        for x in usl {
            let code = vstr(&x["code"]);
            // 파이썬 {x["code"]: x for x in ...}.get(code) or {} - 같은 코드가 여럿이면 마지막
            let y = q.iter().rev().find(|y| vstr(&y["code"]) == code).cloned().filter(truthy).unwrap_or(json!({}));
            let sym = or(&get(&y, "symbol"), json!(code.split('.').next().unwrap_or("")));
            res.insert(code.clone(), json!({"code": code, "name": x["name"], "market": "US", "price": get(&y, "price"),
                                            "pct": get(&y, "pct"), "symbol": sym}));
        }
    }
    let list: Vec<Value> = all.iter().filter_map(|x| res.get(&vstr(&x["code"])).cloned()).collect();
    json!({"stocks": list, "groups": s.get("groups").cloned().unwrap_or(json!([])),
           "recent": s.get("recent").cloned().unwrap_or(json!([])), "ui": s.get("ui").cloned().unwrap_or(json!({})),
           "favs": s.get("favs").cloned().unwrap_or(json!([]))})
}

fn add_stock(code: &Value, name: &Value, group: &Value) -> Value {
    let raw = vstr(code).trim().to_uppercase();
    let looks_kr = engine::is_kr(&raw)
        || (!raw.is_empty()
            && raw.chars().count() <= 6
            && raw.chars().all(char::is_alphanumeric)
            && raw.chars().next().map_or(false, |c| c.is_ascii_digit()));
    let mut name = opt_str(name);
    let code = if looks_kr {
        let c: String = raw.chars().filter(|c| c.is_alphanumeric()).take(6).collect();
        if c.chars().count() != 6 {
            return json!({"ok": false, "error": "국내 종목 코드는 6 자리입니다 (예: 005930)."});
        }
        if name.is_none() {
            match crate::net::get_json(&format!("https://m.stock.naver.com/api/stock/{c}/basic"), 15) {
                Ok(d) => name = Some(opt_str(&d["stockName"]).unwrap_or_else(|| c.clone())),
                Err(_) => return json!({"ok": false, "error": format!("종목 코드 {c} 을(를) 찾지 못했습니다.")}),
            }
        }
        c
    } else {
        if name.is_none() {
            return json!({"ok": false, "error": "미국 종목은 이름 · 기호로 [찾기] 한 뒤 골라 주세요."});
        }
        raw
    };
    let name = name.unwrap();
    let group = opt_str(group);
    let (c2, n2) = (code.clone(), name.clone());
    let r = edit(move |s| {
        if !stocks(s).iter().any(|x| vstr(&x["code"]) == c2) {
            if let Some(a) = s["stocks"].as_array_mut() {
                a.push(json!({"code": c2, "name": n2}));
            }
        }
        if let Some(g) = &group {
            if s.get("groups").is_none() {
                s["groups"] = json!([]);
            }
            for gr in s["groups"].as_array_mut().into_iter().flatten() {
                if vstr(&gr["name"]) == *g && !str_list(&gr["codes"]).contains(&c2) {
                    if let Some(a) = gr["codes"].as_array_mut() {
                        a.push(json!(c2));
                    }
                }
            }
        }
        json!({"ok": true})
    });
    if r["ok"] == json!(false) {
        return r;
    }
    json!({"ok": true, "code": code, "name": name})
}

fn set_options(start: &Value, rule: &Value) -> Value {
    edit(|s| {
        let st: String = vstr(start).chars().filter(|c| c.is_ascii_digit()).collect();
        if st.len() == 8 {
            s["start"] = json!(st);
        }
        // 기본 규칙에 있는 값만 받고, 형 · 범위를 engine::clean_rule 로 맞춘다 (2026-12-12 검토 P5, 파이썬 set_options 와 같음)
        let defr = engine::default_settings()["rule"].clone();
        let mut merged = s["rule"].clone();
        if let (Some(m), Some(mo)) = (rule.as_object(), merged.as_object_mut()) {
            for (k, v) in m {
                if defr.get(k).is_some() {
                    mo.insert(k.clone(), v.clone());
                }
            }
        }
        s["rule"] = engine::clean_rule(&merged);
        json!({"ok": true, "settings": s.clone()})
    })
}

/// 일봉 (3 년) · 주봉 · 월봉: {code, unit, rows: [{date, open, high, low, close, volume}], fetched, stale} (파이썬 chart_period)
fn chart_period(code: &Value, unit: &Value) -> Value {
    let u = unit.as_str().filter(|u| engine::period_years(u).is_some());
    let Some(u) = u else {
        return json!({"ok": false, "error": format!("unit 은 day · week · month 만 됩니다: {}", vstr(unit))});
    };
    match engine::period_rows(&vstr(code), u, 600) {
        Ok(d) => ok(json!({"code": code, "unit": unit, "rows": get(&d, "rows"), "fetched": get(&d, "fetched"),
                           "stale": getd(&d, "stale", json!(false))})),
        Err(e) => json!({"ok": false, "error": e}),
    }
}

/// 국내 종목 지금 시세: {code: {price, chg, pct, open, high, low, volume, value, status, time, mkt}} - 6 자리 코드만, 200 개까지
fn quotes(codes: &Value) -> Value {
    // 파이썬 [str(c) for c in (codes or []) if isinstance(c, str) and len(c) == 6][:200]
    let items: Vec<Value> = match codes {
        v if !truthy(v) => vec![],
        Value::Array(a) => a.clone(),
        Value::Object(o) => o.keys().map(|k| json!(k)).collect(),
        Value::String(_) => vec![], // 글자 하나씩 - 6 자리가 아님
        Value::Bool(_) => return json!({"ok": false, "error": "TypeError: 'bool' object is not iterable"}),
        Value::Number(n) => {
            let t = if n.is_f64() { "float" } else { "int" };
            return json!({"ok": false, "error": format!("TypeError: '{t}' object is not iterable")});
        }
        Value::Null => vec![],
    };
    let cs: Vec<String> = items.iter().filter_map(|c| c.as_str()).filter(|c| c.chars().count() == 6).map(str::to_string).take(200).collect();
    if cs.is_empty() {
        return ok(json!({}));
    }
    match live::quotes(&cs) {
        Ok(qs) => {
            let mut m = Map::new();
            for q in qs {
                if truthy(&get(&q, "code")) {
                    m.insert(vstr(&q["code"]), q);
                }
            }
            ok(Value::Object(m))
        }
        Err(e) => json!({"ok": false, "error": e}),
    }
}

/// 화면이 부르는 이름 → 기능
pub fn dispatch(name: &str, args: &[Value]) -> Value {
    let a = |i: usize| arg(args, i);
    match name {
        "info" => json!({"version": VERSION, "settings": engine::load_settings()}),
        "analyze" => analyze(&vstr(a(0)), truthy(a(1)), opt_str(a(2))),
        "overview" => overview(truthy(a(0))),
        "fav_toggle" => {
            let code = code_norm(a(0));
            edit(|s| {
                let mut f = str_list(&s["favs"]);
                if f.contains(&code) {
                    f.retain(|c| *c != code);
                } else if !code.is_empty() {
                    f.push(code.clone());
                }
                s["favs"] = json!(f);
                json!({"ok": true, "favs": f})
            })
        }
        "prefs_set" => {
            let key = vstr(a(0));
            if !["list_sort", "list_show", "us_show", "menu_hide", "hdr_fold", "left_hide", "hidden_codes", "show_hidden"].contains(&key.as_str()) {
                return json!({"ok": false, "error": format!("알 수 없는 설정: {key}")});
            }
            let val = match key.as_str() {
                // 머리글에서 뺀 메뉴 (보기 이름 목록) - 빠진 메뉴는 [더보기] 안에 남음
                "menu_hide" => json!(a(1).as_array().map(|l| l.iter().filter_map(|v| v.as_str()).map(|v| take_chars(v, 12)).take(20).collect::<Vec<_>>())
                    .unwrap_or_default()),
                // 관심 종목 목록에서 숨긴 종목 (지우지 않음 - '숨긴 종목 보기' 로 다시 보임)
                "hidden_codes" => json!(a(1).as_array().map(|l| l.iter().filter_map(|v| v.as_str()).map(|v| take_chars(v, 20)).take(500).collect::<Vec<_>>())
                    .unwrap_or_default()),
                "hdr_fold" | "left_hide" | "show_hidden" => json!(truthy(a(1))),
                _ => a(1).clone(),
            };
            edit(|s| {
                if !s.get("ui").map_or(false, |u| u.is_object()) {
                    s["ui"] = json!({});
                }
                s["ui"][key.as_str()] = val;
                json!({"ok": true})
            })
        }
        "recent_touch" => {
            let code = code_norm(a(0));
            edit(|s| {
                let mut r: Vec<String> = str_list(&s["recent"]).into_iter().filter(|c| *c != code).collect();
                if !code.is_empty() {
                    r.insert(0, code.clone());
                }
                r.truncate(200);
                s["recent"] = json!(r);
                json!({"ok": true, "recent": r})
            })
        }
        "add_stock" => add_stock(a(0), a(1), a(2)),
        "remove_stock" => {
            let code = vstr(a(0));
            let group = opt_str(a(1));
            edit(|s| {
                if s.get("groups").is_none() {
                    s["groups"] = json!([]);
                }
                match &group {
                    Some(g) => {
                        for gr in s["groups"].as_array_mut().into_iter().flatten() {
                            if vstr(&gr["name"]) == *g {
                                gr["codes"] = json!(str_list(&gr["codes"]).into_iter().filter(|c| *c != code).collect::<Vec<_>>());
                            }
                        }
                    }
                    None => {
                        let keep: Vec<Value> = stocks(s).into_iter().filter(|x| vstr(&x["code"]) != code).collect();
                        s["stocks"] = json!(keep);
                        for gr in s["groups"].as_array_mut().into_iter().flatten() {
                            gr["codes"] = json!(str_list(&gr["codes"]).into_iter().filter(|c| *c != code).collect::<Vec<_>>());
                        }
                    }
                }
                json!({"ok": true})
            })
        }
        "groups_set" => {
            let groups = a(0).clone();
            edit(|s| {
                let known: Vec<String> = stocks(s).iter().map(|x| vstr(&x["code"])).collect();
                let (mut out, mut seen) = (Vec::new(), Vec::<String>::new());
                for g in groups.as_array().cloned().unwrap_or_default() {
                    let nm = take_chars(vstr(g.get("name").unwrap_or(&json!(""))).trim(), 30);
                    if nm.is_empty() || seen.contains(&nm) {
                        continue;
                    }
                    seen.push(nm.clone());
                    let mut codes: Vec<String> = Vec::new();
                    for c in str_list(g.get("codes").unwrap_or(&Value::Null)) {
                        if !codes.contains(&c) && known.contains(&c) {
                            codes.push(c);
                        }
                    }
                    out.push(json!({"name": nm, "codes": codes}));
                }
                s["groups"] = json!(out);
                json!({"ok": true, "groups": out})
            })
        }
        "stocks_order" => {
            let codes = str_list(a(0));
            edit(|s| {
                let mut st = stocks(s);
                st.sort_by_key(|x| codes.iter().position(|c| *c == vstr(&x["code"])).unwrap_or(1_000_000));
                s["stocks"] = json!(st);
                json!({"ok": true})
            })
        }
        "set_options" => set_options(a(0), a(1)),
        // ---- 일자별 브리핑 · AI
        "briefing" => match brief::make(&vstr(a(0)), a(1), truthy(a(2))) {
            Ok(v) => v,
            Err(e) => json!({"ok": false, "error": e}),
        },
        "ai_status" => brief::ai_status(),
        "ai_save" => {
            let p = vstr(a(0));
            if !brief::PROVIDERS.iter().any(|x| x.0 == p) {
                return json!({"ok": false});
            }
            brief::save_ai(&p, a(1), a(2)).unwrap_or_else(|e| json!({"ok": false, "error": e}))
        }
        "open_path" => open_path(&vstr(a(0))),
        "csv_save" => csv_save(a(0), a(1)),
        // 타점 전략 · 조건검색 · 목표가 / 리포트 · 일정 (v0.9.15)
        "strategies" => wrap_ve(screen::strategies(a(0))),
        "screen" => wrap_ve(screen::screen(&vstr(&argd(args, 0, json!("KOSPI"))), int_or(a(1), 100))),
        "stock_info" => wrap_ve(screen::stock_info(a(0))),
        "calendar" => wrap_ve(screen::calendar()),
        "power_base" => wrap_ve(power::base(a(0))),
        "power_rows" => wrap_ve(power::rows(a(0))),
        // ---- 장중 감시
        "live_snapshot" => ok(live::snapshot()),
        "live_chart" => wrap(live::chart(&vstr(a(0)), int_or(a(1), 5))),
        // ---- 일봉 (3 년) · 주봉 · 월봉 시세 (일반 차트 · 주 / 월 보기), 화면 아래 지수 띠, 관심 종목 시세 (20 초마다)
        "chart_period" => chart_period(a(0), &argd(args, 1, json!("week"))),
        "index_quote" => wrap(live::indices().map(Value::from)),
        "quotes" => quotes(a(0)),
        // ---- 미국 시장 · 시장 지도
        "us_snapshot" => ok(us::us_snapshot()),
        "us_chart" => wrap(us::us_chart(&vstr(a(0)), int_or(a(1), 365))),
        "us_search" => wrap(us::us_search(&vstr(a(0)))),
        "us_watch_set" => locked(|| wrap(us::us_watch_set(&a(0).as_array().cloned().unwrap_or_default()))),
        "market_map" => wrap(us::market_map(&vstr(&argd(args, 0, json!("us"))), int_or(a(1), 200))),
        "sector_flow" => ok(us::sector_flow(&a(0).as_array().cloned().unwrap_or_default(), int_or(a(1), 5))),
        "sector_fav" => locked(|| wrap(us::sector_fav(a(0)))),
        // ---- 계좌 평단 (사용자가 넣은 매매 기록, 이 PC · 앱 전용 저장소에만)
        // 시세를 받는 동안 잠금을 쥐지 않음 (2026-12-12 검토 R8 · P3). 계좌 파일은 tmp + rename 으로 저장되어 읽기만은 안전
        "portfolio" => ok(portfolio::summary(&or(a(0), Value::Null))),
        "pf_history" => wrap_ve(portfolio::history(&or(a(0), Value::Null))),
        "pf_price" => wrap_ve(portfolio::price_at(a(0), a(1))),
        "pf_fee" => ok(portfolio::fee_quote(a(0), a(1), a(2), a(3), a(4))),
        // ---- 주문 계산 칸: 계좌 목록 · [미리계산] (계산만, 주문은 내지 않음 - 실제 주문은 증권사 앱에서)
        "pf_accounts" => locked(|| ok(portfolio::accounts())),
        "order_preview" => locked(|| ok(portfolio::order_preview(a(0), a(1), a(2), a(3), a(4)))),
        "account_save" => locked(|| wrap_ve(portfolio::account_save(&or_obj(a(0))))),
        "account_del" => locked(|| wrap_ve(portfolio::account_del(a(0)))),
        "portfolio_add" => locked(|| wrap_ve(portfolio::add(&or_obj(a(0))))),
        "portfolio_del" => locked(|| wrap_ve(portfolio::remove(a(0)))),
        "my_trades" => locked(|| ok(portfolio::trades_of(a(0)))),
        "drawings_get" => locked(|| ok(store::drawings_get(a(0)))),
        "drawings_set" => locked(|| wrap(store::drawings_set(a(0), a(1)))),
        // ---- 재무 (네이버 요약 · DART 전체 재무제표)
        "fin_summary" => wrap_ve(fin::summary(a(0))),
        "dart_status" => ok(fin::key_status()),
        "dart_key" => locked(|| wrap_ve(fin::key_set(a(0)))),
        "fin_statements" => wrap_ve(fin::statements(a(0), &or(a(1), Value::Null), &argd(args, 2, json!("11011")), &argd(args, 3, json!("CFS")))),
        // ---- 뉴스 · 시황 뉴스 · 공시 · 현재가
        "news_stock" => wrap(news::stock_news(&vstr(a(0)), &argd(args, 1, json!(1)), &json!(20))),
        "news_market" => wrap(news::market_news(&argd(args, 0, json!("mainnews")), &argd(args, 1, json!(1)), &json!(20))),
        "disclosures" => wrap(news::disclosures(&vstr(a(0)), &argd(args, 1, json!(1)), &json!(20))),
        "disclosure_body" => wrap(news::disclosure_body(&vstr(a(0)), a(1))),
        "quote_board" => wrap(news::quote_board(&vstr(a(0)))),
        "quote_more" => wrap(news::quote_more(&vstr(a(0)))),   // 호가창 정보 칸 2 쪽 · 1 분 선 그림 (v0.9.12)
        "trades_1m" => wrap(news::trades_1m(&vstr(a(0)), a(1))),   // 1 분 단위 체결 (다음 금융, 2026-12-12)
        // ---- 매매동향 · 시장 동향
        "stock_flow" => wrap_mk(market::stock_flow(&vstr(a(0)), int_or(a(1), 20))),
        "market_trend" => wrap_mk(market::market_trend(int_or(a(0), 20))),
        "market_rank" => wrap_mk(market::market_rank(&vstr(&argd(args, 0, json!("up"))), &vstr(&argd(args, 1, json!("KOSPI"))),
                                                     int_or(a(2), 30), truthy(a(3)))),
        "market_themes" => wrap_mk(market::themes(int_or(a(0), 60))),
        "theme_stocks" => wrap_mk(market::theme_stocks(int_or(a(0), 0), int_or(a(1), 40))),
        "flow_rank" => wrap_mk(market::flow_rank(&vstr(&argd(args, 0, json!("KOSPI"))), int_or(a(1), 5), int_or(a(2), 15))),
        "broker_trades" => wrap_mk(market::broker_trades(&vstr(a(0)), int_or(a(1), 5))),
        "short_sell" => wrap_mk(market::short_sell(&vstr(a(0)), int_or(a(1), 20))),
        "market_funds" => wrap_mk(market::market_funds(int_or(a(0), 20))),
        // ---- 알림 · 예약 매매 (조건이 맞으면 알림만, 실제 주문은 하지 않음)
        "alert_status" => ok(alert::status()),
        "alert_save" => wrap_ve(alert::rule_save(&or_obj(a(0)))),
        "alert_del" => wrap_ve(alert::rule_del(a(0))),
        "alert_toggle" => wrap_ve(alert::rule_toggle(a(0), truthy(a(1)))),
        "alert_enable" => wrap_ve(alert::set_enabled(truthy(a(0)))),
        "alert_check" => wrap_ve(alert::check(true, "all")),
        "alert_test" => ok(json!(alert::test())),
        _ => json!({"ok": false, "error": format!("AttributeError: 'Api' object has no attribute '{name}'")}),
    }
}

/// 보고서 파일 · 폴더를 탐색기로 연다 (프로그램 data 폴더 안만)
/// 표를 CSV 로 data\export 에 저장 (엑셀이 한글을 바로 읽게 BOM · CRLF)
fn csv_save(name: &Value, text: &Value) -> Value {
    let nm: String = vstr(&or(name, json!("table"))).chars().map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).take(60).collect();
    let d = engine::data_dir().join("export");
    let p = d.join(format!("{}_{}.csv", nm, kst_fmt("%Y%m%d_%H%M%S", 0)));
    let t = str_or(text).replace("\r\n", "\n").replace('\n', "\r\n");
    match std::fs::create_dir_all(&d).and_then(|_| std::fs::write(&p, format!("\u{feff}{t}"))) {
        Ok(_) => json!({"ok": true, "path": path_str(&p)}),
        Err(e) => json!({"ok": false, "error": format!("OSError: {e}")}),
    }
}

fn open_path(path: &str) -> Value {
    // 두 경로를 실제 경로로 바꾼 뒤 비교 - data\..\..\파일 이 검사를 지나가지 않게 (2026-12-13 검토 R4)
    let (Ok(p), Ok(data)) = (std::fs::canonicalize(path), std::fs::canonicalize(engine::data_dir())) else {
        return json!({"ok": false});
    };
    if !p.starts_with(&data) {
        return json!({"ok": false});
    }
    let p = std::path::PathBuf::from(p.to_string_lossy().trim_start_matches(r"\\?\").to_string());   // 탐색기는 \\?\ 꼴을 못 읽음
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let r = std::process::Command::new("explorer.exe").arg("/select,").arg(&p).creation_flags(0x08000000).spawn();
        return json!({"ok": r.is_ok()});
    }
    #[cfg(not(windows))]
    {
        let _ = p;
        json!({"ok": false})
    }
}
