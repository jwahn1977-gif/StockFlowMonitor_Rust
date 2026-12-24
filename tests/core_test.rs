//! 평단 식 검증 (파이썬판 tests/test_core.py 를 옮김) - 기준 엑셀 화면(삼성전자평단 시트, 11/30 ~ 12/09 행)의 값과 대조
use serde_json::{json, Value};
use sfm_rs_lib::engine as c;

const PX: [f64; 8] = [191100.0, 194800.0, 195700.0, 200500.0, 190900.0, 186100.0, 181500.0, 182400.0];
const FR: [f64; 8] = [5325042.0, 3194658.0, 1058446.0, 1966214.0, -2262327.0, -1204146.0, -92000.0, -137000.0];
const IN: [f64; 8] = [-1050190.0, -259984.0, 505683.0, 1541220.0, 1753183.0, -174871.0, 144000.0, -107000.0];
const PE: [f64; 8] = [-4172339.0, -2788603.0, -1497907.0, -3312609.0, 714660.0, 1264431.0, 0.0, 0.0];
const F_REF: [f64; 8] = [186476.0, 188692.0, 189260.0, 190731.0, 190731.0, 190731.0, 190731.0, 190731.0];
const I_REF: [f64; 8] = [211956.0, 211956.0, 211517.0, 210679.0, 209103.0, 209103.0, 208922.0, 208922.0];
const P_REF: [f64; 8] = [238333.0, 238333.0, 238333.0, 238333.0, 237888.0, 237041.0, 237041.0, 237041.0];

/// 첫 행 뒤의 (평단, Q) 를 알고 있을 때 나머지 행을 같은 식으로 잇는다
fn seeded(avg0: f64, q0: f64, px: &[f64], nets: &[f64]) -> Vec<f64> {
    let (mut avg, mut q, mut out) = (avg0, q0, vec![avg0]);
    for (p, n) in px[1..].iter().zip(nets[1..].iter()) {
        if *n > 0.0 {
            avg = (avg * q + p * n) / (q + n);
            q += n;
        } else {
            q = (q + n).max(0.0);
        }
        out.push(avg);
    }
    out
}

fn check(got: &[f64], r: &[f64], tol: f64) {
    for (g, r) in got.iter().zip(r.iter()) {
        assert!((g - r).abs() / r <= tol, "{got:?} vs {r:?}");
    }
}

#[test]
fn foreign() {
    check(&seeded(186476.0, 8805492.0, &PX, &FR), &F_REF, 1e-5);
}

#[test]
fn inst() {
    check(&seeded(211956.0, 18219563.0 + 259984.0, &PX, &IN), &I_REF, 3e-4);
}

#[test]
fn indiv() {
    check(&seeded(238333.0, 75460000.0 + 7599119.0, &PX, &PE), &P_REF, 3e-4);
}

#[test]
fn series_same_formula() {
    let (a, q) = c::avg_cost_series(&[100.0, 110.0, 120.0, 90.0, 80.0], &[10.0, 10.0, -5.0, 0.0, 15.0]);
    assert_eq!(a[0], Some(100.0));
    assert!((a[1].unwrap() - 105.0).abs() < 1e-7);
    assert!((a[2].unwrap() - 105.0).abs() < 1e-7);
    assert!((a[4].unwrap() - (105.0 * 15.0 + 80.0 * 15.0) / 30.0).abs() < 1e-7);
    assert_eq!(q, vec![10.0, 20.0, 15.0, 15.0, 30.0]);
}

#[test]
fn reset() {
    let (a, q) = c::avg_cost_series(&[100.0, 110.0, 90.0], &[10.0, -20.0, 5.0]);
    assert_eq!(q[1], 0.0);
    assert_eq!(a[2], Some(90.0));
}

#[test]
fn signals() {
    let px = [100, 100, 101, 104, 106, 103, 98, 97];
    let fr = [10, 0, 0, 5, 5, 0, -3, 0];
    let rows: Vec<Value> = px
        .iter()
        .zip(fr.iter())
        .enumerate()
        .map(|(i, (p, f))| {
            json!({"date": format!("202601{:02}", i + 1), "open": p, "high": p + 1, "low": p - 1, "close": p,
                   "volume": 1000, "frgn": f, "inst": 0, "indiv": -f})
        })
        .collect();
    let r = c::analyze(&rows, &Value::Null);
    let kinds: Vec<(String, String)> = r["signals"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| (s["date"].as_str().unwrap().to_string(), s["type"].as_str().unwrap().to_string()))
        .collect();
    assert!(kinds.contains(&("20260104".into(), "BUY".into())), "{kinds:?}");
    assert!(kinds.contains(&("20260107".into(), "SELL".into())), "{kinds:?}");
}

/// 2026-12-13 검토 R6: 오류 글의 인증키 가리기
#[test]
fn redact_keys() {
    let s = sfm_rs_lib::net::redact("https://opendart.fss.or.kr/api/list.json?corp_code=1&crtfc_key=abcdef123&x=1: Connection Failed");
    assert!(!s.contains("abcdef123"), "{s}");
    assert!(s.contains("crtfc_key=***&x=1"), "{s}");
}

/// 2026-12-13 검토 P8 · R11: 날짜는 기기 시간대가 아니라 KST
#[test]
fn kst_dates() {
    let k = chrono::Utc::now() + chrono::TimeDelta::hours(9);
    assert_eq!(sfm_rs_lib::py::kst_fmt("%Y%m%d", 0), k.format("%Y%m%d").to_string());
    assert_eq!(sfm_rs_lib::py::kst_fmt("%Y%m%d", 1), (k - chrono::TimeDelta::days(1)).format("%Y%m%d").to_string());
}

/// 0.9.14: 백테스트 = 타점 다음 거래일 시가 + 왕복 비용, 확인 조건 추가 (파이썬 tests/test_ind_v0914.py 와 같은 뜻)
#[test]
fn backtest_next_open() {
    let px = [100, 100, 101, 104, 106, 103, 98, 97];
    let fr = [10, 0, 0, 5, 5, 0, -3, 0];
    let rows: Vec<Value> = (0..px.len())
        .map(|i| json!({"date": format!("202601{:02}", i + 1), "open": px[i] + 1, "high": px[i] + 2, "low": px[i] - 1, "close": px[i],
                        "volume": 1000, "frgn": fr[i], "inst": 0, "indiv": 0}))
        .collect();
    let b = c::analyze(&rows, &json!({"cost_pct": 1.0}))["backtest"].clone();
    let t = &b["trades"][0];
    // 첫날 매수 타점 → 둘째 날 시가 101, 7 일째 손절 타점 → 8 일째 시가 98
    assert_eq!((t["in"].as_str(), t["in_px"].as_i64()), (Some("20260102"), Some(101)));
    assert_eq!((t["out"].as_str(), t["out_px"].as_i64()), (Some("20260108"), Some(98)));
    assert!((t["ret"].as_f64().unwrap() - ((98.0 / 101.0 * 0.99 - 1.0) * 100.0)).abs() < 0.006, "{t}");
    assert!(b["pending"].is_null());
    let last = c::analyze(&rows[..7], &Value::Null)["backtest"].clone();
    assert_eq!(last["pending"]["type"], "SELL");
}

/// 0.9.15: 이동평균 교차 · 볼린저 타점 날짜, 보고서 기한 (파이썬 tests/test_screen_v0915.py 와 같은 값)
#[test]
fn strategy_days() {
    use sfm_rs_lib::screen as sc;
    let rows = |px: &[i64]| -> Vec<Value> {
        px.iter().enumerate().map(|(i, p)| json!({"date": format!("{}", 20260101 + i), "open": p, "high": p + 2, "low": p - 2, "close": p, "volume": 1000})).collect()
    };
    let got = |px: &[i64], k: &str| -> Vec<(i64, String)> {
        sc::signals(&rows(px), k, &[]).iter().map(|s| (s["i"].as_i64().unwrap(), s["type"].as_str().unwrap().to_string())).collect()
    };
    let px = [vec![100; 25], vec![110; 5], vec![80; 10]].concat();
    assert_eq!(got(&px, "ma"), vec![(25, "BUY".to_string()), (31, "SELL".to_string())]);
    let mut px: Vec<i64> = (0..30).map(|i| 100 + 2 * (i % 2)).collect();
    px.extend([120, 121, 90]);
    let b: Vec<_> = got(&px, "boll").into_iter().filter(|x| x.0 >= 30).collect();
    assert_eq!(b, vec![(30, "BUY".to_string()), (32, "SELL".to_string())]);
    let d = sc::report_due(chrono::NaiveDate::from_ymd_opt(2026, 12, 24).unwrap());
    assert_eq!(d.iter().map(|x| x["date"].as_str().unwrap()).collect::<Vec<_>>(), ["2027-03-31", "2027-05-17", "2027-08-16"]);
}

/// 0.9.16: 휴대폰 백그라운드 감시 시간표 (깨워 둘 초, 다음 알람까지 초)
#[test]
fn watch_plan_times() {
    use sfm_rs_lib::alert::watch_plan as p;
    let at = |d: u32, h: u32, m: u32| chrono::NaiveDate::from_ymd_opt(2026, 12, d).unwrap().and_hms_opt(h, m, 0).unwrap(); // 24 일 = 목요일
    assert_eq!(p(at(24, 10, 0), false, false), (0, 0)); // 조건 없음 = 깨우지 않음
    assert_eq!(p(at(24, 10, 0), true, false).0, 5 * 3600 + 31 * 60); // 장중 = 15:31 까지
    assert_eq!(p(at(24, 10, 0), true, true).1, 1800);
    assert_eq!(p(at(24, 16, 0), false, true), (240, 1800)); // 타점 = 30 분마다 잠깐
    assert_eq!(p(at(24, 16, 0), true, false).0, 0);
    assert_eq!(p(at(26, 10, 0), true, true).0, 0); // 토요일
    assert_eq!(p(at(24, 8, 50), true, false), (0, 300));
    // 알람이 가장 늦게 (75 %, 많아야 1 시간) 와도 장 시작 09:00 전에 깨어 있는가 - 금요일 저녁부터 월요일 아침까지
    let mut t = at(25, 22, 30);
    let mut n = 0;
    loop {
        let (hold, next) = p(t, true, false);
        if hold > 0 {
            break;
        }
        let late = if next <= 600 { 0 } else { (next * 3 / 4).min(3600) };
        t += chrono::TimeDelta::seconds((next + late) as i64);
        n += 1;
        assert!(n < 80);
    }
    assert!(t >= at(28, 8, 55) && t < at(28, 9, 0), "{t} ({n} 번)");
}

/// 0.9.17: 전투력 능력치 식 (파이썬 tests/test_power_v0917.py 와 같은 값)
#[test]
fn power_stats() {
    use sfm_rs_lib::power as pw;
    assert_eq!(pw::lin(Some(5.0), 0.0, 20.0), Some(25.0));
    assert_eq!(pw::lin(Some(120.0), 200.0, 40.0), Some(50.0));
    assert_eq!(pw::wavg(&[(Some(100.0), 30.0), (None, 50.0), (Some(0.0), 10.0)]), Some(75.0));
    assert_eq!(pw::wavg(&[(None, 1.0)]), None);
    let rows: Vec<serde_json::Value> = (0..70).map(|i| serde_json::json!({"date": format!("{i}"), "open": 10000, "high": 10002, "low": 9998, "close": 10000,
        "volume": 1000 + i, "frgn": 100, "inst": 0, "indiv": 0})).collect();
    let ps = pw::price_stats(&rows);
    assert_eq!(ps.iter().position(|p| p.is_some()), Some(59));
    let p = ps[69].as_ref().unwrap();
    assert!((p.s[0].unwrap() - 50.0).abs() < 1e-9 && (p.s[3].unwrap() - 100.0).abs() < 1e-9);
    let info = serde_json::json!({"totalInfos": [{"key": "PER", "value": "N/A"}, {"key": "EPS", "value": "-1,200원"}, {"key": "PBR", "value": "4.00배"}]});
    assert_eq!(pw::value(&info, 10000.0).0, Some(0.0));
    assert_eq!(pw::value(&serde_json::json!({}), 10000.0).0, None);
}
