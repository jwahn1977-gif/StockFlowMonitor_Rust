//! 재무 보기 (sfm_fin.py 를 옮김).
//! 1) 재무 요약 (키 없이): 네이버 금융 모바일 API - 연간 4 년 · 분기 6 개 (금액 단위 억 원, isConsensus = Y 는 증권사 추정치)
//! 2) 전체 재무제표: 금융감독원 DART OpenAPI (사용자가 발급받은 인증키 필요, config\dart.json 에만 저장)
//! 오류: 일부러 낸 안내 (ValueError) 는 글 그대로, 그 밖은 "종류: 내용" (화면 기능 _fin 규칙).
use crate::engine;
use crate::net;
use crate::py::*;
use regex::Regex;
use serde_json::{json, Map, Value};
use std::io::Read;
use std::path::PathBuf;
use std::sync::LazyLock;

const DART: &str = "https://opendart.fss.or.kr/api/";
const REPRT: [(&str, &str); 4] = [("11011", "사업보고서 (연간)"), ("11013", "1분기보고서"), ("11012", "반기보고서"), ("11014", "3분기보고서")];

fn key_path() -> PathBuf {
    engine::root().join("config").join("dart.json")
}

fn corp_path() -> PathBuf {
    engine::root().join("config").join("dart_corp.json")
}

fn num(x: &Value) -> Option<f64> {
    let s = if x.is_null() { String::new() } else { vstr(x) };
    let s = s.replace(',', "");
    let s = py_strip(&s);
    if ["", "-", "N/A", "None"].contains(&s) {
        return None;
    }
    parse_pyfloat(s)
}

fn g(o: &Value, k: &str) -> Value {
    o.get(k).cloned().unwrap_or(Value::Null)
}

fn arr(v: &Value) -> Vec<Value> {
    v.as_array().cloned().unwrap_or_default()
}

// ---------------------------------------------------------------- 1) 네이버 재무 요약
pub fn summary(code: &Value) -> Result<Value, String> {
    let code = vstr(code).to_uppercase();
    if !engine::is_kr(&code) {
        return Err("재무 보기는 국내 종목만 됩니다 (미국 종목은 공개 재무 자료를 받지 않음)".into());
    }
    let one = |kind: &str| -> Result<Value, String> {
        let d = net::get_json(&format!("https://m.stock.naver.com/api/stock/{code}/finance/{kind}"), 10)?;
        let fi = or_obj(&g(&d, "financeInfo"));
        let per: Vec<Value> = arr(&getd(&fi, "trTitleList", json!([])))
            .iter()
            .map(|t| json!({"key": t["key"], "title": vstr(&t["title"]).trim_end_matches('.'), "est": g(t, "isConsensus") == json!("Y")}))
            .collect();
        let rows: Vec<Value> = arr(&getd(&fi, "rowList", json!([])))
            .iter()
            .map(|r| {
                let mut vals = Map::new();
                if let Some(cols) = or_obj(&g(r, "columns")).as_object() {
                    for (k, v) in cols {
                        vals.insert(k.clone(), fopt(num(&g(&or_obj(v), "value"))));
                    }
                }
                json!({"title": r["title"], "values": Value::Object(vals)})
            })
            .collect();
        let mut about: Vec<(String, Value)> =
            or_obj(&g(&d, "corporationSummary")).as_object().map(|m| m.iter().map(|(k, v)| (k.clone(), v.clone())).collect()).unwrap_or_default();
        about.sort_by(|a, b| a.0.cmp(&b.0));
        let about: Vec<Value> = about.into_iter().map(|x| x.1).filter(truthy).collect();
        Ok(json!({"periods": per, "rows": rows, "about": about}))
    };
    let mut out = net::cached(&format!("fin|sum:{code}"), 1800, || Ok(json!({"annual": one("annual")?, "quarter": one("quarter")?})))?;
    out["code"] = json!(code);
    Ok(out)
}

// ---------------------------------------------------------------- 2) DART 인증키
fn key() -> String {
    read_json_file(&key_path()).map(|d| py_strip(&str_or(&g(&d, "key"))).to_string()).unwrap_or_default()
}

pub fn key_status() -> Value {
    let k = key();
    let n = k.chars().count();
    let masked = if n >= 12 {
        format!("{}…{}", take_chars(&k, 4), slice_chars(&k, n - 4, n))
    } else if !k.is_empty() {
        "설정됨".into()
    } else {
        String::new()
    };
    json!({"set": !k.is_empty(), "masked": masked, "path": path_str(&key_path())})
}

pub fn key_set(key: &Value) -> Result<Value, String> {
    let key: String = str_or(key).chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    let p = key_path();
    if let Some(d) = p.parent() {
        std::fs::create_dir_all(d).map_err(|e| format!("OSError: {e}"))?;
    }
    if key.is_empty() {
        if p.exists() {
            std::fs::remove_file(&p).map_err(|e| format!("OSError: {e}"))?;
        }
        return Ok(key_status());
    }
    if key.len() != 40 {
        return Err(format!("DART 인증키는 영문 · 숫자 40 자입니다 (지금 {} 자)", key.len()));
    }
    std::fs::write(&p, serde_json::to_string(&json!({"key": key})).unwrap_or_default()).map_err(|e| format!("OSError: {e}"))?;
    if corp_path().exists() {
        let _ = std::fs::remove_file(corp_path()); // 키를 바꾸면 회사 코드 목록도 다시 받음
    }
    Ok(key_status())
}

fn dart_url(api: &str, params: &[(&str, String)]) -> Result<String, String> {
    let k = key();
    if k.is_empty() {
        return Err("DART 인증키가 없습니다. [재무] 화면의 'DART 인증키' 칸에 넣어 주세요".into());
    }
    let mut p = params.to_vec();
    p.push(("crtfc_key", k));
    Ok(format!("{DART}{api}?{}", urlencode(&p)))
}

fn dart_json(api: &str, params: &[(&str, String)]) -> Result<Value, String> {
    let d = net::get_json(&dart_url(api, params)?, 20)?;
    let st = str_get(&d, "status");
    match st.as_str() {
        "000" => Ok(d),
        "013" => Ok(json!({"status": "013", "list": []})),
        _ => {
            let msg = match st.as_str() {
                "010" => "등록되지 않은 인증키입니다".to_string(),
                "011" => "사용할 수 없는 인증키입니다".to_string(),
                "012" => "접근할 수 없는 IP 입니다".to_string(),
                "020" => "오늘 요청 한도 (2 만 건) 를 넘었습니다".to_string(),
                "100" => "필드 값이 맞지 않습니다".to_string(),
                "800" => "DART 시스템 점검 중입니다".to_string(),
                _ => vstr(&getd(&d, "message", json!(""))),
            };
            Err(format!("DART 응답 {st}: {msg}"))
        }
    }
}

/// zip 의 첫 파일 풀기 (DART corpCode.xml 은 zip 안에 XML 하나)
fn unzip_first(raw: &[u8]) -> Result<Vec<u8>, String> {
    let bad = || "BadZipFile: File is not a zip file".to_string();
    let u16at = |i: usize| -> Result<usize, String> { raw.get(i..i + 2).map(|b| u16::from_le_bytes([b[0], b[1]]) as usize).ok_or_else(bad) };
    let u32at = |i: usize| -> Result<usize, String> {
        raw.get(i..i + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize).ok_or_else(bad)
    };
    // 끝에서 중앙 목록 끝 표시 (PK\x05\x06) 찾기
    let eocd = (0..raw.len().saturating_sub(21)).rev().find(|&i| raw[i..i + 4] == [0x50, 0x4b, 0x05, 0x06]).ok_or_else(bad)?;
    let cd = u32at(eocd + 16)?;
    if raw.get(cd..cd + 4) != Some(&[0x50, 0x4b, 0x01, 0x02][..]) {
        return Err(bad());
    }
    let method = u16at(cd + 10)?;
    let csize = u32at(cd + 20)?;
    let lho = u32at(cd + 42)?;
    let start = lho + 30 + u16at(lho + 26)? + u16at(lho + 28)?;
    let data = raw.get(start..start + csize).ok_or_else(bad)?;
    match method {
        0 => Ok(data.to_vec()),
        8 => {
            let mut out = Vec::new();
            flate2::read::DeflateDecoder::new(data).read_to_end(&mut out).map_err(|e| format!("BadZipFile: {e}"))?;
            Ok(out)
        }
        m => Err(format!("NotImplementedError: That compression method is not supported ({m})")),
    }
}

fn xml_unescape(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        let tail = &rest[i..];
        let Some(j) = tail.find(';') else {
            out.push_str(tail);
            return out;
        };
        let ent = &tail[1..j];
        let rep = match ent {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            e if e.starts_with("#x") => u32::from_str_radix(&e[2..], 16).ok().and_then(char::from_u32),
            e if e.starts_with('#') => e[1..].parse().ok().and_then(char::from_u32),
            _ => None,
        };
        match rep {
            Some(c) => {
                out.push(c);
                rest = &tail[j + 1..];
            }
            None => {
                out.push('&');
                rest = &tail[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// <list> 안의 바로 아래 tag 글자 (ElementTree findtext: 있고 비면 "", 없으면 None)
fn child_text(block: &str, tag: &str) -> Option<String> {
    let open = format!("<{tag}>");
    if let Some(i) = block.find(&open) {
        let rest = &block[i + open.len()..];
        let j = rest.find(&format!("</{tag}>"))?;
        let t = &rest[..j];
        let t = t.strip_prefix("<![CDATA[").and_then(|x| x.strip_suffix("]]>")).map(str::to_string).unwrap_or_else(|| xml_unescape(t));
        return Some(t);
    }
    if block.contains(&format!("<{tag}/>")) || block.contains(&format!("<{tag} />")) {
        return Some(String::new());
    }
    None
}

/// 종목 코드 (6 자리) → DART 고유번호 (8 자리). 회사 목록 (corpCode.xml, zip) 은 처음 한 번 받아 config 에 둔다
pub fn corp_code(code: &str) -> Result<(Value, Value), String> {
    let code = code.to_uppercase();
    let cp = corp_path();
    let fresh = std::fs::metadata(&cp)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.elapsed().ok())
        .map_or(false, |e| e.as_secs() < 30 * 86400);
    let mut m: Option<Value> = if fresh { read_json_file(&cp) } else { None };
    if m.is_none() {
        let raw = net::fetch(&dart_url("corpCode.xml", &[])?, None, &[], 60, None)?;
        if raw.get(..2) != Some(b"PK") {
            return Err(match net::parse_json(&String::from_utf8_lossy(&raw)) {
                Ok(d) => format!("DART 응답 {}: {}", py_num_str(&g(&d, "status")), py_num_str(&g(&d, "message"))),
                Err(_) => "DART 회사 목록을 받지 못했습니다".into(),
            });
        }
        let xml = String::from_utf8_lossy(&unzip_first(&raw)?).into_owned();
        let mut mm = Map::new();
        let mut rest = xml.as_str();
        while let Some(i) = rest.find("<list>") {
            let after = &rest[i + 6..];
            let end = after.find("</list>").unwrap_or(after.len());
            let block = &after[..end];
            let sc = child_text(block, "stock_code").unwrap_or_default();
            let sc = py_strip(&sc);
            if !sc.is_empty() {
                let o = |t: &str| child_text(block, t).map(Value::String).unwrap_or(Value::Null);
                mm.insert(sc.to_string(), json!([o("corp_code"), o("corp_name")]));
            }
            rest = &after[end..];
        }
        if let Some(d) = cp.parent() {
            std::fs::create_dir_all(d).map_err(|e| format!("OSError: {e}"))?;
        }
        std::fs::write(&cp, serde_json::to_string(&mm).unwrap_or_default()).map_err(|e| format!("OSError: {e}"))?;
        m = Some(Value::Object(mm));
    }
    let m = m.unwrap();
    match m.get(&code) {
        Some(v) => Ok((v[0].clone(), v[1].clone())),
        None => Err(format!("DART 에서 종목 {code} 의 회사를 찾지 못했습니다")),
    }
}

struct Key {
    k: &'static str,
    label: &'static str,
    sj: &'static str,
    ids: &'static [&'static str],
    names: &'static [&'static str],
}

// 주요 계정 (account_id 우선, 없으면 이름으로)
const KEYS: [Key; 18] = [
    Key { k: "rev", label: "매출액", sj: "IS", ids: &["ifrs-full_Revenue"], names: &["매출액", "수익(매출액)", "영업수익", "매출"] },
    Key { k: "cogs", label: "매출원가", sj: "IS", ids: &["ifrs-full_CostOfSales"], names: &["매출원가", "영업비용"] },
    Key { k: "gp", label: "매출총이익", sj: "IS", ids: &["ifrs-full_GrossProfit"], names: &["매출총이익"] },
    Key { k: "sga", label: "판매비와관리비", sj: "IS", ids: &["dart_TotalSellingGeneralAdministrativeExpenses"], names: &["판매비와관리비", "판매비와 관리비"] },
    Key { k: "op", label: "영업이익", sj: "IS", ids: &["dart_OperatingIncomeLoss"], names: &["영업이익", "영업이익(손실)"] },
    Key { k: "fin_inc", label: "금융수익", sj: "IS", ids: &["ifrs-full_FinanceIncome"], names: &["금융수익"] },
    Key { k: "fin_cost", label: "금융비용", sj: "IS", ids: &["ifrs-full_FinanceCosts"], names: &["금융비용", "금융원가"] },
    Key { k: "pbt", label: "법인세비용차감전순이익 (옛 경상이익 자리)", sj: "IS", ids: &["ifrs-full_ProfitLossBeforeTax"],
          names: &["법인세비용차감전순이익", "법인세비용차감전순이익(손실)"] },
    Key { k: "tax", label: "법인세비용", sj: "IS", ids: &["ifrs-full_IncomeTaxExpenseContinuingOperations"], names: &["법인세비용"] },
    Key { k: "ni", label: "당기순이익", sj: "IS", ids: &["ifrs-full_ProfitLoss"], names: &["당기순이익", "당기순이익(손실)"] },
    Key { k: "cfo", label: "영업활동 현금흐름", sj: "CF", ids: &["ifrs-full_CashFlowsFromUsedInOperatingActivities"],
          names: &["영업활동현금흐름", "영업활동으로 인한 현금흐름"] },
    Key { k: "cfi", label: "투자활동 현금흐름", sj: "CF", ids: &["ifrs-full_CashFlowsFromUsedInInvestingActivities"],
          names: &["투자활동현금흐름", "투자활동으로 인한 현금흐름"] },
    Key { k: "cff", label: "재무활동 현금흐름", sj: "CF", ids: &["ifrs-full_CashFlowsFromUsedInFinancingActivities"],
          names: &["재무활동현금흐름", "재무활동으로 인한 현금흐름"] },
    Key { k: "assets", label: "자산총계", sj: "BS", ids: &["ifrs-full_Assets"], names: &["자산총계"] },
    Key { k: "liab", label: "부채총계", sj: "BS", ids: &["ifrs-full_Liabilities"], names: &["부채총계"] },
    Key { k: "equity", label: "자본총계", sj: "BS", ids: &["ifrs-full_Equity"], names: &["자본총계"] },
    Key { k: "re", label: "이익잉여금", sj: "BS", ids: &["ifrs-full_RetainedEarnings"], names: &["이익잉여금", "이익잉여금(결손금)"] },
    Key { k: "prov", label: "충당부채 (유동 + 비유동)", sj: "BS", ids: &["ifrs-full_CurrentProvisions", "ifrs-full_NoncurrentProvisions"],
          names: &["유동충당부채", "비유동충당부채", "충당부채"] },
];

static RE_NORM: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[\s\x1c-\x1f()]").unwrap());

fn norm(s: &Value) -> String {
    RE_NORM.replace_all(&str_or(s), "").into_owned()
}

fn sj_name(s: &str) -> &str {
    match s {
        "BS" => "재무상태표",
        "IS" => "손익계산서",
        "CIS" => "포괄손익계산서",
        "CF" => "현금흐름표",
        "SCE" => "자본변동표",
        o => o,
    }
}

/// DART 단일회사 전체 재무제표. year 가 없으면 가장 최근 사업보고서를 찾는다. 금액 단위 원
pub fn statements(code: &Value, year: &Value, reprt: &Value, fs_div: &Value) -> Result<Value, String> {
    let rs = vstr(reprt);
    let reprt = if REPRT.iter().any(|x| x.0 == rs) { rs } else { "11011".into() };
    let fs_div = if vstr(fs_div).to_uppercase() == "OFS" { "OFS" } else { "CFS" };
    let (cc, cname) = corp_code(&vstr(code))?;
    let years: Vec<i64> = if truthy(year) {
        // 파이썬 int(year): 글자는 정수 글자만 (int("2025.0") 은 오류), 실수는 0 쪽으로 자름
        let y = match year {
            Value::String(s) => py_strip(s).replace('_', "").parse::<i64>().ok(),
            v => as_i(v),
        };
        vec![y.ok_or_else(|| format!("ValueError: invalid literal for int() with base 10: '{}'", vstr(year)))?]
    } else {
        let y = chrono::Datelike::year(&chrono::Local::now()) as i64;
        vec![y, y - 1, y - 2]
    };
    let mut lst: Vec<Value> = Vec::new();
    let mut y = 0;
    for yy in years {
        y = yy;
        let ccs = vstr(&cc);
        let v = net::cached(&format!("fin|fs:{ccs}:{y}:{reprt}:{fs_div}"), 3600, || {
            let d = dart_json("fnlttSinglAcntAll.json",
                &[("corp_code", ccs.clone()), ("bsns_year", y.to_string()), ("reprt_code", reprt.clone()), ("fs_div", fs_div.to_string())])?;
            Ok(getd(&d, "list", json!([])))
        })?;
        lst = arr(&v);
        if !lst.is_empty() {
            break;
        }
    }
    let rname = REPRT.iter().find(|x| x.0 == reprt).map(|x| x.1).unwrap_or("");
    if lst.is_empty() {
        if fs_div == "CFS" {
            return statements(code, year, &json!(reprt), &json!("OFS")); // 연결 재무제표가 없는 회사는 별도 재무제표로
        }
        return Err(format!("{} 의 {} 재무제표가 DART 에 없습니다 (아직 공시 전일 수 있음)", vstr(&cname), rname));
    }
    let r0 = &lst[0];
    let th_nm = or(&g(r0, "thstrm_nm"), json!("당기"));
    let mut cols: Vec<(&str, Value)> = vec![("th", th_nm.clone()), ("fr", or(&g(r0, "frmtrm_nm"), json!("전기")))];
    if reprt == "11011" && truthy(&g(r0, "bfefrmtrm_nm")) {
        cols.push(("bf", g(r0, "bfefrmtrm_nm")));
    }
    if reprt != "11011" {
        cols.push(("th_add", json!(format!("{} 누적", vstr(&th_nm)))));
    }
    let mut groups: Vec<(String, Vec<Value>)> = Vec::new();
    for r in &lst {
        let sj = vstr(&g(r, "sj_div"));
        let row = json!({"id": g(r, "account_id"), "name": py_strip(&str_or(&g(r, "account_nm"))), "detail": or(&g(r, "account_detail"), json!("")),
            "th": fopt(num(&g(r, "thstrm_amount"))), "fr": fopt(num(&g(r, "frmtrm_amount"))), "bf": fopt(num(&g(r, "bfefrmtrm_amount"))),
            "th_add": fopt(num(&g(r, "thstrm_add_amount"))), "ord": as_i(&or(&g(r, "ord"), json!(0))).unwrap_or(0)});
        match groups.iter_mut().find(|x| x.0 == sj) {
            Some(gr) => gr.1.push(row),
            None => groups.push((sj, vec![row])),
        }
    }
    for gr in groups.iter_mut() {
        gr.1.sort_by_key(|x| x["ord"].as_i64().unwrap_or(0));
    }
    let find = |s: &str| groups.iter().find(|x| x.0 == s).map(|x| x.1.clone());
    if find("IS").is_none() {
        if let Some(c) = find("CIS") {
            groups.push(("IS".into(), c)); // 손익계산서를 포괄손익계산서 하나로 낸 회사
        }
    }
    let find = |s: &str| groups.iter().find(|x| x.0 == s).map(|x| x.1.clone()).unwrap_or_default();
    let detail_ok = |x: &Value| x["detail"] == json!("") || x["detail"] == json!("-");
    let mut keys = Vec::new();
    for kk in KEYS.iter() {
        let gl = find(kk.sj);
        let mut rows: Vec<Value> =
            gl.iter().filter(|x| x["id"].as_str().map_or(false, |i| kk.ids.contains(&i)) && detail_ok(x)).cloned().collect();
        if rows.is_empty() {
            let nn: Vec<String> = kk.names.iter().map(|n| norm(&json!(n))).collect();
            rows = gl.iter().filter(|x| nn.contains(&norm(&x["name"])) && detail_ok(x)).take(if kk.k != "prov" { 1 } else { 2 }).cloned().collect();
        }
        if rows.is_empty() {
            continue;
        }
        let mut val = Map::new();
        for (c, _) in &cols {
            let vs: Vec<f64> = rows.iter().filter_map(|x| x[*c].as_f64()).collect();
            val.insert((*c).into(), if vs.is_empty() { Value::Null } else { json!(pysum(vs)) });
        }
        keys.push(json!({"k": kk.k, "label": kk.label, "sj": kk.sj, "values": Value::Object(val)}));
    }
    let gout: Vec<Value> = ["IS", "CF", "BS", "CIS", "SCE"]
        .iter()
        .filter(|s| groups.iter().any(|x| x.0 == **s))
        .map(|s| json!({"sj": s, "name": sj_name(s), "rows": find(s)}))
        .collect();
    Ok(json!({"corp": cname, "corp_code": cc, "year": y, "reprt": reprt, "reprt_name": rname, "fs_div": fs_div,
        "fs_name": if fs_div == "CFS" { "연결" } else { "별도" }, "cols": cols.iter().map(|(c, n)| json!({"k": c, "name": n})).collect::<Vec<_>>(),
        "groups": gout, "keys": keys, "currency": or(&g(r0, "currency"), json!("KRW"))}))
}
