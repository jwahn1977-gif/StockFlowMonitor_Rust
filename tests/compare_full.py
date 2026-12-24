# -*- coding: utf-8 -*-
"""파이썬판 (v0.9.6 · v0.9.7 고정 사본) ↔ Rust 판: 화면 기능 전부의 결과 비교 - 녹화 · 재생 방식 (개발용).

사용: python -X utf8 -I compare_full.py <파이썬 사본 폴더> <sfm_cli.exe> <작업 폴더>

  1) 파이썬판 Api 를 이 프로세스 안에서 부르며, 인터넷 응답을 모두 <작업>/rec 에 녹화한다
     (열쇠 = FNV-1a 64 (방식 \\n 주소 \\n 본문), 같은 주소는 녹화본을 다시 씀 → 한 번 실행 안에서 자료가 같음).
  2) 같은 기능을 Rust (sfm_cli) 로 부르되 SFM_NET_REPLAY=<작업>/rec → 녹화된 응답만 쓴다 (인터넷에 나가지 않음).
     → 같은 입력 바이트에서 두 판의 결과 JSON 을 값 하나하나 비교한다. Rust 가 다른 주소를 부르면 rec/miss.txt 에 남는다.
  3) 상태가 남는 기능 (설정 · 계좌 · 알림 · 키) 은 두 판이 따로 자기 폴더 (py_root · rs_root) 에서 같은 순서로 부르고,
     기능 결과와 마지막 파일 (config · data) 을 비교한다.
  안전: DART · AI 회사는 시험용 가짜 키 + 만든 응답 (opendart · AI 회사로 나가지 않음), AI 키 환경 변수는 지움,
        실제 주문 기능은 없음. 시각 (지금 시각으로 만든 값) · 작업 폴더 경로만 같게 맞춘 뒤 비교한다.
"""
import datetime
import io
import json
import os
import re
import shutil
import subprocess
import sys
import time
import urllib.error
import urllib.parse
import urllib.request
import zipfile

PY_BIN, CLI, WORK = (os.path.abspath(x) for x in sys.argv[1:4])
HERE = os.path.dirname(os.path.abspath(__file__))
LIB = os.path.join(HERE, "..", "library", "broker_fees.json")
REC, PYR, RSR = (os.path.join(WORK, x) for x in ("rec", "py_root", "rs_root"))
for d in (REC, PYR, RSR):
    shutil.rmtree(d, ignore_errors=True)
    os.makedirs(d)
for r in (PYR, RSR):
    os.makedirs(os.path.join(r, "library"))
    shutil.copy(LIB, os.path.join(r, "library"))
for k in ("ANTHROPIC_API_KEY", "GEMINI_API_KEY", "OPENAI_API_KEY"):
    os.environ.pop(k, None)
os.environ["SFM_ROOT"] = PYR
RENV = dict(os.environ, SFM_ROOT=RSR, SFM_NET_REPLAY=REC)
T0 = time.time() - 120
FAKE_KEY = "testonly" + "0" * 32          # 40 자 시험용 가짜 키 (DART 에 보내지 않음)


# ---------------------------------------------------------------- 녹화
def fnv(b):
    h = 0xcbf29ce484222325
    for x in b:
        h = ((h ^ x) * 0x100000001b3) & 0xFFFFFFFFFFFFFFFF
    return "%016x" % h


class Resp(io.BytesIO):
    code = status = 200
    msg = reason = "OK"

    def __enter__(self):
        return self

    def __exit__(self, *a):
        self.close()

    def info(self):
        import email.message
        return email.message.Message()

    def geturl(self):
        return ""


ORIG = urllib.request.OpenerDirector.open
BLOCK = ("api.anthropic.com", "generativelanguage.googleapis.com", "api.openai.com")
NET = {"net": 0, "fixture": 0, "reuse": 0}


def _xml_zip():
    xml = ('<?xml version="1.0" encoding="UTF-8"?>\n<result>\n'
           '<list><corp_code>00126380</corp_code><corp_name>삼성전자</corp_name><corp_eng_name>SAMSUNG</corp_eng_name>'
           '<stock_code>005930</stock_code><modify_date>20250101</modify_date></list>\n'
           '<list><corp_code>00164779</corp_code><corp_name>SK하이닉스 &amp; 시험 &lt;주&gt;</corp_name>'
           '<stock_code>000660</stock_code><modify_date>20250101</modify_date></list>\n'
           '<list><corp_code>00999999</corp_code><corp_name>비상장 회사</corp_name><stock_code> </stock_code></list>\n'
           '<list><corp_code>00888888</corp_code><corp_name>빈 코드</corp_name><stock_code/></list>\n</result>\n')
    b = io.BytesIO()
    with zipfile.ZipFile(b, "w", zipfile.ZIP_DEFLATED) as z:
        z.writestr("CORPCODE.xml", xml.encode("utf-8"))
    return b.getvalue()


def _fs_rows(reprt, fs):
    annual = reprt == "11011"
    out = []

    def row(sj, aid, nm, th, fr, bf="", ordn=1, detail="-", add=None):
        d = {"rcept_no": "20260310000001", "reprt_code": reprt, "bsns_year": "2025", "corp_code": "00126380", "sj_div": sj,
             "sj_nm": sj, "account_id": aid, "account_nm": nm, "account_detail": detail,
             "thstrm_nm": "제 57 기" if annual else "제 57 기 반기", "thstrm_amount": th,
             "frmtrm_nm": "제 56 기" if annual else "제 56 기 반기", "frmtrm_amount": fr, "ord": str(ordn), "currency": "KRW"}
        if annual:
            d["bfefrmtrm_nm"], d["bfefrmtrm_amount"] = "제 55 기", bf
        if add is not None:
            d["thstrm_add_amount"] = add
        out.append(d)

    sj_is = "IS" if (annual or fs == "CFS") else "CIS"      # 반기 별도는 포괄손익계산서 하나로 낸 회사
    row("BS", "ifrs-full_Assets", "자산총계", "514531948000000", "455905980000000", "448424507000000", 20)
    row("BS", "ifrs-full_CurrentProvisions", "유동충당부채", "6524000000000", "6200000000000", "", 12)
    row("BS", "ifrs-full_NoncurrentProvisions", "비유동충당부채", "2950000000000", "-", "1,200", 14)
    row("BS", "ifrs-full_Liabilities", "부채총계", "112339878000000", "92228115000000", "93674903000000", 30)
    row("BS", "ifrs-full_RetainedEarnings", "이익잉여금(결손금)", "370513173000000", "346652238000000", "337946407000000", 40)
    row("BS", "ifrs-full_Equity", "자본총계", "402192070000000", "363677865000000", "354749604000000", 50)
    row(sj_is, "ifrs-full_Revenue", "수익(매출액)", "300870903000000", "258935494000000", "302231360000000", 1, add="150000000000000")
    row(sj_is, "ifrs-full_CostOfSales", "매출원가", "186562268000000", "180388580000000", "190041770000000", 2)
    row(sj_is, "-표준계정코드 미사용-", "판매비와 관리비", "81582674000000", "71979880000000", "", 4)
    row(sj_is, "-표준계정코드 미사용-", "영업이익(손실)", "32725961000000", "6566976000000", "43376630000000", 5, add="-1234.5")
    row(sj_is, "ifrs-full_FinanceIncome", "금융수익", "N/A", "", "", 6)
    row(sj_is, "ifrs-full_ProfitLoss", "당기순이익(손실)", "34451351000000", "15487100000000", "55654077000000", 9)
    row(sj_is, "ifrs-full_ProfitLoss", "당기순이익(손실)", "1", "2", "3", 10, detail="지배기업 소유주지분")
    row("CF", "ifrs-full_CashFlowsFromUsedInOperatingActivities", "영업활동현금흐름", "72982621000000", "44137427000000", "62181346000000", 1)
    row("CF", "x", "투자활동으로 인한 현금흐름", "-85000000000000", "-16922805000000", "", 5)
    if annual:
        row("CIS", "ifrs-full_ProfitLoss", "당기순이익", "34451351000000", "15487100000000", "55654077000000", 1)
        row("SCE", "ifrs-full_Equity", "기말자본", "402192070000000", "363677865000000", "", 3, detail="자본 [member]|이익잉여금 [member]")
    return out


def dart_fixture(url):
    """DART 대신 만든 응답 (가짜 키로만, 밖에 나가지 않음)"""
    u = urllib.parse.urlparse(url)
    q = dict(urllib.parse.parse_qsl(u.query))
    if q.get("crtfc_key") != FAKE_KEY:
        raise RuntimeError("시험 DART 주소에 가짜 키가 아님: %s" % url)
    api = u.path.rsplit("/", 1)[-1]
    if api == "corpCode.xml":
        return _xml_zip()
    if api == "fnlttSinglAcntAll.json":
        cc, y, rp, fs = q.get("corp_code"), q.get("bsns_year"), q.get("reprt_code"), q.get("fs_div")
        if cc == "00126380" and y == "2023":
            return json.dumps({"status": "020", "message": "한도 넘음"}).encode()
        if cc == "00126380" and y == "2022":
            return json.dumps({"status": "999", "message": "알 수 없는 오류"}).encode()
        if cc == "00126380" and y == "2025" and rp == "11011":
            return json.dumps({"status": "000", "message": "정상", "list": _fs_rows(rp, fs)}, ensure_ascii=False).encode()
        if cc == "00126380" and y == "2025" and rp == "11012" and fs == "OFS":
            return json.dumps({"status": "000", "message": "정상", "list": _fs_rows(rp, fs)}, ensure_ascii=False).encode()
        return json.dumps({"status": "013", "message": "조회된 데이타가 없습니다."}, ensure_ascii=False).encode()
    return json.dumps({"status": "100", "message": "필드"}).encode()


def ai_fixture(url, body):
    """AI 회사 대신 만든 응답 (시험용 가짜 키로만, 밖에 나가지 않음). 요청 본문 JSON 은 녹화 열쇠에 들어가므로 Rust 가 글자 하나까지 같아야 재생된다"""
    b = json.loads(body.decode("utf-8"))
    host = urllib.parse.urlparse(url).hostname
    if host == "api.anthropic.com":
        assert b["system"] and b["messages"][0]["role"] == "user"
        return {"id": "x", "content": [{"type": "text", "text": "시험 해설 (Claude)\n\n- 확인할 것: 외인평단"},
                                       {"type": "tool_use", "name": "x"}, {"type": "text", "text": " 끝 "}]}
    if host == "generativelanguage.googleapis.com":
        if "bad-model" in url:
            raise urllib.error.HTTPError(url, 404, "Not Found", None, None)
        return {"candidates": [{"content": {"parts": [{"text": "시험 "}, {"text": "해설 (Gemini)"}]}}, {"content": {}}]}
    m = b.get("model")
    if m == "null-content":
        return {"choices": [{"message": {"role": "assistant", "content": None}}]}
    if m == "no-choices":
        return {"error": {"message": "x"}}
    if m == "empty-choices":
        return {"choices": []}
    return {"choices": [{"message": {"role": "assistant", "content": "  시험 해설 (GPT) · \"따옴표\" \\ 역빗금  "}}]}


def rec_open(self, fullurl, data=None, timeout=None):
    req = fullurl if isinstance(fullurl, urllib.request.Request) else urllib.request.Request(fullurl)
    if data is not None:
        req.data = data
    method = "POST" if req.data is not None else "GET"
    url = req.full_url
    body = req.data or b""
    k = fnv(("%s\n%s\n" % (method, url)).encode("utf-8") + body)
    pb, pe = os.path.join(REC, k + ".bin"), os.path.join(REC, k + ".err")
    if os.path.exists(pb):
        NET["reuse"] += 1
        return Resp(open(pb, "rb").read())
    if os.path.exists(pe):
        code, reason = open(pe, encoding="utf-8").read().strip().split(" ", 1)
        raise urllib.error.HTTPError(url, int(code), reason, None, None)
    host = urllib.parse.urlparse(url).hostname or ""
    if host in BLOCK:                         # AI 회사로는 절대 보내지 않음 - 만든 응답 (HTTP 오류도 녹화)
        try:
            b = json.dumps(ai_fixture(url, body), ensure_ascii=False).encode("utf-8")
        except urllib.error.HTTPError as e:
            open(pe, "w", encoding="utf-8").write("%d %s" % (e.code, e.reason))
            raise
        NET["fixture"] += 1
    elif host == "opendart.fss.or.kr":
        b = dart_fixture(url)
        NET["fixture"] += 1
    else:
        try:
            r = ORIG(self, req, timeout=timeout if timeout is not None else 30)
            b = r.read()
            r.close()
        except urllib.error.HTTPError as e:
            open(pe, "w", encoding="utf-8").write("%d %s" % (e.code, e.reason))
            raise
        NET["net"] += 1
    open(pb, "wb").write(b)
    return Resp(b)


urllib.request.OpenerDirector.open = rec_open
sys.path.insert(0, PY_BIN)
import sfm_app  # noqa: E402

API = sfm_app.Api()


# ---------------------------------------------------------------- 부르기 · 비교
def py(name, *a):
    t = time.perf_counter()
    try:
        r = getattr(API, name)(*a)
    except Exception as e:                    # 화면 쪽에서는 pywebview 가 오류로 넘김
        r = {"__exception__": "%s: %s" % (type(e).__name__, e)}
    return json.loads(json.dumps(r, ensure_ascii=False)), time.perf_counter() - t


def rs(name, *a):
    t = time.perf_counter()
    p = subprocess.run([CLI, name] + [json.dumps(x, ensure_ascii=False) for x in a], capture_output=True, env=RENV,
                       creationflags=0x08000000)
    dt = time.perf_counter() - t
    if p.returncode != 0:
        return {"__exception__": p.stderr.decode("utf-8", "replace")[-500:]}, dt
    return json.loads(p.stdout.decode("utf-8")), dt


RE_NOW = [(re.compile(r"^\d{2}:\d{2}:\d{2}$"), lambda s: datetime.datetime.combine(datetime.date.today(), datetime.time.fromisoformat(s))),
          (re.compile(r"^\d{4}-\d{2}-\d{2} \d{2}:\d{2}(:\d{2})?$"), lambda s: datetime.datetime.fromisoformat(s))]
RE_MADE = re.compile(r"만든 시각 \d{4}-\d{2}-\d{2} \d{2}:\d{2}\.")


def is_now(s):
    for rx, f in RE_NOW:
        if rx.match(s):
            try:
                return T0 <= f(s).timestamp() <= time.time() + 120
            except ValueError:
                return False
    return False


def norm(x):
    """지금 시각으로 만든 값 · 작업 폴더 경로만 같게 바꾼다"""
    if isinstance(x, dict):
        return {k: norm(v) for k, v in x.items()}
    if isinstance(x, list):
        return [norm(v) for v in x]
    if isinstance(x, str):
        if is_now(x):
            return "<지금>"
        x = x.replace(PYR, "<ROOT>").replace(RSR, "<ROOT>")
        return RE_MADE.sub("만든 시각 <지금>.", x)
    return x


def diff(a, b, path="", out=None):
    """두 JSON 값의 다른 곳 목록 (정수 186476 과 실수 186476.0 은 같다고 본다)"""
    out = [] if out is None else out
    if isinstance(a, dict) and isinstance(b, dict):
        for k in list(a) + [k for k in b if k not in a]:
            if k not in a or k not in b:
                out.append("%s/%s : 한쪽에만 있음 (파이썬 %s, Rust %s)" % (path, k, k in a, k in b))
            else:
                diff(a[k], b[k], "%s/%s" % (path, k), out)
        if list(a) != list(b) and set(a) == set(b):
            out.append("%s : 키 차례 다름 %s vs %s" % (path, list(a)[:8], list(b)[:8]))
    elif isinstance(a, list) and isinstance(b, list):
        if len(a) != len(b):
            out.append("%s : 길이 %d vs %d" % (path, len(a), len(b)))
        for i, (x, y) in enumerate(zip(a, b)):
            diff(x, y, "%s[%d]" % (path, i), out)
    elif isinstance(a, bool) or isinstance(b, bool):
        if a is not b:
            out.append("%s : %r vs %r" % (path, a, b))
    elif isinstance(a, (int, float)) and isinstance(b, (int, float)):
        if a != b:
            out.append("%s : %r vs %r" % (path, a, b))
    elif a != b:
        out.append("%s : %r vs %r" % (path, a, b))
    return out


RES = []        # [묶음, 이름, 기능, 결과 (같음 / 다름 n), 파이썬 초, Rust 초, 다른 곳]
GROUP = [""]


def case(title, name, *a, skip_keys=()):
    p, tp = py(name, *a)
    r, tr = rs(name, *a)
    p, r = norm(p), norm(r)
    for k in skip_keys:
        for x in (p, r):
            if isinstance(x, dict):
                x.pop(k, None)
    d = diff(p, r)
    order = [x for x in d if "키 차례 다름" in x]          # 값은 같고 키 차례만 다름 (화면 동작에는 영향 없음) - 따로 적음
    d = [x for x in d if "키 차례 다름" not in x]
    RES.append({"group": GROUP[0], "title": title, "api": name, "same": not d, "n": len(d), "py_s": round(tp, 3),
                "rs_s": round(tr, 3), "diff": d[:12], "order": order[:6], "ok": p.get("ok") if isinstance(p, dict) else None})
    print("%-6s %-40s %s%s" % (GROUP[0], title, "같음" if not d else "다름 %d 곳" % len(d), " (키 차례 %d)" % len(order) if order else ""),
          flush=True)
    for x in (d + order)[:6]:
        print("        ", x[:300], flush=True)
    return p, r


def group(g):
    GROUP[0] = g


# ================================================================ 1) 설정 · 관심 종목
group("설정")
case("기본 정보 (판 이름 뺌)", "info", skip_keys=("version",))
case("종목 넣기 - 국내 (이름 받기)", "add_stock", "035420", None, None)
case("종목 넣기 - 미국", "add_stock", "AAPL.O", "Apple", None)
case("종목 넣기 - 틀린 코드", "add_stock", "12345", None, None)
case("종목 넣기 - 미국 이름 없음", "add_stock", "MSFT.O", None, None)
case("그룹 정하기", "groups_set", [{"name": "반도체", "codes": ["005930", "000660", "없는코드", "005930"]},
                                   {"name": "반도체", "codes": []}, {"name": " ", "codes": []}, {"name": "미국", "codes": ["AAPL.O"]}])
case("그룹에 넣기", "add_stock", "006400", None, "반도체")
case("즐겨찾기 넣기", "fav_toggle", "005930")
case("즐겨찾기 넣기 (소문자 · 띄어쓰기)", "fav_toggle", " aapl.o ")
case("즐겨찾기 빼기", "fav_toggle", "005930")
case("화면 설정 menu_hide", "prefs_set", "menu_hide", ["시장", 3, "아주아주아주긴메뉴이름입니다열세자"])
case("화면 설정 hdr_fold", "prefs_set", "hdr_fold", 1)
case("화면 설정 list_sort", "prefs_set", "list_sort", "pct")
case("화면 설정 - 없는 키", "prefs_set", "nope", 1)
case("숨긴 종목 (글자만 · 20 자)", "prefs_set", "hidden_codes", ["005930", 1, None, "아주긴글자아주긴글자아주긴글자아주긴글자아주긴", "aapl.o"])
case("숨긴 종목 - 목록 아님", "prefs_set", "hidden_codes", "005930")
case("숨긴 종목 다시", "prefs_set", "hidden_codes", ["000660"])
case("숨긴 종목 보기", "prefs_set", "show_hidden", 1)
case("기본 정보 (숨긴 종목 뒤)", "info", skip_keys=("version",))
case("최근 조회", "recent_touch", "000660")
case("최근 조회 2", "recent_touch", "005930")
case("목록 차례", "stocks_order", ["AAPL.O", "006400", "005930"])
case("그룹에서 빼기", "remove_stock", "005930", "반도체")
case("목록에서 빼기", "remove_stock", "034020", None)
DRW = [{"t": "hline", "y": 70000, "c": "#ff0000"}, {"t": "trend", "a": [1, 60000.5], "b": [9, 72000], "w": 2},
       {"t": "text", "x": 3, "y": 65000, "s": "지지선 ①"}]
case("차트 그림 - 없음", "drawings_get", "005930_day")
case("차트 그림 저장", "drawings_set", "005930_day", DRW)
case("차트 그림 읽기", "drawings_get", "005930_day")
case("차트 그림 저장 - 한글 · 특수 글자 키", "drawings_set", "a/b:c 한글.x-1", DRW[:1])
case("차트 그림 읽기 - 한글 · 특수 글자 키", "drawings_get", "a/b:c 한글.x-1")
case("차트 그림 저장 - 500 개 넘음", "drawings_set", "000660_week", [{"t": "hline", "y": i} for i in range(620)])
case("차트 그림 저장 - null (파일 없음)", "drawings_set", "035420_month", None)
case("차트 그림 지우기 (빈 목록)", "drawings_set", "a/b:c 한글.x-1", [])
case("분석 옵션", "set_options", "2026-06-01", {"flat_days": "2", "vol_mult": 1.5, "nope": 1, "min_score": 1.7})

# ================================================================ 2) 분석 · 목록 · 장중
group("분석")
case("일봉 분석 005930", "analyze", "005930", False, None)
case("일봉 분석 035420 (이름 줌)", "analyze", "035420", False, "네이버")
case("관심 종목 목록 (국내 + 미국)", "overview", False)
case("장중 감시 묶음", "live_snapshot")
case("분봉 5 분", "live_chart", "005930", 5)
case("주봉 10 년 005930", "chart_period", "005930", "week")
case("월봉 20 년 005930", "chart_period", "005930", "month")
case("일봉 3 년 005930 (일반 차트)", "chart_period", "005930", "day")
case("주봉 035420", "chart_period", "035420", "week")
case("주봉 다시 (10 분 캐시)", "chart_period", "005930", "week")
case("차트 기간 - 단위 없음 (기본 주봉)", "chart_period", "000660")
case("차트 기간 - 틀린 단위", "chart_period", "005930", "year")
case("차트 기간 - 단위 null", "chart_period", "005930", None)
case("지수 띠", "index_quote")
case("시세 (6 자리만)", "quotes", ["005930", "000660", "AAPL.O", 123, "12345", "035420", "005930"])
case("시세 - 빈 목록", "quotes", [])
case("시세 - 글자 하나", "quotes", "005930")
case("시세 - 숫자", "quotes", 5)

# ================================================================ 3) 시장 동향
group("시장")
case("매매동향 20 일", "stock_flow", "005930", 20)
case("시장 동향 20 일", "market_trend", 20)
case("순위 상승 KOSPI", "market_rank", "up", "KOSPI", 30, False)
case("순위 하락 KOSDAQ", "market_rank", "down", "KOSDAQ", 20, False)
case("순위 거래량 ETF", "market_rank", "quantTop", "KOSPI", 10, True)
case("순위 시가총액", "market_rank", "marketValue", "KOSPI", 5, False)
case("순위 - 틀린 종류", "market_rank", "xx", "KOSPI", 5, False)
p, _ = case("테마 60", "market_themes", 60)
no = next((x.get("no") for x in (p.get("result") or {}).get("items", []) if x.get("no")), 1)
case("테마 종목", "theme_stocks", no, 40)
case("수급 순위 KOSPI 5 일", "flow_rank", "KOSPI", 5, 15)
case("수급 순위 KOSDAQ 1 일", "flow_rank", "KOSDAQ", 1, 10)
case("거래원", "broker_trades", "005930", 5)
case("공매도 005930", "short_sell", "005930", 20)
case("공매도 035420", "short_sell", "035420", 10)
case("증시 자금", "market_funds", 20)

# ================================================================ 4) 뉴스 · 공시
group("뉴스")
case("종목 뉴스 1 쪽", "news_stock", "005930", 1)
case("종목 뉴스 2 쪽", "news_stock", "005930", 2)
case("시황 뉴스 주요", "news_market", "mainnews", 1)
case("시황 뉴스 속보", "news_market", "flashnews", 1)
case("시황 뉴스 - 없는 종류", "news_market", "zz", 1)
p, _ = case("공시 목록", "disclosures", "005930", 1)
did = next((x.get("id") for x in (p.get("result") or {}).get("items", []) if x.get("id")), None)
if did:
    case("공시 본문", "disclosure_body", "005930", did)
case("현재가 창 005930", "quote_board", "005930")
case("현재가 창 035420", "quote_board", "035420")
case("현재가 창 ETF 069500", "quote_board", "069500")
case("현재가 창 레버리지 ETF 122630", "quote_board", "122630")
case("현재가 창 코스닥 247540", "quote_board", "247540")
case("호가창 정보 칸 · 1 분 선 005930", "quote_more", "005930")   # v0.9.12
case("호가창 정보 칸 · 1 분 선 ETF 069500", "quote_more", "069500")
case("호가창 정보 칸 · 1 분 선 코스닥 247540", "quote_more", "247540")

# ================================================================ 4b) 타점 전략 · 조건검색 · 목표가 · 일정 (v0.9.15)
group("전략")
case("전략 비교 005930", "strategies", "005930")
case("전략 비교 035420", "strategies", "035420")
case("전략 비교 - 미국", "strategies", "AAPL.O")
case("조건검색 KOSPI 40", "screen", "KOSPI", 40)
case("조건검색 KOSDAQ 20", "screen", "KOSDAQ", 5)
case("목표가 · 리포트 005930", "stock_info", "005930")
case("목표가 · 리포트 ETF 069500", "stock_info", "069500")
case("목표가 - 미국", "stock_info", "AAPL.O")
case("일정", "calendar")

# ---- 전투력 상황판 (v0.9.17)
group("전투력")
case("대상 종목 · 시장 (관심 종목 더하기)", "power_base", ["005930", "123860", "AAPL.O", "999999"])
case("대상 종목 (더할 것 없음)", "power_base", None)
case("능력치 - 제조 · 은행 · 적자 · 우선주", "power_rows", [["005930", "반도체와반도체장비"], ["105560", "은행"], ["005935", "반도체와반도체장비"], ["006400", "전기제품"], ["005387", "자동차"], ["032830", "생명보험"], ["034020", "기계"], ["011200", "해운사"]])
case("능력치 - 코스닥 · 바이오", "power_rows", [["196170", "생물공학"], ["247540", "전기제품"], ["028300", "건강관리장비와용품"], ["035900", "방송과엔터테인먼트"], ["141080", "제약"], ["AAPL.O", ""], ["999999", ""]])
case("능력치 - 빈 목록", "power_rows", [])

# ================================================================ 5) 미국 · 시장 지도
group("미국")
case("미국 시장 묶음", "us_snapshot")
case("미국 일봉 1 년", "us_chart", "AAPL.O", 365)
case("미국 일봉 30 일", "us_chart", "NVDA.O", 30)
case("종목 찾기 apple", "us_search", "apple")
case("종목 찾기 삼성", "us_search", "삼성")
case("미국 관심 목록 정하기", "us_watch_set", ["AAPL.O", "NVDA.O", "AAPL.O", "msft.o"])
case("미국 시장 묶음 (관심 목록 뒤)", "us_snapshot")
case("시장 지도 미국", "market_map", "us", 200)
case("시장 지도 코스피", "market_map", "kospi", 100)
case("시장 지도 코스닥", "market_map", "kosdaq", 50)
case("업종 수급", "sector_flow", ["005930", "000660", "AAPL.O"], 5)
case("업종 즐겨찾기", "sector_fav", ["반도체", "2차전지"])
case("업종 즐겨찾기 보기", "sector_fav", None)

# ================================================================ 6) 재무
group("재무")
case("재무 요약 005930", "fin_summary", "005930")
case("재무 요약 - 미국", "fin_summary", "AAPL.O")
case("DART 키 상태 (없음)", "dart_status")
case("재무제표 - 키 없음", "fin_statements", "005930", None, "11011", "CFS")
case("DART 키 - 짧음", "dart_key", "ab-c")
case("DART 키 넣기 (가짜)", "dart_key", FAKE_KEY)
case("DART 키 상태", "dart_status")
case("재무제표 연간 (최근)", "fin_statements", "005930", None, "11011", "CFS")
case("재무제표 반기 → 별도", "fin_statements", "005930", 2025, "11012", "CFS")
case("재무제표 연간 별도", "fin_statements", "005930", "2025", "11011", "OFS")
case("재무제표 - 모두 없음", "fin_statements", "000660", None, "11011", "CFS")
case("재무제표 - 회사 없음", "fin_statements", "999999", None, "11011", "CFS")
case("재무제표 - 한도 넘음", "fin_statements", "005930", 2023, "11011", "CFS")
case("재무제표 - 알 수 없는 응답", "fin_statements", "005930", 2022, "11011", "CFS")
case("재무제표 - 틀린 연도", "fin_statements", "005930", "abc", "11011", "CFS")
case("재무제표 - 틀린 보고서", "fin_statements", "005930", 2025, "99999", "ofs")
case("DART 키 지우기", "dart_key", "")

# ================================================================ 7) 브리핑 · AI (키 없음 - AI 로 보내지 않음)
group("브리핑")
case("AI 상태 (키 없음)", "ai_status")
p, _ = case("브리핑 005930 (최근일)", "briefing", "005930", None, False)
dates = p.get("dates") or []
if len(dates) > 3:
    case("브리핑 005930 (3 일 전, AI 키 없음)", "briefing", "005930", dates[3], True)
case("브리핑 035420", "briefing", "035420", None, False)
case("AI 설정 - 없는 회사", "ai_save", "nope", "", "")
case("AI 설정 - 모델만", "ai_save", "gemini", "gemini-2.0-pro", "")
case("AI 상태", "ai_status")
# AI 해설: 시험용 가짜 키 + 만든 응답 (AI 회사로 보내지 않음). 요청 본문이 같아야 재생되므로 json.dumps 꼴까지 비교됨
AI = [("claude", "", "sk-test-not-a-real-key-0001", "Claude"), ("gemini", "gemini-2.5-flash", "test-not-a-real-key-0002", "Gemini"),
      ("gemini", "bad-model", "", "Gemini 404 오류"), ("gpt", "", "test-not-a-real-key-0003", "GPT"),
      ("gpt", "null-content", "", "GPT 내용 null"), ("gpt", "no-choices", "", "GPT choices 없음"),
      ("gpt", "empty-choices", "", "GPT choices 빈 목록")]
for prov, model, key, label in AI:
    case("AI 설정 - %s" % label, "ai_save", prov, model, key)
    case("브리핑 + AI 해설 (%s, 만든 응답)" % label, "briefing", "005930", None, True)
case("AI 상태 (시험 키 3 개)", "ai_status")
case("탐색기 열기 - 밖 경로 (막힘)", "open_path", "C:\\Windows")

# ================================================================ 8) 계좌 평단 (사용자가 넣는 매매 기록, 이 PC 에만)
group("계좌")
case("계좌 처음", "portfolio", None)
case("계좌 만들기 1", "account_save", {"id": "acc00001", "name": "키움", "broker": "키움증권", "kr_rate": "0.015", "us_rate": 0.07,
                                         "us_min": 0, "memo": " 주 계좌 "})
case("계좌 만들기 2", "account_save", {"id": "acc00002", "name": "미래", "kr_rate": 0.014, "us_rate": 0.25, "us_min": 1})
case("계좌 - 같은 이름", "account_save", {"id": "x", "name": "키움"})
case("계좌 - 이름 없음", "account_save", {"name": "  "})
T = [{"id": "t000000001", "account": "acc00001", "code": "005930", "name": "삼성전자", "date": "2026-07-01", "side": "BUY", "qty": 10,
      "price": "60,000", "fee": 90, "tax": 0},
     {"id": "t000000002", "account": "acc00001", "code": "005930", "date": "20260801", "side": "buy", "qty": 5, "price": 70000, "fee": 52},
     {"id": "t000000003", "account": "acc00001", "code": "005930", "date": "2026-09-01", "side": "SELL", "qty": 8, "price": 75000,
      "fee": 90, "tax": 1080},
     {"id": "t000000004", "account": "acc00002", "code": "aapl.o", "name": "Apple", "date": "2026-07-15", "side": "BUY", "qty": 3,
      "price": 210.5, "fee": 1.58},
     {"id": "t000000005", "account": "acc00002", "code": "035420", "date": "2026-10-01", "side": "BUY", "qty": 2, "price": 200000},
     {"id": "t000000006", "account": "acc00002", "code": "AAPL.O", "date": "2026-11-02", "side": "SELL", "qty": 5, "price": 230, "fee": 1}]
for t in T:
    case("매매 넣기 %s" % t["id"], "portfolio_add", t)
case("매매 - 종목 없음", "portfolio_add", {"code": ""})
case("매매 - 날짜 틀림", "portfolio_add", {"code": "005930", "date": "2026-1", "qty": 1, "price": 1})
case("매매 - 수량 0", "portfolio_add", {"code": "005930", "qty": 0, "price": 1})
case("매매 - 없는 계좌", "portfolio_add", {"code": "005930", "qty": 1, "price": 1, "account": "없음"})
case("계좌 전체", "portfolio", None)
case("계좌 1", "portfolio", "acc00001")
case("손익 이력 전체", "pf_history", None)
case("손익 이력 계좌 2", "pf_history", "acc00002")
case("기록 가격 - 지난 날", "pf_price", "005930", "2026-11-02")
case("기록 가격 - 휴일", "pf_price", "005930", "2026-11-08")
case("기록 가격 - 오늘 (현재가)", "pf_price", "005930", None)
case("기록 가격 - 미국", "pf_price", "AAPL.O", "2026-11-03")
case("수수료 - 코스피 매도", "pf_fee", "acc00001", "005930", "SELL", 10, 70000)
case("수수료 - 코스닥 매도", "pf_fee", "acc00001", "247540", "sell", 10, "100,000")
case("수수료 - 코스피 매수", "pf_fee", "acc00002", "005930", "BUY", 3, 70000)
case("수수료 - 미국 매도", "pf_fee", "acc00002", "AAPL.O", "SELL", 3, 230)
case("수수료 - 미국 최소", "pf_fee", "acc00002", "AAPL.O", "BUY", 1, 10)
case("수수료 - 계좌 없음", "pf_fee", "nope", "005930", "BUY", 1, 10)
case("계좌 목록", "pf_accounts")
case("주문 계산 - 매수 (보유 있음)", "order_preview", "acc00001", "005930", "BUY", 10, 70000)
case("주문 계산 - 매도 일부", "order_preview", "acc00001", " 005930 ", "sell", 5, "75,000")
case("주문 계산 - 보유보다 많이 매도", "order_preview", "acc00001", "005930", "SELL", 20, 75000)
case("주문 계산 - 잔고 (수량 0)", "order_preview", "acc00001", "005930", "SELL", 0, 0)
case("주문 계산 - 모르는 계좌", "order_preview", "nope", "005930", "BUY", 1, 70000)
case("주문 계산 - 계좌 null", "order_preview", None, "035420", "BUY", 1, 200000)
case("주문 계산 - 미국 매도", "order_preview", "acc00002", "aapl.o", "SELL", 2, 230)
case("주문 계산 - 가격 틀림", "order_preview", "acc00002", "035420", "BUY", "1,000", "abc")
case("주문 계산 - 코스닥 매도 (보유 없음)", "order_preview", "acc00001", "247540", "SELL", 3, "100,000")
case("주문 계산 칸 [기록]", "portfolio_add", {"id": "t000000007", "account": "acc00002", "code": "035420", "name": "NAVER",
                                           "date": time.strftime("%Y%m%d"), "side": "BUY", "qty": 1, "price": 200000, "fee": 30,
                                           "tax": 0, "memo": "주문 계산 칸에서 기록"})
case("주문 계산 - 기록 뒤 매수", "order_preview", "acc00002", "035420", "BUY", 2, 210000)
case("주문 계산 칸 [기록 취소]", "portfolio_del", "t000000007")
case("종목 매매 기록", "my_trades", "005930")
case("매매 지우기", "portfolio_del", "t000000002")
case("계좌 지우기 - 기록 있음", "account_del", "acc00001")
case("계좌 마지막", "portfolio", None)
case("계좌 목록 (마지막)", "pf_accounts")

# ================================================================ 9) 알림 · 예약 매매 (알림만, 주문 없음)
group("알림")
case("알림 상태 (처음)", "alert_status")
case("알림 - 코드 없음", "alert_save", {})
case("알림 - 조건 틀림", "alert_save", {"code": "005930", "kind": "zz"})
case("알림 - 값 틀림", "alert_save", {"code": "005930", "kind": "price_ge", "value": "abc"})
case("알림 - 예약 틀림", "alert_save", {"code": "005930", "kind": "price_ge", "value": 1, "order": {"side": "hold", "qty": 1}})
case("알림 - 미국", "alert_save", {"code": "aapl.o", "kind": "price_ge", "value": 1})
case("알림 넣기 1", "alert_save", {"id": "r000000001", "code": "005930", "name": "삼성전자", "kind": "price_ge", "value": "1,000",
                                    "repeat": "daily", "memo": "시험"})
case("알림 넣기 2", "alert_save", {"id": "r000000002", "code": "005930", "kind": "chg_le", "value": -99})
case("알림 넣기 3 (예약 매수)", "alert_save", {"id": "r000000003", "code": "035420", "kind": "vol_ge", "value": 0.001,
                                            "order": {"side": "buy", "qty": "10.7", "price": "190,000"}})
case("알림 넣기 4 (외인평단)", "alert_save", {"id": "r000000004", "code": "000660", "kind": "favg_up", "value": 5})
for i, st in enumerate(("favg", "ichi", "boll", "ma", "zz")):            # 타점 알림 (v0.9.15)
    case("타점 알림 매수 %s" % st, "alert_save", {"id": "s00000000%d" % i, "code": "ALL", "name": "관심 종목 전체", "kind": "sig_buy", "strat": st, "repeat": "daily"})
    case("타점 알림 손절 %s" % st, "alert_save", {"id": "s00000001%d" % i, "code": "005930", "kind": "sig_sell", "strat": st, "memo": "시험"})
case("시세 알림 - 전체는 안 됨", "alert_save", {"code": "ALL", "kind": "price_ge", "value": 1})
case("알림 끄기", "alert_toggle", "r000000002", False)
case("감시 끄기", "alert_enable", False)
case("지금 확인 1", "alert_check")
case("알림 상태", "alert_status")
case("지금 확인 2", "alert_check")
case("알림 고치기 (같은 조건)", "alert_save", {"id": "r000000001", "code": "005930", "kind": "price_ge", "value": 1000, "repeat": "once"})
case("알림 켜기", "alert_toggle", "r000000003", True)
case("알림 지우기", "alert_del", "r000000002")
case("알림 시험", "alert_test")
case("알림 상태 (마지막)", "alert_status")

# ================================================================ 10) 마지막 파일 비교
group("파일")


def files(root):
    out = {}
    for sub in ("config", os.path.join("config", "drawings"), os.path.join("data", "briefing"), "data"):
        d = os.path.join(root, sub)
        if not os.path.isdir(d):
            continue
        for f in sorted(os.listdir(d)):
            p = os.path.join(d, f)
            if not os.path.isfile(p):
                continue
            key = os.path.join(sub, f)
            if f.endswith(".json"):
                out[key] = norm(json.load(open(p, encoding="utf-8-sig")))
            else:
                b = open(p, "rb").read()
                out[key] = {"crlf": b.count(b"\r\n"), "text": norm(b.decode("utf-8"))}
    return out


fp, fr = files(PYR), files(RSR)
for k in sorted(set(fp) | set(fr)):
    d = diff(fp.get(k), fr.get(k)) if (k in fp and k in fr) else ["한쪽에만 있음 (파이썬 %s, Rust %s)" % (k in fp, k in fr)]
    order = [x for x in d if "키 차례 다름" in x]
    d = [x for x in d if "키 차례 다름" not in x]
    RES.append({"group": "파일", "title": k, "api": "", "same": not d, "n": len(d), "py_s": 0, "rs_s": 0, "diff": d[:12],
                "order": order[:6], "ok": None})
    print("%-6s %-40s %s" % ("파일", k, "같음" if not d else "다름 %d 곳" % len(d)))
    for x in d[:6]:
        print("        ", x[:300])

miss = open(os.path.join(REC, "miss.txt"), encoding="utf-8").read().splitlines() if os.path.exists(os.path.join(REC, "miss.txt")) else []
same = sum(1 for r in RES if r["same"])
print("\n같음 %d / 전체 %d · 인터넷 %d 번 · DART 가짜 응답 %d 번 · 녹화 다시 씀 %d 번 · Rust 가 녹화에 없는 주소를 부름 %d 번"
      % (same, len(RES), NET["net"], NET["fixture"], NET["reuse"], len(miss)))
for m in miss[:20]:
    print("   miss:", m[:200])
json.dump({"results": RES, "net": NET, "miss": miss, "time": time.strftime("%Y-%m-%d %H:%M:%S")},
          open(os.path.join(WORK, "compare_full_result.json"), "w", encoding="utf-8"), ensure_ascii=False, indent=1)
