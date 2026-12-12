# -*- coding: utf-8 -*-
"""파이썬판 ↔ Rust 시험판 결과 비교 (개발용).

사용: python -X utf8 compare_python.py <파이썬판 bin 폴더> <sfm_cli.exe> [작업 폴더]
  - 두 판이 같은 SFM_ROOT (작업 폴더) 를 쓰게 하고, 파이썬판이 받아 둔 일별 자료 파일을
    Rust 가 그대로 읽어 계산하게 한다 → 계산 결과를 값 하나하나 비교한다.
  - 분봉 추세 · 분봉 타점은 Rust 가 받은 분봉을 파이썬 함수에도 넣어 비교한다 (장중이라 시각마다 분봉이 바뀌므로).
  - 매매동향 · 현재가는 같은 시각에 따로 받아 꼴 (키) 과 지난 날 값을 비교한다.
"""
import json
import os
import subprocess
import sys
import time

PY_BIN, CLI = os.path.abspath(sys.argv[1]), os.path.abspath(sys.argv[2])
WORK = os.path.abspath(sys.argv[3] if len(sys.argv) > 3 else os.path.join(os.path.dirname(__file__), "..", "work", "cmp_root"))
os.makedirs(WORK, exist_ok=True)
os.environ["SFM_ROOT"] = WORK
sys.path.insert(0, PY_BIN)
import sfm_core as core   # noqa: E402
import sfm_live as live   # noqa: E402
import sfm_market as market   # noqa: E402
import sfm_news as news   # noqa: E402

CODES = ["005930", "000660", "006400", "034020", "066570"]
OUT = {"ok": [], "diff": [], "time": {}}


def rust(name, *args):
    t = time.perf_counter()
    p = subprocess.run([CLI, name] + [json.dumps(a, ensure_ascii=False) for a in args], capture_output=True,
                       env=dict(os.environ, SFM_ROOT=WORK), creationflags=0x08000000)
    dt = time.perf_counter() - t
    if p.returncode != 0:
        raise RuntimeError(p.stderr.decode("utf-8", "replace"))
    return json.loads(p.stdout.decode("utf-8")), dt


def diff(a, b, path="", out=None, tol=0.0):
    """두 JSON 값의 다른 곳 목록 (정수 186476 과 실수 186476.0 은 같다고 본다)"""
    out = [] if out is None else out
    if isinstance(a, dict) and isinstance(b, dict):
        for k in sorted(set(a) | set(b)):
            if k not in a or k not in b:
                out.append("%s/%s : 한쪽에만 있음 (파이썬 %s, Rust %s)" % (path, k, k in a, k in b))
            else:
                diff(a[k], b[k], "%s/%s" % (path, k), out, tol)
    elif isinstance(a, list) and isinstance(b, list):
        if len(a) != len(b):
            out.append("%s : 길이 %d vs %d" % (path, len(a), len(b)))
        for i, (x, y) in enumerate(zip(a, b)):
            diff(x, y, "%s[%d]" % (path, i), out, tol)
    elif isinstance(a, bool) or isinstance(b, bool):
        if a is not b:
            out.append("%s : %r vs %r" % (path, a, b))
    elif isinstance(a, (int, float)) and isinstance(b, (int, float)):
        if a != b and abs(a - b) > tol * max(1.0, abs(a)):
            out.append("%s : %r vs %r" % (path, a, b))
    elif a != b:
        out.append("%s : %r vs %r" % (path, a, b))
    return out


def report(name, d):
    (OUT["diff"] if d else OUT["ok"]).append(name)
    print("%-34s %s" % (name, "같음" if not d else "다름 %d 곳" % len(d)))
    for x in d[:8]:
        print("    ", x)


# 1) 일봉 분석: 파이썬이 자료를 받아 파일로 남기고 → 같은 파일로 두 판이 계산
for code in CODES:
    t = time.perf_counter()
    core.run(code, cache_sec=0)                 # 받기 + 파일 저장
    OUT["time"]["py_fetch_" + code] = time.perf_counter() - t
    t = time.perf_counter()
    py = core.run(code, cache_sec=10 ** 9)      # 파일에서 계산
    OUT["time"]["py_calc_" + code] = time.perf_counter() - t
    rs, dt = rust("analyze", code, False)
    OUT["time"]["rs_calc_" + code] = dt
    rs = rs["result"]
    rs.pop("name", None)
    report("일봉 분석 %s (%d 일)" % (code, len(py["series"]["date"])), diff(json.loads(json.dumps(py)), rs))

# 2) 자료 받기 비교: Rust 가 직접 받은 일별 자료 (refresh) vs 파이썬이 받은 것 - 오늘 행은 장중에 바뀌므로 뺀다
today = time.strftime("%Y%m%d")
for code in CODES[:2]:
    path = os.path.join(WORK, "data", "%s_%s.json" % (code, core.load_settings()["start"]))
    py_rows = json.load(open(path, encoding="utf-8"))["rows"]
    t = time.perf_counter()
    rust("analyze", code, True)                 # Rust 가 받아 같은 파일에 다시 씀
    OUT["time"]["rs_fetch_" + code] = time.perf_counter() - t
    rs_rows = json.load(open(path, encoding="utf-8"))["rows"]
    strip = lambda rows: [r for r in rows if r["date"] != today]
    report("자료 받기 %s (오늘 행 뺌)" % code, diff(strip(py_rows), strip(rs_rows)))

# 3) 분봉 추세 · 타점: Rust 결과의 분봉을 파이썬 함수에 넣어 비교
for unit in (1, 5, 30):
    rs, dt = rust("live_chart", "005930", unit)
    OUT["time"]["rs_chart_%d" % unit] = dt
    rs = rs["result"]
    bars = rs["bars"]
    sig, m5, m20 = live.intraday_signals(bars, rs["f_avg"])
    py_part = {"signals": sig, "ma5": [None if x is None else round(x, 1) for x in m5],
               "ma20": [None if x is None else round(x, 1) for x in m20], "trend": live.trend(bars)}
    rs_part = {"signals": rs["signals"], "ma5": rs["ma5"], "ma20": rs["ma20"], "trend": rs["trend"][str(unit)] if unit in (5, 30) else live.trend(bars)}
    report("분봉 %d 분 (%d 개) 추세 · 타점" % (unit, len(bars)), diff(json.loads(json.dumps(py_part)), rs_part))
    t = time.perf_counter()
    pyc = live.chart("005930", unit)
    OUT["time"]["py_chart_%d" % unit] = time.perf_counter() - t
    report("분봉 %d 분 결과 꼴 (키)" % unit, [] if set(pyc) == set(rs) else ["키: %s vs %s" % (sorted(pyc), sorted(rs))])

# 4) 매매동향 · 현재가 (같은 시각에 따로 받음)
t = time.perf_counter()
pf = market.stock_flow("005930", 20)
OUT["time"]["py_flow"] = time.perf_counter() - t
rf, dt = rust("stock_flow", "005930", 20)
OUT["time"]["rs_flow"] = dt
rf = rf["result"]
d = diff(json.loads(json.dumps({"rows": pf["rows"][1:]})), {"rows": rf["rows"][1:]})     # 오늘 행 뺌
d += [] if set(pf) == set(rf) and set(pf["sum"]) == set(rf["sum"]) else ["키가 다름"]
report("매매동향 20 일 (오늘 행 뺌)", d)

t = time.perf_counter()
pq = news.quote_board("005930")
OUT["time"]["py_quote"] = time.perf_counter() - t
rq, dt = rust("quote_board", "005930")
OUT["time"]["rs_quote"] = dt
rq = rq["result"]
d = [] if set(pq) == set(rq) else ["키: %s vs %s" % (sorted(pq), sorted(rq))]
d += diff([x["key"] for x in pq["info"]], [x["key"] for x in rq["info"]], "/info.key")
d += diff(len(pq["sell"]), len(rq["sell"]), "/sell 단계 수")
report("현재가 창 (꼴 · 항목 이름)", d)

pu = __import__("sfm_us").us_search("삼성")
ru, dt = rust("us_search", "삼성")
report("종목 찾기 '삼성'", diff(json.loads(json.dumps(pu)), ru["result"]))

print("\n같음 %d / 전체 %d" % (len(OUT["ok"]), len(OUT["ok"]) + len(OUT["diff"])))
print(json.dumps({k: round(v, 3) for k, v in OUT["time"].items()}, ensure_ascii=False))
json.dump(OUT, open(os.path.join(WORK, "compare_result.json"), "w", encoding="utf-8"), ensure_ascii=False, indent=1)
