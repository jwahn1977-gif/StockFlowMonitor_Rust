/* StockFlowMonitor v0.9.15 - 조건검색 · 일정 · 전략 비교 · 목표가 / 리포트 · CSV 저장 (화면 쪽).
 * index.html 의 공용 함수 (L · N · P · D · U · esc · call · $ · segPick · setView · select) 를 쓴다. 계산은 sfm_screen.py · screen.rs. */
"use strict";
function lsGet(k, d){ try { var v = JSON.parse(localStorage.getItem(k)); return v == null ? d : v; } catch(e){ return d; } }
function lsSet(k, v){ try { localStorage.setItem(k, JSON.stringify(v)); } catch(e){} }
var STRAT_NM = {favg:["외인평단","Foreign avg cost"], ichi:["일목균형표","Ichimoku"], boll:["볼린저 밴드 돌파","Bollinger breakout"], ma:["이동평균 교차 (5 · 20)","MA cross (5 · 20)"]};
function stratNm(k){ var x = STRAT_NM[k] || STRAT_NM.favg; return L(x[0], x[1]); }
function stratOpts(sel){ return Object.keys(STRAT_NM).map(function(k){ return '<option value="'+k+'"'+(k === sel ? " selected" : "")+'>'+esc(stratNm(k))+'</option>'; }).join(""); }
function sigTag(t){ return t === "BUY" ? '<b class="buy">▲ ' + L("매수","BUY") + '</b>' : '<b class="sell">▼ ' + L("손절","EXIT") + '</b>'; }
Object.assign(EN, {"구름대 위 · 전환선 > 기준선 · 종가 > 기준선":"Above the cloud · conversion > base · close > base", "종가가 기준선 아래로 이탈":"Close fell below the base line",
  "종가가 볼린저 상단 (20, 2σ) 돌파":"Close broke above the upper Bollinger band (20, 2σ)", "종가가 20일선 아래로 이탈":"Close fell below MA20",
  "5일선이 20일선을 상향 돌파":"MA5 crossed above MA20", "5일선이 20일선을 하향 돌파":"MA5 crossed below MA20",
  "실적":"Earnings", "주총":"AGM", "배당":"Dividend", "증자":"New shares"});

// ------------------------------------------------------------ CSV 저장 (표에 보이는 그대로)
function csvBtn(name, sel){ return '<button class="mini" data-csv="'+esc(name)+'" data-sel="'+esc(sel)+'" title="'+esc(L("이 표를 엑셀에서 여는 CSV 파일로 저장","Save this table as a CSV file"))+'">'+L("CSV 저장","Save CSV")+'</button> <span class="note csvm"></span>'; }
function csvCell(t){ t = String(t).replace(/\s+/g, " ").trim();
  if (/^[+\-]?[\d,]+(\.\d+)?(%p?)?$/.test(t)) return t.replace(/[,+]/g, "");          // 숫자는 쉼표 · + 를 빼 엑셀이 숫자로 읽게
  if (/^[=+\-@]/.test(t) && t !== "-") t = "'" + t;                               // 글자가 수식으로 실행되지 않게
  return /[",]/.test(t) ? '"' + t.replace(/"/g, '""') + '"' : t; }
function csvOf(tbl){ return Array.prototype.map.call(tbl.rows, function(r){
  return Array.prototype.filter.call(r.cells, function(c){ return !c.hasAttribute("data-nocsv"); }).map(function(c){ return csvCell(c.dataset.csvv != null ? c.dataset.csvv : c.textContent); }).join(","); }).join("\n") + "\n"; }
document.addEventListener("click", async function(e){
  var b = e.target.closest("[data-csv]"); if (!b) return;
  var tbl = document.querySelector(b.dataset.sel), m = b.parentNode.querySelector(".csvm"); if (!tbl || !tbl.rows){ m.textContent = L("저장할 표가 없습니다","No table"); return; }
  var txt = csvOf(tbl), name = b.dataset.csv.replace(/[\\\/:*?"<>|\s]+/g, "_"), path = "";
  if (window.SFMA && SFMA.saveCsv){ var d = new Date(), z = function(x){ return ("0" + x).slice(-2); };           // 휴대폰: 다운로드 폴더
    try { path = SFMA.saveCsv(name + "_" + d.getFullYear() + z(d.getMonth() + 1) + z(d.getDate()) + "_" + z(d.getHours()) + z(d.getMinutes()) + z(d.getSeconds()), txt.replace(/\n/g, "\r\n")); } catch(x){} }
  if (path){ m.textContent = L("저장했습니다: ","Saved: ") + path; return; }
  var r = await call("csv_save", name, txt);
  m.textContent = r.ok ? L("저장했습니다: ","Saved: ") + r.path : r.error;
  if (r.ok && !window.SFMA){ m.insertAdjacentHTML("beforeend", ' <button class="mini">' + L("폴더 열기","Open folder") + '</button>'); m.lastChild.onclick = function(){ call("open_path", r.path); }; }
});

// ------------------------------------------------------------ 전략 비교 (일봉 분석의 탭) · 차트 타점 고르기
var STRD = null, STRSEL = lsGet("sfm_strat", "favg"), STRBUSY = "";
if (!STRAT_NM[STRSEL]) STRSEL = "favg";
function strKey(){ return CUR ? CODE + "|" + CUR.fetched + "|" + JSON.stringify(CUR.rule) : ""; }
async function stratLoad(){
  var k = strKey(); if (!k || STRBUSY === k || (STRD && STRD.k === k)) return;
  STRBUSY = k; var r = await call("strategies", CODE); if (STRBUSY === k) STRBUSY = "";
  if (strKey() !== k) return;
  STRD = {k:k, d:r.ok ? r.result : null, err:r.ok ? "" : r.error};
  if (VIEW === "day"){ if (STRSEL !== "favg") drawChart(); if (TAB === "strat") drawTab(); }
}
// 차트 · 마우스 설명이 쓰는 타점 (고른 전략). 외인평단은 분석 결과 그대로
function chartSigs(){
  if (STRSEL === "favg" || !CUR) return CUR ? CUR.signals : [];
  if (!STRD || STRD.k !== strKey()){ stratLoad(); return []; }
  if (!STRD.d) return [];
  var x = STRD.d.items.filter(function(i){ return i.key === STRSEL; })[0];
  return x.signals.map(function(s){ return {i:CUR.series.date.indexOf(s.date), date:s.date, type:s.type, why:s.why, close:s.close, score:2, checks:[]}; }).filter(function(s){ return s.i >= 0; }); }
function drawStrat(el){
  if (!STRD || STRD.k !== strKey()){ el.innerHTML = '<div class="note">' + L("전략별 타점을 계산하는 중…","Calculating…") + '</div>'; stratLoad(); return; }
  if (!STRD.d){ el.innerHTML = '<div class="note">' + esc(STRD.err) + '</div>'; return; }
  var d = STRD.d, bh = d.items[0].backtest, nm = (CUR.name || CODE);
  var h = '<div class="card asof"><span>' + L("비교 기간 ","Period ") + '<b>' + D(d.from) + ' ~ ' + D(d.to) + '</b> (' + d.days + L(" 거래일)"," trading days)") + '</span><span>' + L("같은 기간 보유 ","Buy & hold ") + '<b class="' + U(bh.buy_hold) + '">' + P(bh.buy_hold) + '</b></span>'
    + '<span>' + L("차트에 표시할 타점 ","Marks on the chart ") + '<select id="strSel">' + stratOpts(STRSEL) + '</select></span></div>'
    + '<div class="toolbar">' + csvBtn(nm + "_" + L("전략비교","strategies"), "#strT") + '</div>'
    + '<div class="tblbox"><table id="strT"><tr><th class="l">' + L("전략","Strategy") + '</th><th>' + L("거래","Trades") + '</th><th>' + L("승률","Win rate") + '</th><th>' + L("평균 수익률","Mean") + '</th><th>' + L("누적 수익률","Total") + '</th><th>' + L("보유 대비","vs hold") + '</th><th>' + L("최대 낙폭","Max DD") + '</th><th class="l">' + L("마지막 타점","Last signal") + '</th></tr>';
  d.items.forEach(function(x){ var b = x.backtest, l = x.last, none = !b.count;
    h += '<tr class="row' + (x.key === STRSEL ? " sel" : "") + '" data-str="' + x.key + '"><td class="l"><b>' + esc(stratNm(x.key)) + '</b></td><td>' + b.count + '</td><td>' + (b.win_rate == null ? "-" : b.win_rate + "%") + '</td><td class="' + U(b.avg_ret) + '">' + P(b.avg_ret) + '</td>'
      + '<td class="' + (none ? "" : U(b.total)) + '">' + (none ? "-" : P(b.total)) + '</td><td class="' + (none ? "" : U(b.total - b.buy_hold)) + '">' + (none ? "-" : P(b.total - b.buy_hold) + "p") + '</td><td class="dn">' + (none ? "-" : P(b.mdd)) + '</td>'
      + '<td class="l">' + (l ? sigTag(l.type) + ' ' + D(l.date) : "-") + '</td></tr>'; });
  var it = d.items.filter(function(x){ return x.key === STRSEL; })[0];
  h += '</table></div><div class="toolbar" style="margin-top:8px"><b>' + esc(stratNm(STRSEL)) + L(" 타점"," signals") + '</b>' + csvBtn(nm + "_" + stratNm(STRSEL), "#strS") + '</div><div class="tblbox"><table id="strS"><tr><th class="l">' + L("일자","Date") + '</th><th class="l">' + L("타점","Signal") + '</th><th class="l">' + L("근거","Reason") + '</th><th>' + L("종가","Close") + '</th></tr>'
    + (it.signals.slice().reverse().map(function(s){ return '<tr><td class="l">' + D(s.date) + '</td><td class="l">' + sigTag(s.type) + '</td><td class="l">' + esc(tr(s.why)) + '</td><td>' + N(s.close) + '</td></tr>'; }).join("") || '<tr><td class="l" colspan="4">' + L("이 기간에 타점 없음","No signal in this period") + '</td></tr>')
    + '</table></div><div class="note">' + L("네 전략을 같은 기간 · 같은 방법 (타점 다음 거래일 시가 매매, 왕복 비용 " + bh.cost_pct + " %) 으로 계산했습니다. 외인평단 = [규칙 설정] 의 규칙. 일목균형표 = 종가가 구름대 (9 · 26 · 52, 26 일 앞) 위이고 전환선 > 기준선, 종가 > 기준선이 새로 맞은 날 매수, 종가가 기준선 아래로 내려간 날 손절. 볼린저 밴드 = 종가가 상단 (20, 2σ) 을 넘은 날 매수, 20일선 아래로 내려간 날 손절. 이동평균 = 5일선이 20일선을 위 / 아래로 넘은 날. 짧은 기간의 과거 결과라 앞으로의 수익을 뜻하지 않습니다.",
      "All four use the same period and method (trade at the next open, round-trip cost " + bh.cost_pct + " %). Foreign avg = your rule settings. Ichimoku: buy when close is above the cloud (9 · 26 · 52, shifted 26) with conversion > base and close > base; exit when the close falls below the base line. Bollinger: buy on a close above the upper band (20, 2σ); exit below MA20. MA: MA5 crossing MA20. A short past period does not predict future returns.") + '</div>';
  el.innerHTML = h;
  $("strSel").onchange = function(){ stratPick(this.value); };
  $("strT").onclick = function(e){ var r = e.target.closest("[data-str]"); if (r) stratPick(r.dataset.str); };
}
function stratPick(k){ STRSEL = k; lsSet("sfm_strat", k); drawChart(); drawLegend(); if (TAB === "strat") drawTab(); }

// ------------------------------------------------------------ 조건검색
var SCD = {}, SCM = "KOSPI", SCBUSY = false, SCSORT = lsGet("sfm_scr_sort", {k:"mcap", d:-1});
var SC0 = {strat:"favg", type:"", ago:5, zone:"", score:0, both:false, rmin:"", rmax:"", vr:"", r20:"", hi:"", beat:false};
var SCF = Object.assign({}, SC0, lsGet("sfm_scr", {}));
var SCPRE = {all:{}, buy:{type:"BUY", ago:1, score:3}, flow:{zone:"up", both:true, vr:1.2}, low:{rmax:35}, high:{zone:"up", hi:-5}};
function scrInit(){
  var o = function(v, t, s){ return '<option value="'+v+'"'+(String(v) === String(s) ? " selected" : "")+'>'+t+'</option>'; }, F = SCF;
  var num = function(id, ko, en, w){ return '<label>'+L(ko, en)+' <input type="number" step="any" data-f="'+id+'" value="'+esc(F[id])+'" style="width:calc('+(w || 64)+'px * var(--fs))"></label>'; };
  $("scForm").innerHTML = '<label>'+L("전략","Strategy")+' <select data-f="strat">'+stratOpts(F.strat)+'</select></label>'
    + '<label>'+L("마지막 타점","Last signal")+' <select data-f="type">'+o("", L("상관없음","Any"), F.type)+o("BUY", L("▲ 매수","▲ BUY"), F.type)+o("SELL", L("▼ 손절","▼ EXIT"), F.type)+'</select></label>'
    + '<label>'+L("난 때","Within")+' <select data-f="ago">'+o(0, L("마지막 거래일","last day"), F.ago)+o(1, L("2 거래일 안","2 days"), F.ago)+o(5, L("6 거래일 안","6 days"), F.ago)+o(10, L("11 거래일 안","11 days"), F.ago)+o(999, L("전체","any time"), F.ago)+'</select></label>'
    + '<label>'+L("외인평단","Foreign avg")+' <select data-f="zone">'+o("", L("상관없음","Any"), F.zone)+o("up", L("종가가 위","close above"), F.zone)+o("dn", L("종가가 아래","close below"), F.zone)+'</select></label>'
    + '<label>'+L("확인 조건","Confirmations")+' <select data-f="score">'+[0,1,2,3,4,5,6,7].map(function(k){ return o(k, k ? k + L(" 개 이상","+") : L("상관없음","Any"), F.score); }).join("")+'</select></label>'
    + '<label><input type="checkbox" data-f="both"'+(F.both ? " checked" : "")+'> '+L("외인·기관 동반 매수","Foreign + inst. buying")+'</label>'
    + num("rmin","RSI ≥","RSI ≥",56) + num("rmax","RSI ≤","RSI ≤",56) + num("vr","거래량 배율 ≥","Volume ratio ≥",56) + num("r20","20 일 수익률 % ≥","20-day return % ≥",64) + num("hi","기간 최고가 대비 % ≥","From period high % ≥",64)
    + '<label><input type="checkbox" data-f="beat"'+(F.beat ? " checked" : "")+'> '+L("외인평단 규칙이 보유보다 나음","Rule beat buy & hold")+'</label>';
}
function scrHit(x){
  var F = SCF, s = x.sig[F.strat], n = function(v){ return v === "" || v == null || isNaN(+v) ? null : +v; }, t;
  if (F.type && (!s || s.type !== F.type || s.ago > +F.ago)) return false;
  if (F.zone === "up" && !(x.zone === "above" || x.zone === "rising")) return false;
  if (F.zone === "dn" && x.zone !== "below") return false;
  if (x.score < +F.score) return false;
  if (F.both && x.checks.indexOf("외인·기관 동반") < 0) return false;
  if ((t = n(F.rmin)) != null && !(x.rsi != null && x.rsi >= t)) return false;
  if ((t = n(F.rmax)) != null && !(x.rsi != null && x.rsi <= t)) return false;
  if ((t = n(F.vr)) != null && !(x.vratio != null && x.vratio >= t)) return false;
  if ((t = n(F.r20)) != null && !(x.ret20 != null && x.ret20 >= t)) return false;
  if ((t = n(F.hi)) != null && !(x.high != null && x.high >= t)) return false;
  if (F.beat && !(x.bt.count && x.bt.total > x.bt.buy_hold)) return false;
  return true; }
var SCCOL = [["name","종목","Stock"],["price","현재가","Price"],["ratio","등락률","%"],["mcap","시가총액 (억)","Mkt cap (100M)"],["sig","마지막 타점","Last signal"],["gap","외인평단 대비","vs foreign avg"],["score","확인 조건","Confirm."],
  ["rsi","RSI","RSI"],["vratio","거래량 배율","Vol ratio"],["ret5","5 일","5 d"],["ret20","20 일","20 d"],["high","최고가 대비","From high"],["bt","규칙 수익률","Rule return"],["bh","보유 수익률","Hold return"]];
function scrVal(x, k){ return k === "sig" ? (x.sig[SCF.strat] ? -x.sig[SCF.strat].ago : null) : k === "bt" ? (x.bt.count ? x.bt.total : null) : k === "bh" ? x.bt.buy_hold : x[k]; }
function drawScr(){
  var d = SCD[SCM], box = $("scTbl"); segOn($("scM"), document.querySelector('#scM [data-m="' + SCM + '"]'));
  if (!d){ if (!SCBUSY) box.innerHTML = '<div class="note" style="padding:8px">' + L("[검색] 을 누르면 시가총액 상위 종목의 일별 자료를 받아 조건에 맞는 종목을 찾습니다 (처음은 10 ~ 40 초, 그 뒤 30 분은 바로).","Press [Search] to download daily data of the largest stocks and find matches (10-40 s the first time, instant for the next 30 min).") + '</div>'; $("scNote").textContent = ""; return; }
  var k = SCSORT.k, rows = d.rows.filter(scrHit).sort(function(a, b){ var x = scrVal(a, k), y = scrVal(b, k);
    if (x == null || y == null) return (x == null) - (y == null); return (typeof x === "string" ? x.localeCompare(y, "ko") : x - y) * SCSORT.d; });
  $("scNote").textContent = L("맞는 종목 " + rows.length + " / " + d.count, rows.length + " of " + d.count + " match") + (d.failed ? L(" · 못 받은 종목 " + d.failed, " · failed " + d.failed) : "") + L(" · 자료 기준 "," · as of ") + (d.rows[0] ? D(d.rows[0].date) : "-") + L(" · 받은 시각 "," · loaded ") + d.at;
  var have = {}; OV.forEach(function(o){ have[o.code] = 1; });
  var h = '<table id="scT"><tr>' + SCCOL.map(function(c){ return '<th class="' + (c[0] === "name" || c[0] === "sig" ? "l " : "") + 'srt" data-k="' + c[0] + '">' + esc(L(c[1], c[2])) + (c[0] === k ? (SCSORT.d < 0 ? " ▾" : " ▴") : "") + '</th>'; }).join("") + '<th data-nocsv></th></tr>';
  rows.forEach(function(x){ var s = x.sig[SCF.strat];
    h += '<tr class="row" data-c="' + esc(x.code) + '" data-n="' + esc(x.name) + '"><td class="l"><b>' + esc(x.name) + '</b> <span class="note">' + esc(x.code) + '</span></td><td>' + N(x.price) + '</td><td class="' + U(x.ratio) + '">' + P(x.ratio) + '</td><td>' + N(x.mcap) + '</td>'
      + '<td class="l">' + (s ? sigTag(s.type) + ' ' + D(s.date) + ' <span class="note">' + (s.ago ? s.ago + L(" 일 전"," d ago") : L("마지막 거래일","last day")) + '</span>' : "-") + '</td><td class="' + U(x.gap) + '">' + P(x.gap) + '</td>'
      + '<td title="' + esc(x.checks.map(tr).join(" · ")) + '">' + x.score + '</td><td>' + (x.rsi == null ? "-" : x.rsi.toFixed(1)) + '</td><td>' + (x.vratio == null ? "-" : x.vratio.toFixed(2)) + '</td><td class="' + U(x.ret5) + '">' + P(x.ret5) + '</td><td class="' + U(x.ret20) + '">' + P(x.ret20) + '</td><td>' + P(x.high, 1) + '</td>'
      + '<td class="' + (x.bt.count ? U(x.bt.total) : "") + '">' + (x.bt.count ? P(x.bt.total, 1) : "-") + '</td><td class="' + U(x.bt.buy_hold) + '">' + P(x.bt.buy_hold, 1) + '</td>'
      + '<td data-nocsv>' + (have[x.code] ? '<span class="note">' + L("관심","★") + '</span>' : '<button class="mini" data-sadd="' + esc(x.code) + '" title="' + esc(L("관심 종목에 넣기","Add to watchlist")) + '">＋</button>') + '</td></tr>'; });
  box.innerHTML = h + '</table>' + (rows.length ? "" : '<div class="note" style="padding:8px">' + L("조건에 맞는 종목이 없습니다. 조건을 줄여 보세요.","No match. Loosen the conditions.") + '</div>');
}
async function scrRun(){
  if (SCBUSY) return; var m = SCM, n = +$("scN").value, t = Date.now(); SCBUSY = true; $("scGo").disabled = true;
  var tick = setInterval(function(){ $("scNote").textContent = L("일별 자료를 받는 중… ","Downloading… ") + Math.round((Date.now() - t) / 1000) + L(" 초"," s"); }, 500);
  try { var r = await call("screen", m, n); clearInterval(tick);
    if (r.ok){ SCD[m] = r.result; r.result.at = new Date().toTimeString().slice(0, 5); SCBUSY = false; if (VIEW === "scr") drawScr(); } else $("scNote").textContent = r.error;
  } catch(e){ $("scNote").textContent = String(e && e.message || e); }
  finally { clearInterval(tick); SCBUSY = false; $("scGo").disabled = false; }
}
function scrLoad(){ scrInit(); $("scCsv").innerHTML = csvBtn(L("조건검색","screen"), "#scT"); drawScr(); }
segPick("scM", function(b){ SCM = b.dataset.m; drawScr(); });
$("scGo").onclick = scrRun;
$("scPre").addEventListener("click", function(e){ var b = e.target.closest("[data-p]"); if (!b) return; SCF = Object.assign({}, SC0, SCPRE[b.dataset.p]); lsSet("sfm_scr", SCF); scrInit(); if (SCD[SCM]) drawScr(); else scrRun(); });
$("scForm").addEventListener("input", function(e){ var f = e.target.dataset.f; if (!f) return; SCF[f] = e.target.type === "checkbox" ? e.target.checked : e.target.value; lsSet("sfm_scr", SCF); if (SCD[SCM]) drawScr(); });
$("scTbl").addEventListener("click", async function(e){
  var th = e.target.closest("th[data-k]"); if (th){ SCSORT = {k:th.dataset.k, d:SCSORT.k === th.dataset.k ? -SCSORT.d : th.dataset.k === "name" ? 1 : -1}; lsSet("sfm_scr_sort", SCSORT); drawScr(); return; }
  var tr = e.target.closest("tr.row"), ad = e.target.closest("[data-sadd]"); if (!tr) return;
  if (ad){ ad.disabled = true; var r = await call("add_stock", ad.dataset.sadd, tr.dataset.n, GRP && GRP !== "__fav" ? GRP : null);
    if (r.ok){ var o = await call("overview", false); OV = o.stocks || []; GROUPS = o.groups || []; drawStocks(); drawScr(); } else { ad.disabled = false; $("scNote").textContent = r.error; } return; }
  if (STRAT_NM[SCF.strat]){ STRSEL = SCF.strat; lsSet("sfm_strat", STRSEL); }      // 찾은 전략의 타점을 차트에도
  setView("day"); select(tr.dataset.c, false, tr.dataset.n); });

// ------------------------------------------------------------ 일정
var CAL = null;
async function calLoad(){
  $("calMsg").textContent = L("받는 중…","Loading…"); var r = await call("calendar");
  $("calMsg").textContent = r.ok ? (r.result.errors.length ? L("일부를 못 받음: ","Partly failed: ") + r.result.errors.join(" · ") : L("받은 시각 ","at ") + new Date().toTimeString().slice(0, 5)) : r.error;
  if (r.ok) CAL = r.result; drawCal(); }
function dday(d){ var n = Math.round((Date.parse(d) - Date.parse(CAL.today)) / 864e5); return n === 0 ? L("오늘","today") : n > 0 ? "D-" + n : ""; }
function dueNm(s){ return LANG !== "en" ? s : s.replace("사업보고서", "Annual report").replace("반기보고서", "Half-year report").replace(/([13])분기보고서/, "Q$1 report").replace(" 년)", ")"); }
function drawCal(){
  if (!CAL) return; var none = '<div class="note" style="padding:8px">' + L("없음","None") + '</div>', w = function(x){ return x == null ? "" : N(x); };
  $("calDue").innerHTML = CAL.due.map(function(x){ return '<div class="ni"><b>' + esc(x.date) + '</b> ' + esc(dueNm(x.name)) + ' <span class="note">' + dday(x.date) + '</span></div>'; }).join("");
  $("calIpo").innerHTML = CAL.ipo.length ? '<table id="calT"><tr><th class="l">' + L("종목","Company") + '</th><th class="l">' + L("청약일","Subscription") + '</th><th>' + L("공모가 (원)","Price (KRW)") + '</th><th class="l">' + L("상장일","Listing") + '</th><th class="l">' + L("주관사","Lead manager") + '</th><th class="l">' + L("업종","Sector") + '</th></tr>'
    + CAL.ipo.map(function(x){ return '<tr><td class="l"><b>' + esc(x.name) + '</b></td><td class="l">' + (x.start ? esc(x.start) + ' ~ ' + esc(x.end.slice(5)) + ' <span class="note">' + dday(x.start) + '</span>' : "-") + '</td><td>' + (x.price ? N(x.price) : x.lo ? w(x.lo) + ' ~ ' + w(x.hi) + ' <span class="note">' + L("희망","range") + '</span>' : "-") + '</td><td class="l">' + (x.list && !(x.end && x.list < x.end) ? esc(x.list) : "-") + '</td><td class="l">' + esc(x.manager) + '</td><td class="l">' + esc(x.biz) + '</td></tr>'; }).join("") + '</table>' : none;
  $("calWait").textContent = CAL.ipo_wait ? L("날짜가 아직 없는 상장 심사 종목 " + CAL.ipo_wait + " 개는 뺐습니다.", CAL.ipo_wait + " companies under review without dates are not listed.") : "";
  $("calDisc").innerHTML = CAL.disc.map(function(x){ return '<div class="ni"><span class="ctag">' + esc(tr(x.kind)) + '</span> <a data-dc="' + esc(x.code) + '" data-d="' + esc(x.id) + '">' + esc(x.title) + '</a><div class="meta">' + esc(x.name) + ' · ' + esc(x.time) + '</div></div>'; }).join("") || none;
}
$("calRefresh").onclick = calLoad;
$("calDisc").addEventListener("click", function(e){ var a = e.target.closest("a[data-d]"); if (a){ e.preventDefault(); openDisc(a.dataset.dc, a.dataset.d, a.textContent); } });

// ------------------------------------------------------------ 목표가 · 투자의견 · 리포트 ([재무] 맨 위)
var SINFO = null;
async function sinfoLoad(code){
  SINFO = null; $("finInfoB").innerHTML = '<div class="note">' + L("받는 중…","Loading…") + '</div>';
  var r = await call("stock_info", code); if (FCODE !== code) return;
  if (!r.ok){ $("finInfoB").innerHTML = '<div class="note">' + esc(r.error) + '</div>'; return; } SINFO = r.result; drawSinfo(); }
function drawSinfo(){
  if (!SINFO) return; var s = SINFO, h = "", op = s.opinion;
  if (s.target) h += '<div class="kpi"><span>' + L("목표가 평균","Mean target") + ' <b>' + N(s.target) + L(" 원"," KRW") + '</b></span><span>' + L("종가 (" + s.close_date.slice(5) + ") ","Close (" + s.close_date.slice(5) + ") ") + '<b>' + N(s.close) + '</b> · ' + L("목표가까지 ","to target ") + '<b class="' + U(s.upside) + '">' + P(s.upside, 1) + '</b></span>'
    + '<span>' + L("투자의견 평균","Mean opinion") + ' <b>' + (op == null ? "-" : op.toFixed(2)) + '</b> <span class="note">' + L("/ 5 (5 = 강력 매수, 4 = 매수, 3 = 중립)","/ 5 (5 strong buy, 4 buy, 3 hold)") + '</span></span><span class="note">' + esc(s.date) + L(" 기준"," as of") + '</span></div>';
  else h += '<div class="note">' + L("이 종목은 증권사 목표가 자료가 없습니다.","No analyst target for this stock.") + '</div>';
  if (s.reports.length) h += '<div class="tblbox"><table id="finRep"><tr><th class="l">' + L("날짜","Date") + '</th><th class="l">' + L("증권사","Broker") + '</th><th class="l">' + L("제목","Title") + '</th><th class="l">' + L("의견","Opinion") + '</th><th>' + L("목표가","Target") + '</th><th>' + L("종가 대비","vs close") + '</th></tr>'
    + s.reports.map(function(x){ var g = x.goal && s.close ? (x.goal / s.close - 1) * 100 : null; return '<tr><td class="l">' + esc(x.date) + '</td><td class="l">' + esc(x.broker) + '</td><td class="l"><a href="' + esc(x.url) + '" target="_blank" rel="noopener">' + esc(x.title) + '</a></td><td class="l">' + (esc(x.opinion) || "-") + '</td><td>' + N(x.goal) + '</td><td class="' + U(g) + '">' + P(g, 1) + '</td></tr>'; }).join("") + '</table></div>';
  $("finInfoB").innerHTML = h; }

document.addEventListener("displaylang", function(){ drawLegend(); if (VIEW === "scr") scrLoad(); drawCal(); drawSinfo(); });
