/* StockFlowMonitor 공통 차트 엔진 (일봉 · 주봉 · 월봉 · 분봉 · 미국 일봉이 함께 씀)
 *  - 확대 · 축소: 왼쪽 끌기 = 그 구간 확대, 휠 = 커서 기준 확대 / 축소, 가운데 버튼 · 더블클릭 = 전체 보기,
 *                오른쪽 끌기 (또는 Shift + 끌기) = 좌우 이동
 *  - 칸 높이: 칸 사이 경계를 끌면 위 · 아래 칸 높이, 맨 아래 날짜 띠를 끌면 전체 높이 (마우스 · 손가락), 두 번 누르면 기본. 차트마다 기억 (sfm_ph_<id>)
 *  - 칸마다 왼쪽 위 범례 (색 점 + 이름, 누르면 보이기 · 숨기기), 오른쪽 위 ☰ (보조지표 고르기) · × (칸 닫기)
 *  - 보조지표: 이동평균 5 · 10 · 20 · 60 · 120, 볼린저 밴드, 매물대 (10 구간, 비중 % [거래량]), 거래량 (+ 이평 5 · 10 · 20),
 *              RSI (14) + Signal (9), MACD, 스토캐스틱, OBV, MFI, ADX (14) + DI, ATR (14, 종가 대비 %), CMF (20)
 *  - 현재가 꼬리표 (가격 + 등락 %), 보이는 구간 최고 · 최저 (현재가 대비 % · 날짜), 보이는 봉 개수
 *  - 덧그리기 자리 (opt.overlay) 와 좌표 변환 (geo.X · I · Y · V) - 그리기 도구 · 내 평단선이 씀
 * 화면 쪽 공용 함수 L() · css() · N() 를 쓴다.
 */
(function(){
"use strict";
// ------------------------------------------------------------ 지표 계산
function sma(a, n){ var o = new Array(a.length).fill(null), s = 0, k = 0, q = [];
  for (var i = 0; i < a.length; i++){ var v = a[i]; q.push(v); if (v != null){ s += v; k++; }
    if (q.length > n){ var x = q.shift(); if (x != null){ s -= x; k--; } }
    if (q.length === n && k === n) o[i] = s / n; } return o; }
function ema(a, n){ var o = new Array(a.length).fill(null), al = 2 / (n + 1), e = null, c = 0, s = 0;
  for (var i = 0; i < a.length; i++){ var v = a[i]; if (v == null) continue;
    if (e == null){ s += v; c++; if (c === n){ e = s / n; o[i] = e; } } else { e = v * al + e * (1 - al); o[i] = e; } } return o; }
function boll(c, n, k){ var m = sma(c, n), up = new Array(c.length).fill(null), dn = up.slice();
  for (var i = n - 1; i < c.length; i++){ if (m[i] == null) continue; var s = 0; for (var j = i - n + 1; j <= i; j++) s += (c[j] - m[i]) * (c[j] - m[i]);
    var sd = Math.sqrt(s / n); up[i] = m[i] + k * sd; dn[i] = m[i] - k * sd; } return {m:m, up:up, dn:dn}; }
function rsi(c, n){ var o = new Array(c.length).fill(null), ag = 0, al = 0;
  for (var i = 1; i < c.length; i++){ var d = c[i] - c[i-1], g = d > 0 ? d : 0, l = d < 0 ? -d : 0;
    if (i <= n){ ag += g / n; al += l / n; if (i === n) o[i] = al === 0 ? 100 : 100 - 100 / (1 + ag / al); }
    else { ag = (ag * (n - 1) + g) / n; al = (al * (n - 1) + l) / n; o[i] = al === 0 ? 100 : 100 - 100 / (1 + ag / al); } } return o; }
function macd(c){ var a = ema(c, 12), b = ema(c, 26), m = c.map(function(_, i){ return a[i] == null || b[i] == null ? null : a[i] - b[i]; });
  var s = ema(m, 9); return {m:m, s:s, h:m.map(function(v, i){ return v == null || s[i] == null ? null : v - s[i]; })}; }
function stoch(h, l, c, n, kk, dd){ var r = new Array(c.length).fill(null);
  for (var i = n - 1; i < c.length; i++){ var hi = -Infinity, lo = Infinity; for (var j = i - n + 1; j <= i; j++){ hi = Math.max(hi, h[j]); lo = Math.min(lo, l[j]); }
    r[i] = hi === lo ? 50 : (c[i] - lo) / (hi - lo) * 100; }
  var k = sma(r, kk); return {k:k, d:sma(k, dd)}; }
function obv(c, v){ var o = [0]; for (var i = 1; i < c.length; i++) o.push(o[i-1] + (c[i] > c[i-1] ? v[i] : c[i] < c[i-1] ? -v[i] : 0)); return o; }
function mfi(h, l, c, v, n){ var o = new Array(c.length).fill(null), tp = c.map(function(_, i){ return (h[i] + l[i] + c[i]) / 3; });
  for (var i = n; i < c.length; i++){ var p = 0, q = 0; for (var j = i - n + 1; j <= i; j++){ var f = tp[j] * v[j]; if (tp[j] > tp[j-1]) p += f; else if (tp[j] < tp[j-1]) q += f; }
    o[i] = q === 0 ? 100 : 100 - 100 / (1 + p / q); } return o; }
function trueRange(h, l, c, i){ return Math.max(h[i] - l[i], Math.abs(h[i] - c[i-1]), Math.abs(l[i] - c[i-1])); }
// ATR · ADX: 와일더 (Wilder) 평활 - TA-Lib 과 같은 값 (시험 tests\test_ind_v0914.py)
function atr(h, l, c, n){ var o = new Array(c.length).fill(null), s = 0;
  for (var i = 1; i < c.length; i++){ var t = trueRange(h, l, c, i);
    if (i <= n){ s += t; if (i === n) o[i] = s / n; } else o[i] = (o[i-1] * (n - 1) + t) / n; } return o; }
function adx(h, l, c, n){ var N0 = c.length, A = new Array(N0).fill(null), P = A.slice(), M = A.slice(), t = 0, p = 0, m = 0, s = 0, k = 0;
  for (var i = 1; i < N0; i++){ var u = h[i] - h[i-1], d = l[i-1] - l[i], pd = u > 0 && u > d ? u : 0, md = d > 0 && d > u ? d : 0, tr = trueRange(h, l, c, i);
    if (i < n){ t += tr; p += pd; m += md; continue; }
    t += tr - t / n; p += pd - p / n; m += md - m / n;
    P[i] = t > 0 ? 100 * p / t : 0; M[i] = t > 0 ? 100 * m / t : 0;
    var dx = P[i] + M[i] > 0 ? 100 * Math.abs(P[i] - M[i]) / (P[i] + M[i]) : 0; k++;
    if (k <= n){ s += dx; if (k === n) A[i] = s / n; } else A[i] = (A[i-1] * (n - 1) + dx) / n; }
  return {a:A, p:P, m:M}; }
function cmf(h, l, c, v, n){ var o = new Array(c.length).fill(null), a = 0, b = 0, f = [];
  for (var i = 0; i < c.length; i++){ f.push(h[i] > l[i] ? ((c[i] - l[i]) - (h[i] - c[i])) / (h[i] - l[i]) * v[i] : 0); a += f[i]; b += v[i];
    if (i >= n){ a -= f[i-n]; b -= v[i-n]; } if (i >= n - 1 && b) o[i] = a / b; } return o; }
window.SFM_IND = {sma:sma, ema:ema, boll:boll, rsi:rsi, macd:macd, stoch:stoch, obv:obv, mfi:mfi, atr:atr, adx:adx, cmf:cmf};

// ------------------------------------------------------------ 지표 목록 (화면 차림표)
// 이동평균 색은 평단 선 (외인 빨강 · 기관 파랑 · 개인 초록) 과 겹치지 않게
var MA = [[5,"#f472b6"],[10,"#f59e0b"],[20,"#a855f7"],[60,"#14b8a6"],[120,"#94a3b8"]];
var MAC = {}; MA.forEach(function(m){ MAC[m[0]] = m[1]; });
var ITEMS = [
  ["ma5","이동평균 5","MA 5"],["ma10","이동평균 10","MA 10"],["ma20","이동평균 20","MA 20"],["ma60","이동평균 60","MA 60"],["ma120","이동평균 120","MA 120"],
  ["bb","볼린저 밴드 (20, 2σ)","Bollinger (20, 2σ)"],["vp","매물대 (10 구간)","Volume profile (10 bins)"],
  ["vol","거래량 (이평 5 · 10 · 20)","Volume (MA 5 · 10 · 20)"],["rsi","RSI (14) + Signal (9)","RSI (14) + Signal (9)"],["macd","MACD (12, 26, 9)","MACD (12, 26, 9)"],
  ["stoch","스토캐스틱 (14, 3, 3)","Stochastic (14, 3, 3)"],["obv","OBV","OBV"],["mfi","MFI (14)","MFI (14)"],
  ["adx","ADX (14) + DI 추세 강도","ADX (14) + DI"],["atr","ATR (14) 변동 폭 %","ATR (14), % of close"],["cmf","CMF (20) 자금 유입","CMF (20)"]];
var UPC = "#e5484d", DNC = "#3b82f6", VPC = {n:["rgba(132,160,40,.20)","#8f9f2c"], cur:["rgba(229,72,77,.20)","#e5484d"], poc:["rgba(59,130,246,.22)","#3b82f6"]};
var MINH = {main:120, sub:40};   // 칸 최소 높이 (px)

function SChart(id, wrap, opt){
  var me = this; this.id = id; this.wrap = wrap; this.opt = opt || {};
  this.cv = wrap.querySelector("canvas"); this.tip = wrap.querySelector(".ftip, #tip, #ltip");
  this.D = null; this.a = 0; this.b = 0; this.hover = -1; this.my = null; this.sel = null; this.pan = null; this.geo = null;
  var d = this.opt.defaults || {}; this.ind = {};
  try { this.ind = JSON.parse(localStorage.getItem("sfm_ind_" + id) || "null") || {}; } catch(e){ this.ind = {}; }
  var first = !this.ind._v;
  ITEMS.forEach(function(it){ if (me.ind[it[0]] == null) me.ind[it[0]] = !!d[it[0]]; });
  if (first){ ["ma5","ma10","ma20","ma60"].forEach(function(k){ me.ind[k] = true; }); this.ind._v = 2; }   // 이동평균 기본 5 · 10 · 20 · 60
  try { this.ph = JSON.parse(localStorage.getItem("sfm_ph_" + id) || "null") || {}; } catch(e){ this.ph = {}; }   // 칸 높이 (px, 칸 열쇠별)
  this.hits = []; this.pg = null; this.rs = null; this.fitF = 1; this.eatClick = false;
  this.ctype = localStorage.getItem("sfm_ct_" + id) || this.opt.ctype || "candle";
  this.dr = {tool:null, items:[], sel:-1, drag:null, key:null, color:(localStorage.getItem("sfm_drcol") || "#facc15")};
  if (this.opt.menu) this.buildMenu(this.opt.menu);
  this.bind();
  if (first) this.save();
}
SChart.prototype.save = function(){ try { localStorage.setItem("sfm_ind_" + this.id, JSON.stringify(this.ind)); localStorage.setItem("sfm_ct_" + this.id, this.ctype); } catch(e){} };
// 설정 묶음 바꾸기 (보조지표 · 봉 / 선 · 칸 높이를 id 별로 기억): 국내 [평단 분석 | 일반 차트] 가 같은 캔버스에서 따로 기억
SChart.prototype.setStore = function(id, defaults, ctype){
  if (this.id === id) return false;
  var me = this, d = defaults || {}; this.id = id;
  try { this.ind = JSON.parse(localStorage.getItem("sfm_ind_" + id) || "null") || {}; } catch(e){ this.ind = {}; }
  var first = !this.ind._v;
  ITEMS.forEach(function(it){ if (me.ind[it[0]] == null) me.ind[it[0]] = !!d[it[0]]; });
  if (first){ ["ma5","ma10","ma20","ma60"].forEach(function(k){ me.ind[k] = true; }); this.ind._v = 2; }
  try { this.ph = JSON.parse(localStorage.getItem("sfm_ph_" + id) || "null") || {}; } catch(e){ this.ph = {}; }
  this.ctype = localStorage.getItem("sfm_ct_" + id) || ctype || "candle";
  if (first) this.save();
  if (this.fillMenu) this.fillMenu();
  return true;
};
SChart.prototype.savePH = function(){ try { localStorage.setItem("sfm_ph_" + this.id, JSON.stringify(this.ph)); } catch(e){} };
// 범례로 끈 선 (보조지표는 켜 둔 채 그리지만 않음)
SChart.prototype.vis = function(k){ return this.ind["v_" + k] !== false; };
SChart.prototype.toggleVis = function(k){ this.ind["v_" + k] = !this.vis(k); this.save(); this.draw(); };
// 칸 높이: f 배 (모든 칸) · 기본으로
SChart.prototype.scaleH = function(f){ var me = this; if (!this.pg) return;
  this.pg.forEach(function(p){ var mn = p.k === "main" ? MINH.main : MINH.sub; me.ph[p.key] = Math.max(mn, Math.round(p.h / me.fitF * f)); });
  this.savePH(); this.draw(); };
SChart.prototype.resetH = function(keys){ var me = this; if (keys) keys.forEach(function(k){ delete me.ph[k]; }); else this.ph = {}; this.savePH(); this.draw(); };
SChart.prototype.openInd = function(){ var b = this.opt.menu && this.opt.menu.querySelector(".indbtn"); if (b) b.click(); };
SChart.prototype.closePane = function(sp){ if (sp.k === "pane") this.ind["pane_" + sp.key] = false; else this.ind[sp.k] = false;
  this.save(); this.calc(); if (this.fillMenu) this.fillMenu(); this.draw(); };
// 보이는 날짜 글 (최고 · 최저 표시): 20261210 → 2026/12/10, 분봉 → 12/10 13:05
SChart.prototype.dlab = function(i){ var D = this.D; if (D.dlab) return D.dlab(i); var t = D.t ? String(D.t[i]) : "";
  if (t.length === 8) return t.slice(0,4) + "/" + t.slice(4,6) + "/" + t.slice(6,8);
  if (t.length >= 12) return t.slice(4,6) + "/" + t.slice(6,8) + " " + t.slice(8,10) + ":" + t.slice(10,12);
  return D.xlab(i); };

// [보조지표 ▾] 펼침 칸 자리: 단추 왼쪽 끝에 맞추되 본문 칸 (#right) 밖으로 나가지 않게 왼쪽 · 오른쪽을 보정.
// 본문 칸이 펼침 칸보다 좁거나 휴대폰 폭 (600 px 이하) 이면 화면 아래쪽 시트로 연다.
// 단추가 넘치면 옆으로 미는 도구 띠 (overflow-x:auto) 안이면 띠가 펼침 칸을 잘라 안 보이므로 (v0.9.7 [분 ▾] · ⚙ 버그)
// 화면 기준 자리 (position:fixed, 단추 바로 아래) 로 띄우고, 화면 · 띠가 밀리거나 폭이 바뀌면 닫는다.
function clipBox(el){
  for (var p = el.parentElement; p && p !== document.body; p = p.parentElement){
    if (p.id === "right" || p.tagName === "MAIN") return null;
    var s = getComputedStyle(p); if (s.overflowX !== "visible" || s.overflowY !== "visible") return p; }
  return null; }
function placePop(pop, btn){
  var box = document.getElementById("right") || document.documentElement, br = box.getBoundingClientRect(),
      lo = br.left + 6, hi = br.left + box.clientWidth - 6, host = pop.parentNode.getBoundingClientRect(),
      fx = !!clipBox(pop) && window.innerWidth > 600;
  pop.classList.remove("sheet"); pop.classList.toggle("fixd", fx); pop.style.left = "0px"; pop.style.top = fx ? "0px" : ""; pop.style.maxHeight = ""; pop.classList.add("open");
  var pw = pop.offsetWidth;
  if (hi - lo < pw + 8 || window.innerWidth <= 600){ pop.classList.remove("fixd"); pop.classList.add("sheet"); pop.style.left = ""; pop.style.top = ""; return; }
  if (fx){ var b = btn.getBoundingClientRect();
    pop.style.left = Math.round(Math.max(lo, Math.min(hi - pw, b.left))) + "px"; pop.style.top = Math.round(b.bottom + 4) + "px";
    pop.style.maxHeight = Math.max(160, Math.round(window.innerHeight - b.bottom - 14)) + "px"; return; }
  var x = Math.max(lo, Math.min(hi - pw, host.left));
  pop.style.left = Math.round(x - host.left) + "px";
}
window.SFM_placePop = placePop;
(function(){ var fw = window.innerWidth, shut = function(){ Array.prototype.forEach.call(document.querySelectorAll(".indpop.fixd.open"), function(x){ x.classList.remove("open"); }); };
  document.addEventListener("scroll", function(e){ var t = e.target; if (t && t.closest && t.closest(".indpop")) return; shut(); }, true);
  window.addEventListener("resize", function(){ if (window.innerWidth !== fw){ fw = window.innerWidth; shut(); } }); })();

// 도구 띠 (한 줄): [⛶ 전체 화면] [보조지표 ▾] [⚙ 차트 설정] [✎ 그리기 도구]
//   ⚙ 안: 봉 / 선 · 칸 높이 − ＋ 기본 · 전체 보기 · 끌기 도움말. ✎ = 그리기 도구 띠 (도구 띠 아래 한 줄) 보이기 · 숨기기 (기억)
// ▲ 매수 · ▼ 손절 타점 보이기 (on = 보임): 화면의 범례 값 (HIDE[sigKey]) 을 같이 바꿈 → 범례 · 차트 다시 그림
SChart.prototype.setSig = function(on){ var sk = this.D && this.D.sigKey || "sig"; if (typeof shown === "function" && typeof toggleLine === "function" && shown(sk) !== on) toggleLine(sk); };
SChart.prototype.buildMenu = function(el){
  var me = this;
  el.innerHTML = '<button class="mini mxbtn" title="'+L("전체 화면 (가로 모드) - 다시 누르거나 Esc = 원래대로","Full screen (landscape) - press again or Esc to return")+'">⛶</button>'
    + '<span class="indw"><button class="mini indbtn" title="'+L("보조지표 고르기","Pick indicators")+'">'+L("<span class=ilong>보조</span>지표 ▾","Ind<span class=ilong>icators</span> ▾")+'</button><div class="indpop"></div></span>'
    + '<span class="indw"><button class="mini cfgbtn" title="'+L("차트 설정 (봉 / 선 · 칸 높이 · 전체 보기)","Chart settings (candles / line · pane heights · fit all)")+'">⚙</button><div class="indpop cfgpop"></div></span>'
    + (this.opt.store ? '<button class="mini drbtn" title="'+L("그리기 도구 띠 보이기 · 숨기기 (추세선 · 수평선 · 설명선 · 메모)","Show / hide the drawing tools (trend line · horizontal line · callout · memo)")+'">✎</button>' : "");
  var pop = el.querySelector(".indpop:not(.cfgpop)"), cfg = el.querySelector(".cfgpop");
  function fill(){
    var sk = me.D && me.D.marks && typeof toggleLine === "function" ? (me.D.sigKey || "sig") : null, sOn = !!sk && (typeof shown !== "function" || shown(sk));
    var sigLab = function(){ return '<label title="'+L("차트의 ▲ 매수 · ▼ 손절 타점 보이기 · 숨기기 (범례를 눌러도 같음, 이 차트에 기억)","Show / hide the ▲ entry · ▼ exit marks of this chart (same as clicking the legend, remembered per chart)")+'"><input type="checkbox" data-sig="1"'+(sOn?" checked":"")+'> '+L("▲ 매수 · ▼ 손절 타점","▲ Entry · ▼ Exit marks")+'</label>'; };
    var ex = me.D && me.D.panes ? me.D.panes.filter(function(p){ return p.key && p.name; }).map(function(p){ return ["pane_" + p.key, p.name[0], p.name[1], true]; }) : [];
    pop.innerHTML = '<div class="indhd"><b>'+L("보조지표","Indicators")+'</b><button class="mini indx">'+L("닫기","Close")+'</button></div><div class="indl">' + (sk ? sigLab() : "")
      + ITEMS.concat(ex).map(function(it){ var on = it[3] ? me.ind[it[0]] !== false : me.ind[it[0]];
        return '<label><input type="checkbox" data-ind="'+it[0]+'"'+(on?" checked":"")+'> '+L(it[1],it[2])+'</label>'; }).join("") + '</div>';
    cfg.innerHTML = '<div class="indhd"><b>'+L("차트 설정","Chart settings")+'</b><button class="mini indx">'+L("닫기","Close")+'</button></div>'
      + '<div class="cfgrow"><span class="note">'+L("그림","Draw")+'</span><span class="seg"><button class="mini" data-ct="candle">'+L("봉","Candles")+'</button><button class="mini" data-ct="line">'+L("선","Line")+'</button></span>'
      + '<button class="mini" data-full="1" title="'+L("가운데 버튼 · 두 번 누르기와 같음","Same as middle button / double-click")+'">'+L("전체 보기","Fit all")+'</button></div>'
      + '<div class="cfgrow"><span class="note">'+L("칸 높이","Pane height")+'</span><button class="mini" data-hz="0.9" title="'+L("모든 칸 낮게","All panes lower")+'">−</button><button class="mini" data-hz="1.1" title="'+L("모든 칸 높게","All panes taller")+'">＋</button><button class="mini" data-hz="0">'+L("기본 높이","Default")+'</button></div>'
      + (sk ? '<div class="cfgrow"><span class="note">'+L("타점","Marks")+'</span>'+sigLab()+'</div>' : "")
      + (me.opt.cfgExtra ? me.opt.cfgExtra() : "")
      + '<div class="note cfgnote">'+L("칸 사이 경계를 끌면 위 · 아래 칸 높이, 맨 아래 날짜 띠를 끌면 차트 전체 높이가 바뀝니다 (두 번 누르면 기본). 칸 왼쪽 위 이름을 누르면 그 선을 숨기고 다시 보이며, 오른쪽 위 ☰ = 보조지표 고르기, × = 칸 닫기. 왼쪽 끌기 = 구간 확대 · 휠 = 확대 / 축소 · 가운데 버튼 · 두 번 누르기 = 전체 · 오른쪽 끌기 = 이동 · 손가락 두 개 = 확대 · 이동.",
        "Drag the border between panes to resize them, drag the date strip at the bottom to resize the whole chart (double-click = default). Click a name at the top-left of a pane to hide / show that line; ☰ = pick indicators, × = close the pane. Drag = zoom to range · wheel = zoom · middle button / double-click = fit all · right-drag = pan · two fingers = zoom / pan.")+'</div>';
    Array.prototype.forEach.call(cfg.querySelectorAll("[data-ct]"), function(b){ b.classList.toggle("on", b.dataset.ct === me.ctype);
      b.onclick = function(){ me.ctype = b.dataset.ct; me.save(); fill(); me.draw(); }; });
    cfg.querySelector("[data-full]").onclick = function(){ me.full(); };
    Array.prototype.forEach.call(cfg.querySelectorAll("[data-sig]"), function(c){ c.onchange = function(){ me.setSig(c.checked); }; });
    if (me.opt.cfgBind) me.opt.cfgBind(cfg);
    Array.prototype.forEach.call(cfg.querySelectorAll("[data-hz]"), function(b){ b.onclick = function(){ var f = +b.dataset.hz; if (f) me.scaleH(f); else me.resetH(); }; });
  }
  fill(); this.fillMenu = fill;
  this.relabel = function(){
    el.querySelector(".mxbtn").title = L("전체 화면 (가로 모드) - 다시 누르거나 Esc = 원래대로","Full screen (landscape) - press again or Esc to return");
    var ib = el.querySelector(".indbtn"); ib.title = L("보조지표 고르기","Pick indicators"); ib.innerHTML = L("<span class=ilong>보조</span>지표 ▾","Ind<span class=ilong>icators</span> ▾");
    el.querySelector(".cfgbtn").title = L("차트 설정 (봉 / 선 · 칸 높이 · 전체 보기)","Chart settings (candles / line · pane heights · fit all)");
    var db = el.querySelector(".drbtn"); if (db) db.title = L("그리기 도구 띠 보이기 · 숨기기 (추세선 · 수평선 · 설명선 · 메모)","Show / hide the drawing tools (trend line · horizontal line · callout · memo)");
    if (me.drLabel) me.drLabel(); fill(); };
  function opener(btn, p){ btn.onclick = function(e){ e.stopPropagation(); var op = !p.classList.contains("open");
    Array.prototype.forEach.call(document.querySelectorAll(".indpop.open"), function(x){ x.classList.remove("open"); });
    if (op){ fill(); placePop(p, this); } }; }
  opener(el.querySelector(".indbtn"), pop); opener(el.querySelector(".cfgbtn"), cfg);
  [pop, cfg].forEach(function(p){ p.addEventListener("click", function(e){ e.stopPropagation(); if (e.target.closest(".indx")) p.classList.remove("open"); }); });
  var pw0 = window.innerWidth;   // 폭이 바뀌면 닫음 (높이만 바뀌는 휴대폰 자판 · 주소줄은 그대로)
  window.addEventListener("resize", function(){ if (window.innerWidth !== pw0){ pw0 = window.innerWidth; pop.classList.remove("open"); cfg.classList.remove("open"); } });
  pop.addEventListener("change", function(e){ if (e.target.dataset.sig){ me.setSig(e.target.checked); return; } var k = e.target.dataset.ind; if (!k) return; me.ind[k] = e.target.checked; me.save(); me.calc(); me.draw(); });
  document.addEventListener("click", function(){ pop.classList.remove("open"); cfg.classList.remove("open"); });
  el.querySelector(".mxbtn").onclick = function(e){ e.stopPropagation(); if (window.SFM_MAX) window.SFM_MAX(me); };
  if (this.opt.store){
    // 그리기 도구는 도구 띠 아래 따로 한 줄 (✎ 로 보이기 · 숨기기)
    var tb = el.closest(".toolbar") || el.parentNode;
    if (!this.drRow){ this.drRow = document.createElement("div"); this.drRow.className = "toolbar drrow"; tb.parentNode.insertBefore(this.drRow, tb.nextSibling); }
    this.drRow.innerHTML = "";
    var drOn = function(){ try { return localStorage.getItem("sfm_drrow_" + me.id) === "1"; } catch(x){ return false; } };
    var drShow = function(on){ me.drRow.style.display = on ? "" : "none"; el.querySelector(".drbtn").classList.toggle("on", on); };
    drShow(drOn());
    el.querySelector(".drbtn").onclick = function(){ var on = !drOn(); try { localStorage.setItem("sfm_drrow_" + me.id, on ? "1" : "0"); } catch(x){}
      drShow(on); if (!on && me.dr.tool){ me.dr.tool = null; if (me.drSync) me.drSync(); } };
    var dg = document.createElement("span"); dg.className = "drgrp";
    var TD = [["", "↖", "고르기 · 옮기기 (그림을 누르면 고르고, 끌면 옮김 · 끝점을 끌면 늘림 · Delete = 지우기)", "Select / move (click a drawing to select, drag to move, drag an end point to stretch · Delete = remove)"],
        ["trend", "╱", "추세선: 시작점에서 끝점까지 끌기", "Trend line: drag from start to end"],
        ["ray", "⟋", "연장 추세선: 끝점 너머 오른쪽 끝까지 늘림", "Ray: extends past the end point to the right edge"],
        ["hline", "―", "수평선: 가격을 누르기", "Horizontal line: click a price"],
        ["callout", "💬", "설명선: 가리킬 곳에서 글 상자 자리까지 끌기 → 글 쓰기", "Callout: drag from the target to the box position → type text"],
        ["memo", "📝", "메모: 붙일 날을 누르기 → 글 쓰기 (두 번 누르면 고침)", "Memo: click a bar → type text (double-click to edit)"]];
    dg.innerHTML = TD.map(function(t){ return '<button class="mini drt" data-tool="'+t[0]+'" title="'+L(t[2],t[3])+'">'+t[1]+'</button>'; }).join("")
      + '<input type="color" class="drcol" value="'+this.dr.color+'" title="'+L("그림 색","Drawing colour")+'">'
      + '<button class="mini drdel" title="'+L("고른 그림 지우기 (Delete)","Delete selected (Delete key)")+'">'+L("지우기","Delete")+'</button>'
      + '<button class="mini drclr" title="'+L("이 종목의 그림을 모두 지우기","Remove all drawings of this stock")+'">'+L("모두 지우기","Clear")+'</button>';
    this.drRow.appendChild(dg);
    var sync = function(){ Array.prototype.forEach.call(dg.querySelectorAll(".drt"), function(b){ b.classList.toggle("on", (b.dataset.tool || null) === me.dr.tool); });
      me.cv.style.cursor = me.dr.tool ? "crosshair" : ""; };
    this.drSync = sync; sync();
    this.drLabel = function(){ Array.prototype.forEach.call(dg.querySelectorAll(".drt"), function(b, k){ if (TD[k]) b.title = L(TD[k][2], TD[k][3]); });
      dg.querySelector(".drcol").title = L("그림 색","Drawing colour");
      var d1 = dg.querySelector(".drdel"), d2 = dg.querySelector(".drclr");
      d1.title = L("고른 그림 지우기 (Delete)","Delete selected (Delete key)"); d1.textContent = L("지우기","Delete");
      d2.title = L("이 종목의 그림을 모두 지우기","Remove all drawings of this stock"); d2.textContent = L("모두 지우기","Clear"); };
    Array.prototype.forEach.call(dg.querySelectorAll(".drt"), function(b){ b.onclick = function(){ me.dr.tool = b.dataset.tool || null; me.dr.sel = -1; sync(); me.draw(); }; });
    dg.querySelector(".drcol").oninput = function(){ me.dr.color = this.value; try { localStorage.setItem("sfm_drcol", this.value); } catch(e){}
      if (me.dr.sel >= 0){ me.dr.items[me.dr.sel].color = this.value; me.drSave(); me.draw(); } };
    dg.querySelector(".drdel").onclick = function(){ me.drDelete(); };
    dg.querySelector(".drclr").onclick = function(){ if (!me.dr.items.length) return;
      if (!window.confirm(L("이 종목 차트의 그림 " + me.dr.items.length + " 개를 모두 지울까요?", "Remove all " + me.dr.items.length + " drawings on this chart?"))) return;
      me.dr.items = []; me.dr.sel = -1; me.drSave(); me.draw(); };
  }
};

// ------------------------------------------------------------ 그리기 도구 (추세선 · 연장선 · 수평선 · 설명선 · 메모)
// 점은 {t: 봉 시각 문자열, v: 가격} 로 저장 - 분봉 단위를 바꿔도 같은 시각 · 가격에 남는다.
SChart.prototype.tIdx = function(t){ var T = this.D.t, lo = 0, hi = T.length - 1; if (t <= T[0]) return 0; if (t >= T[hi]) return hi;
  while (lo < hi){ var mid = (lo + hi + 1) >> 1; if (T[mid] <= t) lo = mid; else hi = mid - 1; } return lo; };
SChart.prototype.pt = function(p){ var G = this.geo, i = Math.max(0, Math.min(this.D.n - 1, G.I(p.x))); return {t:this.D.t[i], v:G.V(p.y)}; };
SChart.prototype.xy = function(q){ var G = this.geo; return {x:G.X(this.tIdx(q.t)), y:G.Y(q.v)}; };
SChart.prototype.drSave = function(){ if (this.opt.store && this.dr.key) this.opt.store.save(this.dr.key, this.dr.items.map(function(it){ var o = {}; for (var k in it) if (k[0] !== "_") o[k] = it[k]; return o; })); };
SChart.prototype.drLoad = function(key){ var me = this; if (!this.opt.store || key === this.dr.key) return; this.dr.key = key; this.dr.items = []; this.dr.sel = -1;
  this.opt.store.load(key).then(function(items){ if (me.dr.key === key){ me.dr.items = items || []; me.draw(); } }); };
SChart.prototype.drDelete = function(){ if (this.dr.sel < 0) return; this.dr.items.splice(this.dr.sel, 1); this.dr.sel = -1; this.drSave(); this.draw(); };
function segDist(px, py, x1, y1, x2, y2){ var dx = x2 - x1, dy = y2 - y1, l = dx * dx + dy * dy, t = l ? Math.max(0, Math.min(1, ((px - x1) * dx + (py - y1) * dy) / l)) : 0;
  return Math.hypot(px - x1 - t * dx, py - y1 - t * dy); }
SChart.prototype.rayEnd = function(A, B){ var G = this.geo, xe = G.padL + G.plotW; if (Math.abs(B.x - A.x) < 1e-6) return B; var k = (B.y - A.y) / (B.x - A.x);
  return B.x >= A.x ? {x:xe, y:A.y + k * (xe - A.x)} : {x:G.padL, y:A.y + k * (G.padL - A.x)}; };
// 맞은 그림: {k: 그림 번호, h: 끝점 번호 (없으면 -1)}
SChart.prototype.hit = function(p){
  var G = this.geo, its = this.dr.items;
  for (var k = its.length - 1; k >= 0; k--){ var it = its[k];
    if (it.type === "hline"){ if (Math.abs(p.y - G.Y(it.v)) < 6) return {k:k, h:-1}; continue; }
    var P = it.p.map(this.xy, this);
    for (var h = 0; h < P.length; h++) if (Math.hypot(p.x - P[h].x, p.y - P[h].y) < 7) return {k:k, h:h};
    if (it._box && p.x >= it._box.x && p.x <= it._box.x + it._box.w && p.y >= it._box.y && p.y <= it._box.y + it._box.h) return {k:k, h:-1};
    if (it.type === "trend" || it.type === "ray"){ var E = it.type === "ray" ? this.rayEnd(P[0], P[1]) : P[1]; if (segDist(p.x, p.y, P[0].x, P[0].y, E.x, E.y) < 6) return {k:k, h:-1}; }
    if (it.type === "callout" && segDist(p.x, p.y, P[0].x, P[0].y, P[1].x, P[1].y) < 6) return {k:k, h:-1};
  }
  return null;
};
SChart.prototype.drDown = function(p, e){
  if (!this.opt.store || !this.D || !this.D.t) return false; var G = this.geo, dr = this.dr;
  if (p.y < G.p0.y || p.y > G.p0.y + G.p0.h || p.x < G.padL || p.x > G.padL + G.plotW) return false;
  var q = this.pt(p);
  if (dr.tool){
    var it = {type:dr.tool, color:dr.color};
    if (dr.tool === "hline"){ it.v = q.v; dr.items.push(it); dr.tool = null; this.drSync(); this.drSave(); this.draw(); return true; }
    if (dr.tool === "memo"){ it.p = [q]; it.text = ""; dr.items.push(it); dr.sel = dr.items.length - 1; dr.tool = null; this.drSync(); this.draw(); this.edit(it, true); return true; }
    it.p = [q, {t:q.t, v:q.v}]; if (dr.tool === "callout") it.text = "";
    dr.items.push(it); dr.sel = dr.items.length - 1; dr.drag = {k:dr.sel, h:1, isNew:true}; return true;
  }
  var hit = this.hit(p);
  if (!hit){ if (dr.sel >= 0){ dr.sel = -1; this.draw(); } return false; }
  dr.sel = hit.k; var cur = dr.items[hit.k];
  dr.drag = {k:hit.k, h:hit.h, i0:this.tIdx(cur.p ? cur.p[0].t : this.D.t[0]), x0:p.x, y0:p.y, orig:JSON.parse(JSON.stringify(cur))};
  this.draw(); return true;
};
SChart.prototype.drMove = function(p){
  var dr = this.dr; if (!dr.drag) return false; var it = dr.items[dr.drag.k], G = this.geo, me = this; if (!it) return false;
  if (dr.drag.isNew || dr.drag.h >= 0){ it.p[dr.drag.isNew ? 1 : dr.drag.h] = this.pt(p); }
  else { var o = dr.drag.orig, di = Math.round((p.x - dr.drag.x0) / G.bw), dv = G.V(p.y) - G.V(dr.drag.y0);
    if (it.type === "hline") it.v = o.v + dv;
    else it.p = o.p.map(function(q){ var i = Math.max(0, Math.min(me.D.n - 1, me.tIdx(q.t) + di)); return {t:me.D.t[i], v:q.v + dv}; }); }
  this.draw(); return true;
};
SChart.prototype.drUp = function(){
  var dr = this.dr; if (!dr.drag) return false; var d = dr.drag, it = dr.items[d.k]; dr.drag = null;
  if (d.isNew){ dr.tool = null; this.drSync();
    var A = this.xy(it.p[0]), B = this.xy(it.p[1]);
    if (Math.hypot(A.x - B.x, A.y - B.y) < 5 && it.type !== "callout"){ dr.items.splice(d.k, 1); dr.sel = -1; this.draw(); return true; }
    if (it.type === "callout"){ if (Math.hypot(A.x - B.x, A.y - B.y) < 5) it.p[1] = this.pt({x:A.x + 40, y:A.y - 40}); this.draw(); this.edit(it, true); return true; } }
  this.drSave(); this.draw(); return true;
};
// 글 고치기 상자 (설명선 · 메모)
SChart.prototype.edit = function(it, isNew){
  var me = this, box = this.wrap.querySelector(".dredit");
  if (!box){ box = document.createElement("div"); box.className = "dredit"; this.wrap.appendChild(box); }
  var P = this.xy(it.p[it.p.length - 1]);
  box.innerHTML = '<textarea rows="3" placeholder="'+L("글을 쓰세요 (Ctrl+Enter = 확인)","Type text (Ctrl+Enter = OK)")+'"></textarea><div><button class="mini ok">'+L("확인","OK")+'</button> <button class="mini no">'+L("취소","Cancel")+'</button></div>';
  box.style.left = Math.max(4, Math.min(this.geo.W - 260, P.x + 10)) + "px"; box.style.top = Math.max(4, P.y - 10) + "px"; box.style.display = "block";
  var ta = box.querySelector("textarea"); ta.value = it.text || ""; setTimeout(function(){ ta.focus(); }, 0);
  function close(ok){ box.style.display = "none";
    if (ok){ it.text = ta.value.trim(); }
    if (!it.text && (isNew || ok)){ var k = me.dr.items.indexOf(it); if (k >= 0) me.dr.items.splice(k, 1); me.dr.sel = -1; }
    me.drSave(); me.draw(); }
  box.querySelector(".ok").onclick = function(){ close(true); }; box.querySelector(".no").onclick = function(){ close(false); };
  ta.onkeydown = function(e){ e.stopPropagation(); if (e.key === "Enter" && e.ctrlKey) close(true); if (e.key === "Escape") close(false); };
};
SChart.prototype.drawItems = function(g, G, F){
  if (!this.opt.store || !this.D || !this.D.t) return; var me = this, dr = this.dr, bg = css("--bg");
  g.save(); g.beginPath(); g.rect(G.padL, G.p0.y, G.plotW, G.p0.h); g.clip();
  dr.items.forEach(function(it, k){
    var sel = k === dr.sel, col = it.color || "#facc15"; g.strokeStyle = g.fillStyle = col; g.lineWidth = sel ? 2.6 : 1.8; g.setLineDash([]); it._box = null;
    if (it.type === "hline"){ var y = G.Y(it.v); g.beginPath(); g.moveTo(G.padL, y); g.lineTo(G.padL + G.plotW, y); g.stroke();
      g.textAlign = "left"; g.fillText((G.V ? "" : "") + (me.D.fmt || N)(it.v), G.padL + 4, y - F * .7); return; }
    var P = it.p.map(me.xy, me);
    if (it.type === "trend" || it.type === "ray"){ var E = it.type === "ray" ? me.rayEnd(P[0], P[1]) : P[1];
      g.beginPath(); g.moveTo(P[0].x, P[0].y); g.lineTo(E.x, E.y); g.stroke();
      if (sel){ var ch = (it.p[1].v / it.p[0].v - 1) * 100, nb = Math.abs(me.tIdx(it.p[1].t) - me.tIdx(it.p[0].t));
        g.textAlign = "left"; g.fillText((ch > 0 ? "+" : "") + ch.toFixed(2) + "% · " + nb + L(" 봉"," bars"), P[1].x + 8, P[1].y - F * .6); } }
    if (it.type === "callout" || it.type === "memo"){
      var lines = String(it.text || "").split("\n").slice(0, 6), pad = 6, lh = F * 1.35, w = 0;
      g.font = F + "px 'Malgun Gothic',Arial"; lines.forEach(function(s){ w = Math.max(w, g.measureText(s).width); }); w += pad * 2; var h = lines.length * lh + pad * 1.2;
      var bx, by;
      if (it.type === "callout"){ bx = P[1].x - w / 2; by = P[1].y - h / 2;
        var cx = Math.max(bx, Math.min(bx + w, P[0].x)), cy = Math.max(by, Math.min(by + h, P[0].y));
        g.beginPath(); g.moveTo(cx, cy); g.lineTo(P[0].x, P[0].y); g.stroke();
        var ang = Math.atan2(P[0].y - cy, P[0].x - cx); g.beginPath(); g.moveTo(P[0].x, P[0].y);
        g.lineTo(P[0].x - 10 * Math.cos(ang - .4), P[0].y - 10 * Math.sin(ang - .4)); g.lineTo(P[0].x - 10 * Math.cos(ang + .4), P[0].y - 10 * Math.sin(ang + .4)); g.closePath(); g.fill();
        g.fillStyle = bg; g.globalAlpha = .9; g.fillRect(bx, by, w, h); g.globalAlpha = 1; g.strokeRect(bx + .5, by + .5, w, h); g.fillStyle = col; }
      else { g.beginPath(); g.arc(P[0].x, P[0].y, 5, 0, Math.PI * 2); g.fill(); bx = P[0].x + 8; by = P[0].y - h - 8;
        if (by < G.p0.y + 2) by = P[0].y + 8; if (bx + w > G.padL + G.plotW) bx = P[0].x - 8 - w;
        g.globalAlpha = .92; g.fillRect(bx, by, w, h); g.globalAlpha = 1; g.strokeStyle = bg; g.strokeRect(bx + .5, by + .5, w, h); g.fillStyle = "#111"; }
      g.textAlign = "left"; lines.forEach(function(s, j){ g.fillText(s, bx + pad, by + pad * .6 + lh * (j + .5)); });
      it._box = {x:bx, y:by, w:w, h:h}; g.fillStyle = col; }
    if (sel) P.forEach(function(q){ g.fillStyle = bg; g.strokeStyle = col; g.lineWidth = 2; g.beginPath(); g.arc(q.x, q.y, 5, 0, Math.PI * 2); g.fill(); g.stroke(); });
  });
  g.restore();
};

// D = {n, o,h,l,c,v, xlab(i), dkey(i) (날 구분 · 없으면 생략), lines:[{arr,color,w,dash,key,label}], levels:[{v,color,label,key,w,dash}],
//      marks:[{i,type,size}], sigKey (타점 보이기 키 - 기본 "sig", 화면의 shown · toggleLine), shade(i)->색, panes:[{title, lines:[...], zero, fmt, refs:[..], key}], fmt, volLine, extTip(i)}
SChart.prototype.setData = function(D, keep){
  var pn = this.D ? this.D.n : 0, pa = this.a, pb = this.b, follow = pb >= pn;
  this.D = D; this.calc(); if (D.drawKey) this.drLoad(D.drawKey);
  if (keep && pn){
    var w = pb - pa;
    if (follow){ this.b = D.n; this.a = Math.max(0, D.n - w); } else { this.a = Math.min(pa, D.n - 2); this.b = Math.min(pb, D.n); }
  } else this.full();
  this.draw();
};
SChart.prototype.calc = function(){
  var D = this.D; if (!D) return; var I = {}, c = D.c, me = this;
  MA.forEach(function(m){ if (me.ind["ma" + m[0]]) I["ma" + m[0]] = sma(c, m[0]); });
  if (this.ind.bb) I.bb = boll(c, 20, 2);
  if (this.ind.rsi){ I.rsi = rsi(c, 14); I.rsis = sma(I.rsi, 9); }
  if (this.ind.vol) [5, 10, 20].forEach(function(n){ I["vma" + n] = sma(D.v, n); });
  if (this.ind.macd) I.macd = macd(c);
  if (this.ind.stoch) I.stoch = stoch(D.h, D.l, c, 14, 3, 3);
  if (this.ind.obv) I.obv = obv(c, D.v);
  if (this.ind.mfi) I.mfi = D.mfi || mfi(D.h, D.l, c, D.v, 14);
  if (this.ind.adx) I.adx = adx(D.h, D.l, c, 14);
  if (this.ind.atr) I.atr = atr(D.h, D.l, c, 14).map(function(x, i){ return x == null || !c[i] ? null : x / c[i] * 100; });
  if (this.ind.cmf) I.cmf = cmf(D.h, D.l, c, D.v, 20);
  this.I = I;
};
SChart.prototype.setView = function(a, b){ if (!this.D) return; var n = this.D.n;
  a = Math.round(a); b = Math.round(b); if (b - a < 8){ var m = (a + b) / 2; a = Math.round(m - 4); b = a + 8; }
  if (a < 0){ b -= a; a = 0; } if (b > n){ a -= b - n; b = n; } this.a = Math.max(0, a); this.b = Math.min(n, b); this.draw(); };
SChart.prototype.full = function(){ if (!this.D) return; this.a = 0; this.b = this.D.n; this.draw(); };
SChart.prototype.last = function(cnt){ if (!this.D) return; this.setView(this.D.n - cnt, this.D.n); };

// ------------------------------------------------------------ 그리기
// 칸 목록 (주 칸 + 아래 칸): 칸마다 열쇠 (key) 와 기본 높이 (h0). 끌어서 정한 높이 (this.ph[key]) 가 있으면 그것을 쓴다.
SChart.prototype.layout = function(fs){
  var me = this, D = this.D, subH = Math.round(105 * fs), PG = [];
  PG.push({k:"main", key:"main", h0:Math.max(200, (this.opt.mainH ? this.opt.mainH() : 360))});
  if (D && this.ind.vol) PG.push({k:"vol", key:"vol", h0:Math.round(.8 * subH)});
  if (D && D.panes) D.panes.forEach(function(p, j){ var key = p.key || ("p" + j); if (me.ind["pane_" + key] === false) return;
    PG.push({k:"pane", p:p, key:"pane_" + key, h0:Math.round((p.h || 1) * subH)}); });
  ["rsi","macd","stoch","obv","mfi","adx","atr","cmf"].forEach(function(k){ if (D && me.ind[k]) PG.push({k:k, key:k, h0:Math.round(.85 * subH)}); });
  PG.forEach(function(p){ var v = me.ph[p.key]; p.h = v > 0 ? v : p.h0; });
  return PG;
};
function kfmt(v){ var A = Math.abs(v); return A >= 1e6 ? (v / 1e6).toFixed(1) + "M" : A >= 1e3 ? (v / 1e3).toFixed(0) + "K" : v.toFixed(0); }
// 꼬리표 글자색: 밝은 바탕이면 검정, 어두우면 흰색
function ink(c){ var m = /^#([0-9a-f]{2})([0-9a-f]{2})([0-9a-f]{2})$/i.exec(c || ""); if (!m) return "#fff";
  var y = (parseInt(m[1], 16) * 299 + parseInt(m[2], 16) * 587 + parseInt(m[3], 16) * 114) / 255000; return y > .62 ? "#111" : "#fff"; }
// 오른쪽 눈금 칸의 값 꼬리표 (칸 안으로 맞춤)
SChart.prototype.tag = function(g, G, pn, y, text, color, F, rows){
  rows = rows || 1; var hh = F * (rows === 2 ? 2.4 : 1.3), yy = Math.max(pn.y + hh / 2, Math.min(pn.y + pn.h - hh / 2, y));
  if (this._tg){   // 같은 칸의 다른 꼬리표와 겹치면: 빈 자리 (다른 꼬리표 바로 위 · 아래) 중 원래 값에 가장 가까운 곳
    var occ = this._tg.filter(function(t){ return t.k === pn.key; }), lo_ = pn.y + hh / 2, hi_ = pn.y + pn.h - hh / 2;
    var free = function(c){ return occ.every(function(t){ return c + hh / 2 <= t.y0 || c - hh / 2 >= t.y1; }); };
    if (!free(yy)){ var cs = []; occ.forEach(function(t){ cs.push(t.y1 + hh / 2 + 1, t.y0 - hh / 2 - 1); });
      cs = cs.filter(function(c){ return c >= lo_ && c <= hi_ && free(c); }).sort(function(p, q){ return Math.abs(p - yy) - Math.abs(q - yy); });
      if (cs.length) yy = cs[0]; }
    this._tg.push({k:pn.key, y0:yy - hh / 2, y1:yy + hh / 2}); }
  g.fillStyle = color; g.fillRect(G.padL + G.plotW + 1, yy - hh / 2, G.W - G.padL - G.plotW - 2, hh);
  g.fillStyle = ink(color); g.textAlign = "left";
  if (rows === 2){ g.fillText(text[0], G.padL + G.plotW + 5, yy - F * .55); g.fillText(text[1], G.padL + G.plotW + 5, yy + F * .6); }
  else g.fillText(text, G.padL + G.plotW + 5, yy);
};
// 칸 왼쪽 위 범례: 제목 + (색 점 + 이름). 이름을 누르면 그 선 보이기 · 숨기기 (흐린 글 + 가로줄 = 숨김)
SChart.prototype.legend = function(g, x, y, title, ents, F, C, maxX){
  var me = this, h = Math.round(F * 1.5), r = Math.max(3, F * .32), pad = 4;
  g.textBaseline = "middle"; g.textAlign = "left";
  var w = pad + (title ? g.measureText(title).width + 8 : 0);
  ents.forEach(function(e){ e.w = r * 2 + 4 + g.measureText(e.name).width + 9; w += e.w; });
  if (maxX && x + w > maxX){   // 좁으면 제목을 줄임
    while (title && title.length > 4 && x + w > maxX){ var t2 = title.slice(0, -2) + "…"; w -= g.measureText(title).width - g.measureText(t2).width; title = t2; } }
  g.fillStyle = C.bg; g.globalAlpha = .78; g.fillRect(x, y, w, h); g.globalAlpha = 1;
  var cx = x + pad, cy = y + h / 2;
  if (title){ g.fillStyle = C.txt; g.fillText(title, cx, cy); cx += g.measureText(title).width + 8; }
  ents.forEach(function(e){ var on = me.vis(e.vk); g.globalAlpha = on ? 1 : .38;
    g.fillStyle = e.color; g.beginPath(); g.arc(cx + r, cy, r, 0, Math.PI * 2); g.fill();
    g.fillStyle = C.txt; g.fillText(e.name, cx + r * 2 + 4, cy);
    if (!on){ g.strokeStyle = C.txt; g.lineWidth = 1; g.beginPath(); g.moveTo(cx, cy + .5); g.lineTo(cx + e.w - 7, cy + .5); g.stroke(); }
    g.globalAlpha = 1;
    me.hits.push({id:"lg:" + e.vk, x:cx - 2, y:y, w:e.w, h:h, fn:function(){ me.toggleVis(e.vk); }});
    cx += e.w; });
  return x + w;
};
// 칸 오른쪽 위 단추: ☰ = 보조지표 고르기, × = 이 칸 닫기
SChart.prototype.pbtn = function(g, G, pn, F, C, sp, canClose){
  var me = this, s = Math.round(F * 1.5), x = G.padL + G.plotW - 3 - s, y = pn.y + 3;
  function one(id, ch, fn){ g.fillStyle = C.bg; g.globalAlpha = .85; g.fillRect(x, y, s, s); g.globalAlpha = 1;
    g.strokeStyle = C.line; g.lineWidth = 1; g.strokeRect(x + .5, y + .5, s - 1, s - 1);
    g.fillStyle = C.mut; g.textAlign = "center"; g.fillText(ch, x + s / 2, y + s / 2 + .5);
    me.hits.push({id:id, x:x, y:y, w:s, h:s, fn:fn}); x -= s + 3; }
  if (canClose) one("x:" + sp.key, "×", function(){ me.closePane(sp); });
  one("m:" + sp.key, "☰", function(){ me.openInd(); });
};
SChart.prototype.draw = function(){
  var me = this, D = this.D, cv = this.cv, wrap = this.wrap, dpr = window.devicePixelRatio || 1;
  var fs = parseFloat(css("--fs")) || 1, F = Math.round(11 * fs), txt = css("--txt"), mut = css("--mut"), line = css("--line"), bg = css("--bg");
  var C = {txt:txt, mut:mut, line:line, bg:bg};
  // 칸 높이: 기본 또는 끌어서 정한 높이. 전체 화면 (this.fitTo) 이면 비율을 지키며 화면 높이에 맞춤
  var top = 6, bot = Math.round(22 * fs), gap = Math.max(10, Math.round(10 * fs));
  var PG = this.layout(fs), sum = 0; PG.forEach(function(p){ sum += p.h; });
  var fix = top + bot + gap * (PG.length - 1), T = this.fitTo || 0;
  this.fitF = T > fix + 160 ? (T - fix) / sum : 1;
  var yy0 = top; PG.forEach(function(p){ p.h = Math.max(p.k === "main" ? MINH.main : MINH.sub, Math.round(p.h * me.fitF)); p.y = yy0; yy0 += p.h + gap; });
  var Hh = yy0 - gap + bot;
  this.pg = PG; this.gap = gap; this.bot = bot; this.hits = []; this._ax = []; this._tg = [];
  wrap.style.height = Hh + "px";
  var W = wrap.clientWidth; cv.width = W * dpr; cv.height = Hh * dpr;
  var g = cv.getContext("2d"); g.setTransform(dpr,0,0,dpr,0,0); g.clearRect(0,0,W,Hh);
  this.geo = null;
  if (!D || D.n < 2){ return; }
  if (this.b <= this.a || this.b > D.n){ this.a = 0; this.b = D.n; }
  var a = this.a, b = this.b, m = b - a, fmt = D.fmt || N;
  var padL = 8, padR = Math.round(78 * fs), plotW = W - padL - padR, bw = plotW / m;
  var X = function(i){ return padL + (i - a + .5) * bw; };
  g.font = F + "px 'Malgun Gothic',Arial"; g.textBaseline = "middle";
  var show = function(k){ return typeof shown === "function" ? shown(k) : true; };
  var cur = D.c[D.n - 1], prev = D.c[D.n - 2], pct = D.lastPct != null ? D.lastPct : (prev ? (cur / prev - 1) * 100 : 0);
  // --- 주 칸 범위
  var p0 = PG[0], lo = Infinity, hi = -Infinity, cand = this.ctype === "candle";
  for (var i = a; i < b; i++){ if (cand){ lo = Math.min(lo, D.l[i]); hi = Math.max(hi, D.h[i]); } else { lo = Math.min(lo, D.c[i]); hi = Math.max(hi, D.c[i]); } }
  function inc(arr){ for (var i = a; i < b; i++){ var v = arr[i]; if (v == null) continue; lo = Math.min(lo, v); hi = Math.max(hi, v); } }
  (D.lines || []).forEach(function(s){ if (s.range !== false && show(s.key)) inc(s.arr); });
  if (this.I.bb && this.vis("bb")){ inc(this.I.bb.up); inc(this.I.bb.dn); }
  var plo = lo, phi = hi;
  (D.levels || []).forEach(function(s){ if (s.v && show(s.key) && s.v > plo * .97 && s.v < phi * 1.03){ lo = Math.min(lo, s.v); hi = Math.max(hi, s.v); } });
  if (!isFinite(lo)){ lo = 0; hi = 1; } var pd = (hi - lo) * .07 || 1, lo0 = lo; lo -= pd; hi += pd; if (lo0 >= 0 && lo < 0) lo = 0;   // 가격은 0 밑으로 안 내림
  var exT = F * 2; if (p0.h > exT * 4) hi += (hi - lo) * exT / (p0.h - exT);   // 위쪽 = 범례 자리 (최고가 글이 범례와 겹치지 않게)
  var Y = function(v){ return p0.y + p0.h - (v - lo) / (hi - lo) * p0.h; }, V = function(y){ return lo + (p0.y + p0.h - y) / p0.h * (hi - lo); };
  var geo = {padL:padL, plotW:plotW, bw:bw, a:a, b:b, W:W, H:Hh, top:top, bot:bot, p0:p0, lo:lo, hi:hi, X:X, Y:Y, V:V, I:function(x){ return a + Math.floor((x - padL) / bw); }};
  g.strokeStyle = line; g.lineWidth = 1; g.strokeRect(padL + .5, p0.y + .5, plotW, p0.h);
  g.fillStyle = mut; g.textAlign = "left";
  for (var k = 0; k <= 6; k++){ var v = lo + (hi - lo) * k / 6, yy = Y(v);
    if (k && k < 6){ g.globalAlpha = .35; g.beginPath(); g.moveTo(padL, yy + .5); g.lineTo(padL + plotW, yy + .5); g.stroke(); g.globalAlpha = 1; }
    me._ax.push({k:p0.key, t:fmt(v), y:Math.min(p0.y + p0.h - F/2, Math.max(p0.y + F/2, yy))}); }
  g.save(); g.beginPath(); g.rect(padL, p0.y, plotW, p0.h); g.clip();
  // 음영 (예: 외인평단 아래 · 시간외)
  if (D.shade) for (i = a; i < b; i++){ var sc = D.shade(i); if (sc){ g.fillStyle = sc; g.fillRect(X(i) - bw/2, p0.y, bw + .5, p0.h); } }
  // 날 구분선
  if (D.dkey) for (i = Math.max(1, a); i < b; i++) if (D.dkey(i) !== D.dkey(i-1)){ g.strokeStyle = mut; g.globalAlpha = .6; g.setLineDash([2,3]); g.beginPath(); g.moveTo(X(i) - bw/2, p0.y); g.lineTo(X(i) - bw/2, p0.y + p0.h); g.stroke(); g.setLineDash([]); g.globalAlpha = 1; }
  // 매물대 (차트 왼쪽, 보이는 구간 저가 ~ 고가를 10 구간): 비중 % [거래량], 현재가 구간 = 빨강 테두리, 가장 많은 구간 = 파랑
  if (this.ind.vp && this.vis("vp")){ var NB = 10, vlo = Infinity, vhi = -Infinity;
    for (i = a; i < b; i++){ vlo = Math.min(vlo, cand ? D.l[i] : D.c[i]); vhi = Math.max(vhi, cand ? D.h[i] : D.c[i]); }
    if (vhi > vlo){ var bins = new Array(NB).fill(0), tot = 0, bs = (vhi - vlo) / NB;
      for (i = a; i < b; i++){ var tp = (D.h[i] + D.l[i] + D.c[i]) / 3, bi = Math.min(NB - 1, Math.max(0, Math.floor((tp - vlo) / bs))); bins[bi] += D.v[i] || 0; tot += D.v[i] || 0; }
      var bmax = Math.max.apply(null, bins) || 1, poc = bins.indexOf(bmax), curIn = cur >= vlo && cur <= vhi, cb = Math.min(NB - 1, Math.max(0, Math.floor((cur - vlo) / bs)));
      for (k = 0; k < NB; k++){ var yt = Y(vlo + (k + 1) * bs), yb = Y(vlo + k * bs), hb = yb - yt, wv = bins[k] / bmax * plotW * .3, isC = curIn && k === cb;
        var cc = k === poc ? VPC.poc : isC ? VPC.cur : VPC.n;
        g.fillStyle = cc[0]; g.fillRect(padL, yt + 1, wv, Math.max(1, hb - 2));
        if (isC){ g.strokeStyle = VPC.cur[1]; g.lineWidth = 1.4; g.strokeRect(padL + .7, yt + 1.7, Math.max(1, wv - 1.4), Math.max(1, hb - 3.4)); }
        if (hb >= F + 3 && bins[k] && tot){ var vt = L("비중 ","") + (bins[k] / tot * 100).toFixed(1) + "% [" + kfmt(bins[k]) + "]", tw0 = g.measureText(vt).width;
          g.fillStyle = bg; g.globalAlpha = .6; g.fillRect(padL + 2, (yt + yb) / 2 - F * .6, tw0 + 6, F * 1.2); g.globalAlpha = 1;
          g.fillStyle = k === poc || isC ? cc[1] : mut; g.textAlign = "left"; g.fillText(vt, padL + 5, (yt + yb) / 2); } } } }
  function path(arr, yf, color, w, dash, i0, i1){ g.strokeStyle = color; g.lineWidth = w; g.setLineDash(dash || []); g.beginPath(); var pen = false;
    for (var i = Math.max(0, (i0 == null ? a : i0) - 1); i < Math.min(arr.length, (i1 == null ? b : i1) + 1); i++){ var v = arr[i]; if (v == null){ pen = false; continue; }
      if (pen) g.lineTo(X(i), yf(v)); else { g.moveTo(X(i), yf(v)); pen = true; } } g.stroke(); g.setLineDash([]); }
  // 볼린저
  if (this.I.bb && this.vis("bb")){ var B2 = this.I.bb; g.fillStyle = "rgba(148,163,184,.10)"; g.beginPath(); var st = false;
    for (i = a; i < b; i++){ if (B2.up[i] == null) continue; if (!st){ g.moveTo(X(i), Y(B2.up[i])); st = true; } else g.lineTo(X(i), Y(B2.up[i])); }
    for (i = b - 1; i >= a; i--){ if (B2.dn[i] == null) continue; g.lineTo(X(i), Y(B2.dn[i])); } g.closePath(); g.fill();
    path(B2.up, Y, "#94a3b8", 1, [4,3]); path(B2.dn, Y, "#94a3b8", 1, [4,3]); path(B2.m, Y, "#94a3b8", 1); }
  // 계열 선 (평단 등)
  (D.lines || []).forEach(function(s){ if (show(s.key)) path(s.arr, Y, s.color, s.w || 1.6, s.dash); });
  // 가격
  if (show("close")){
    if (cand){ for (i = a; i < b; i++){ var up = D.c[i] >= D.o[i], x = X(i); g.strokeStyle = g.fillStyle = up ? UPC : DNC;
        g.beginPath(); g.moveTo(x, Y(D.h[i])); g.lineTo(x, Y(D.l[i])); g.stroke();
        var yA = Y(Math.max(D.o[i], D.c[i])), yB = Y(Math.min(D.o[i], D.c[i])); g.fillRect(x - Math.max(.5, bw * .36), yA, Math.max(1, bw * .72), Math.max(1, yB - yA)); } }
    else path(D.c, Y, txt, 1.8, D.lineDash);
    // 현재가 점선
    var ycur = Y(cur); if (ycur > p0.y && ycur < p0.y + p0.h){ g.strokeStyle = pct > 0 ? UPC : pct < 0 ? DNC : mut; g.globalAlpha = .55; g.setLineDash([2,3]); g.lineWidth = 1;
      g.beginPath(); g.moveTo(padL, ycur + .5); g.lineTo(padL + plotW, ycur + .5); g.stroke(); g.setLineDash([]); g.globalAlpha = 1; } }
  // 이동평균
  MA.forEach(function(mm){ var arr = me.I["ma" + mm[0]]; if (!arr || !me.vis("ma" + mm[0])) return; path(arr, Y, mm[1], 1.3); });
  g.restore();
  // 범례 (주 칸 왼쪽 위): 이평 ● 5 ● 10 ● 20 ● 60 · 볼린저 · 매물대
  var lg = [];
  MA.forEach(function(mm){ if (me.I["ma" + mm[0]]) lg.push({vk:"ma" + mm[0], color:mm[1], name:String(mm[0])}); });
  var lgT = lg.length ? L("이평","MA") : "";
  if (this.I.bb) lg.push({vk:"bb", color:"#94a3b8", name:L("볼린저","BB")});
  if (this.ind.vp) lg.push({vk:"vp", color:VPC.poc[1], name:L("매물대","Vol. profile")});
  if (lg.length) this.legend(g, padL + 3, p0.y + 3, lgT, lg, F, C, padL + plotW - F * 2);
  this.pbtn(g, geo, p0, F, C, PG[0], false);
  // 수평선 (가격대 밖이면 끝에 값과 거리)
  var slot = {up:0, dn:0};
  (D.levels || []).forEach(function(s){ if (!s.v || !show(s.key)) return;
    if (s.v < lo || s.v > hi){ var upw = s.v > hi, yy = upw ? p0.y + F * (2.6 + 1.2 * slot.up++) : p0.y + p0.h - F * (1 + 1.2 * slot.dn++);
      g.fillStyle = s.color; g.textAlign = "right"; g.fillText((upw ? "▲ " : "▼ ") + s.label + " " + fmt(s.v) + " (" + P((s.v / cur - 1) * 100) + ")", padL + plotW - 4, yy); return; }
    g.strokeStyle = s.color; g.lineWidth = s.w || 1.6; g.setLineDash(s.dash || []); g.beginPath(); g.moveTo(padL, Y(s.v)); g.lineTo(padL + plotW, Y(s.v)); g.stroke(); g.setLineDash([]);
    g.fillStyle = s.color; g.textAlign = "right"; g.fillText(s.label + " " + fmt(s.v), padL + plotW - 4, Y(s.v) - F * .7);
    me.tag(g, geo, p0, Y(s.v), fmt(s.v), s.color, F); });
  // 타점
  if (show(D.sigKey || "sig")) (D.marks || []).forEach(function(s){ if (s.i < a || s.i >= b) return; var x = X(s.i), buy = s.type === "BUY", sz = s.size || 6;
    var yy = buy ? Y(cand ? D.l[s.i] : D.c[s.i]) + 7 : Y(cand ? D.h[s.i] : D.c[s.i]) - 7;
    g.fillStyle = buy ? UPC : DNC; g.beginPath();
    if (buy){ g.moveTo(x, yy); g.lineTo(x - sz, yy + sz * 1.5); g.lineTo(x + sz, yy + sz * 1.5); } else { g.moveTo(x, yy); g.lineTo(x - sz, yy - sz * 1.5); g.lineTo(x + sz, yy - sz * 1.5); }
    g.closePath(); g.fill(); g.strokeStyle = bg; g.lineWidth = 1; g.stroke(); });
  // 보이는 구간 최고 · 최저: 값 (현재가가 그 값보다 몇 %) · 날짜
  if (show("close")){ var iH = a, iL = a, hv = function(i){ return cand ? D.h[i] : D.c[i]; }, lv = function(i){ return cand ? D.l[i] : D.c[i]; };
    for (i = a; i < b; i++){ if (hv(i) > hv(iH)) iH = i; if (lv(i) < lv(iL)) iL = i; }
    [[iH, hv(iH), true], [iL, lv(iL), false]].forEach(function(q){ var x = X(q[0]), y = Y(q[1]), v = q[1]; if (!v) return;
      var t = (q[2] ? L("최고 ","High ") : L("최저 ","Low ")) + fmt(v) + " (" + P((cur / v - 1) * 100) + ") " + me.dlab(q[0]);
      var tw = g.measureText(t).width, right = x + 18 + tw <= padL + plotW - 4, tx = right ? x + 16 : Math.max(padL + 2, x - 16 - tw);
      var ty = q[2] ? Math.max(p0.y + F * .8, y - 3) : Math.min(p0.y + p0.h - F * .8, y + 3), col = q[2] ? UPC : DNC;
      g.strokeStyle = col; g.lineWidth = 1; g.beginPath(); g.moveTo(x, y); g.lineTo(right ? tx - 2 : tx + tw + 2, ty); g.stroke();
      g.fillStyle = bg; g.globalAlpha = .7; g.fillRect(tx - 2, ty - F * .62, tw + 4, F * 1.24); g.globalAlpha = 1;
      g.fillStyle = col; g.textAlign = "left"; g.fillText(t, tx, ty); }); }
  // 현재가 꼬리표 (가격 + 등락 %)
  if (show("close")) this.tag(g, geo, p0, Y(cur), [fmt(cur), P(pct)], pct > 0 ? UPC : pct < 0 ? DNC : "#64748b", F, 2);
  // --- 아래 칸
  PG.slice(1).forEach(function(sp){ me.sub(g, sp, sp, geo, F, C); });
  // 오른쪽 눈금 글자: 같은 칸의 값 꼬리표와 겹치는 것은 뺌 (꼬리표가 우선)
  g.fillStyle = mut; g.textAlign = "left"; g.textBaseline = "middle";
  this._ax.forEach(function(x){ var y0 = x.y - F * .6, y1 = x.y + F * .6;
    if (me._tg.some(function(t){ return t.k === x.k && y1 > t.y0 && y0 < t.y1; })) return; g.fillText(x.t, padL + plotW + 5, x.y); });
  // 칸 경계 손잡이 (끌어서 높이 조절)
  g.fillStyle = mut; g.globalAlpha = .45;
  for (k = 0; k < PG.length - 1; k++){ var yc = PG[k].y + PG[k].h + gap / 2; g.fillRect(padL + plotW / 2 - 14, yc - 2, 28, 1.5); g.fillRect(padL + plotW / 2 - 14, yc + 1, 28, 1.5); }
  if (!this.fitTo) g.fillRect(padL + plotW / 2 - 14, Hh - 3, 28, 2);
  g.globalAlpha = 1;
  // x 축 글
  g.fillStyle = mut; g.textAlign = "center"; var step = Math.max(1, Math.ceil(m / Math.max(2, Math.floor(plotW / (70 * fs)))));
  // (v0.9.13) 마지막 봉 날짜는 늘 오른쪽 끝에 (자료가 어디까지 왔는지 보이게) - 겹치는 보통 눈금은 뺌
  var xEnd = padL + plotW, xGap = 78 * fs;
  for (i = a; i < b; i += step){ if (b - 1 > a && X(i) > xEnd - xGap) break; g.fillText(D.xlab(i), X(i), Hh - bot / 2); }
  if (b - 1 > a){ g.textAlign = "right"; g.fillStyle = txt; g.fillText(D.xlab(b - 1), xEnd, Hh - bot / 2); g.fillStyle = mut; }
  // 보이는 봉 개수 (오른쪽 아래, 눈금 칸)
  g.textAlign = "right"; g.fillText(m < D.n ? m + " / " + D.n : m + L(" 봉"," bars"), W - 4, Hh - bot / 2);
  // 내 매매 표시 (◆ B / S)
  if (D.myTrades && show("my")) D.myTrades.forEach(function(t){ if (t.i < a || t.i >= b) return; var x = X(t.i), yy = Y(t.price);
    g.fillStyle = "#eab308"; g.strokeStyle = bg; g.lineWidth = 1; g.beginPath(); g.moveTo(x, yy - 7); g.lineTo(x + 7, yy); g.lineTo(x, yy + 7); g.lineTo(x - 7, yy); g.closePath(); g.fill(); g.stroke();
    g.fillStyle = "#111"; g.textAlign = "center"; g.font = "bold " + Math.round(F * .8) + "px Arial"; g.fillText(t.side === "BUY" ? "B" : "S", x, yy + 1); g.font = F + "px 'Malgun Gothic',Arial"; });
  // 덧그리기 (그리기 도구 등)
  if (this.opt.overlay){ g.save(); g.beginPath(); g.rect(padL, p0.y, plotW, p0.h); g.clip(); this.opt.overlay(g, geo, this); g.restore(); }
  this.geo = geo; this.drawItems(g, geo, F);
  // 십자선
  if (this.hover >= a && this.hover < b){ g.strokeStyle = txt; g.globalAlpha = .45; g.lineWidth = 1; g.setLineDash([3,3]);
    g.beginPath(); g.moveTo(X(this.hover), top); g.lineTo(X(this.hover), Hh - bot); g.stroke();
    if (this.my != null && this.my > p0.y && this.my < p0.y + p0.h){ g.beginPath(); g.moveTo(padL, this.my); g.lineTo(padL + plotW, this.my); g.stroke(); g.setLineDash([]); g.globalAlpha = 1;
      g.fillStyle = txt; g.fillRect(padL + plotW + 1, this.my - F * .65, padR - 2, F * 1.3); g.fillStyle = bg; g.textAlign = "left"; g.fillText(fmt(V(this.my)), padL + plotW + 5, this.my); }
    g.setLineDash([]); g.globalAlpha = 1; }
  // 끌어서 고른 구간
  if (this.sel){ var sx = Math.min(this.sel.x0, this.sel.x1), sw = Math.abs(this.sel.x1 - this.sel.x0);
    g.fillStyle = "rgba(" + css("--acc-rgb") + ",.15)"; g.fillRect(sx, top, sw, Hh - top - bot); g.strokeStyle = css("--acc"); g.strokeRect(sx + .5, top + .5, sw, Hh - top - bot); }
  // 높이 끌기 중: 칸 높이 표시
  if (this.rs){ g.fillStyle = css("--acc"); g.textAlign = "left";
    PG.forEach(function(p){ g.fillText(Math.round(p.h) + " px", padL + plotW / 2 + 20, p.y + p.h - F * .7); });
    if (this.rs.ed.kind === "total"){ g.font = "bold " + Math.round(F * 1.1) + "px 'Malgun Gothic',Arial"; g.textAlign = "center";
      g.fillText(L("차트 높이 ","Chart height ") + Math.round(Hh) + " px", padL + plotW / 2, Hh - bot - F * .8); g.font = F + "px 'Malgun Gothic',Arial"; } }
  this.geo = geo;
};
SChart.prototype.sub = function(g, sp, pn, geo, F, C){
  var me = this, D = this.D, I = this.I, a = geo.a, b = geo.b, X = geo.X, padL = geo.padL, plotW = geo.plotW, bw = geo.bw, mut = C.mut, txt = C.txt;
  var title = "", series = [], bars = null, refs = [], rng = null, zero = false, fmt = function(v){ return v.toFixed(0); }, close = true;
  if (sp.k === "vol"){ title = L("거래량","Volume"); bars = D.v; zero = true; fmt = kfmt;
    [[5,0],[10,1],[20,2]].forEach(function(q){ var arr = I["vma" + q[0]]; if (arr) series.push({arr:arr, color:MAC[q[0]], w:1.1, name:String(q[0]), vk:"vma" + q[0]}); });
    if (D.volLine) series.push({arr:D.volLine.arr, color:txt, w:1.1}); }
  else if (sp.k === "pane"){ var p = sp.p; title = p.title; zero = !!p.zero; if (p.fmt) fmt = p.fmt; refs = p.refs || [];
    series = p.lines.filter(function(s){ return typeof shown !== "function" || shown(s.key); }); if (p.range) rng = p.range;
    if (p.rebase){ var k0 = Math.max(0, a - 1);   // 누적 값을 화면에 보이는 첫날 앞 = 0 으로 다시 맞춤
      series = series.map(function(s){ var base = a > 0 ? (s.arr[k0] || 0) : 0, arr = [];
        for (var j = k0; j < Math.min(s.arr.length, b + 1); j++) arr[j] = s.arr[j] == null ? null : s.arr[j] - base;
        return {arr:arr, color:s.color, w:s.w, dash:s.dash, key:s.key}; }); }
    if (p.bars){ var bk = p.bars.filter(function(x){ return typeof shown !== "function" || shown(x.key); })[0]; if (bk){ bars = bk.arr; zero = true; } }
    close = !!p.key; }
  else if (sp.k === "rsi"){ title = "RSI"; rng = [0, 100]; refs = [30, 70];
    series = [{arr:I.rsi, color:"#e879f9", w:1.5, name:"14", vk:"rsi_l"}, {arr:I.rsis, color:"#f59e0b", w:1.2, dash:[4,2], name:L("신호 9","Signal 9"), vk:"rsi_s"}]; }
  else if (sp.k === "mfi"){ title = "MFI"; rng = [0, 100]; refs = [20, 80]; series = [{arr:I.mfi, color:"#f97316", w:1.5, name:"14", vk:"mfi_l"}]; }
  else if (sp.k === "stoch"){ title = L("스토캐스틱","Stochastic"); rng = [0, 100]; refs = [20, 80];
    series = [{arr:I.stoch.k, color:"#22c55e", w:1.5, name:"%K", vk:"stoch_k"}, {arr:I.stoch.d, color:"#f43f5e", w:1.2, dash:[4,3], name:"%D", vk:"stoch_d"}]; }
  else if (sp.k === "obv"){ title = "OBV"; fmt = kfmt; series = [{arr:I.obv, color:"#38bdf8", w:1.5}]; }
  else if (sp.k === "adx"){ title = "ADX"; refs = [20]; zero = true;
    series = [{arr:I.adx.a, color:"#facc15", w:1.6, name:"14", vk:"adx_l"}, {arr:I.adx.p, color:UPC, w:1.1, name:"+DI", vk:"adx_p"}, {arr:I.adx.m, color:DNC, w:1.1, name:"-DI", vk:"adx_m"}]; }
  else if (sp.k === "atr"){ title = "ATR %"; fmt = function(v){ return v.toFixed(2); }; series = [{arr:I.atr, color:"#2dd4bf", w:1.5, name:"14", vk:"atr_l"}]; }
  else if (sp.k === "cmf"){ title = "CMF"; zero = true; fmt = function(v){ return v.toFixed(2); }; series = [{arr:I.cmf, color:"#a3e635", w:1.5, name:"20", vk:"cmf_l"}]; }
  else if (sp.k === "macd"){ title = "MACD"; zero = true; bars = this.vis("macd_h") ? I.macd.h : null; fmt = function(v){ return Math.abs(v) >= 100 ? v.toFixed(0) : v.toFixed(2); };
    series = [{arr:I.macd.m, color:"#38bdf8", w:1.5, name:"12·26", vk:"macd_m"}, {arr:I.macd.s, color:"#f59e0b", w:1.2, name:L("신호 9","Signal 9"), vk:"macd_s"}]; }
  var ents = series.filter(function(s){ return s.name; }).map(function(s){ return {vk:s.vk, color:s.color, name:s.name}; });
  if (sp.k === "macd") ents.push({vk:"macd_h", color:"rgba(229,72,77,.8)", name:L("막대","Hist.")});
  var drawn = series.filter(function(s){ return !s.vk || me.vis(s.vk); });
  if (!rng){ var lo = Infinity, hi = -Infinity;
    drawn.concat(bars ? [{arr:bars}] : []).forEach(function(s){ for (var i = a; i < b; i++){ var v = s.arr[i]; if (v == null) continue; lo = Math.min(lo, v); hi = Math.max(hi, v); } });
    if (zero){ lo = Math.min(lo, 0); hi = Math.max(hi, 0); } if (!isFinite(lo)){ lo = 0; hi = 1; } if (hi === lo) hi = lo + 1;
    var pd = (hi - lo) * .1; rng = [lo - (zero && lo === 0 ? 0 : pd), hi + pd * 2.2]; }   // 위쪽 여유 = 범례 자리
  var Y = function(v){ return pn.y + pn.h - (v - rng[0]) / (rng[1] - rng[0]) * pn.h; };
  var g0 = C.line; g.strokeStyle = g0; g.lineWidth = 1; g.strokeRect(padL + .5, pn.y + .5, plotW, pn.h);
  g.fillStyle = mut; g.textAlign = "left";
  [rng[0], (rng[0] + rng[1]) / 2, rng[1]].forEach(function(v, k){ me._ax.push({k:pn.key, t:fmt(v), y:k === 0 ? pn.y + pn.h - F/2 : k === 2 ? pn.y + F/2 : Y(v)}); });
  g.save(); g.beginPath(); g.rect(padL, pn.y, plotW, pn.h); g.clip();
  g.strokeStyle = mut; g.setLineDash([3,3]); refs.concat(zero ? [0] : []).forEach(function(v){ g.beginPath(); g.moveTo(padL, Y(v)); g.lineTo(padL + plotW, Y(v)); g.stroke(); }); g.setLineDash([]);
  // RSI: 70 위 · 30 아래 칠하기
  if (sp.k === "rsi" && I.rsi && this.vis("rsi_l")){
    [[70, true, "rgba(229,72,77,.30)"], [30, false, "rgba(59,130,246,.30)"]].forEach(function(z){ var yl = Y(z[0]);
      g.save(); g.beginPath(); if (z[1]) g.rect(padL, pn.y, plotW, yl - pn.y); else g.rect(padL, yl, plotW, pn.y + pn.h - yl); g.clip();
      g.beginPath(); var st = -1, last = -1; for (var i = a; i < b; i++){ var v = I.rsi[i]; if (v == null) continue; if (st < 0){ g.moveTo(X(i), yl); st = i; } g.lineTo(X(i), Y(v)); last = i; }
      if (st >= 0){ g.lineTo(X(last), yl); g.closePath(); g.fillStyle = z[2]; g.fill(); } g.restore(); }); }
  if (bars) for (var i = a; i < b; i++){ var v = bars[i]; if (v == null) continue;
    var upc = sp.k === "vol" ? (D.c[i] >= D.o[i]) : v >= 0; g.fillStyle = upc ? "rgba(229,72,77,.7)" : "rgba(59,130,246,.7)";
    var y0 = Y(zero ? Math.max(0, rng[0]) : rng[0]), y1 = Y(v); g.fillRect(X(i) - bw * .36, Math.min(y0, y1), Math.max(1, bw * .72), Math.abs(y1 - y0)); }
  drawn.forEach(function(s){ g.strokeStyle = s.color; g.lineWidth = s.w || 1.4; g.setLineDash(s.dash || []); g.beginPath(); var pen = false;
    for (var i = Math.max(0, a - 1); i < Math.min(s.arr.length, b + 1); i++){ var v = s.arr[i]; if (v == null){ pen = false; continue; } if (pen) g.lineTo(X(i), Y(v)); else { g.moveTo(X(i), Y(v)); pen = true; } }
    g.stroke(); g.setLineDash([]); });
  // RSI 가 신호선을 위로 넘으면 ▲ (아래), 아래로 넘으면 ▼ (위)
  if (sp.k === "rsi" && I.rsi && I.rsis && this.vis("rsi_l") && this.vis("rsi_s") && bw >= 2.5){ var R = I.rsi, S = I.rsis, sz = Math.max(3, Math.min(5, bw * .4));
    for (i = Math.max(a, 1); i < b; i++){ if (R[i] == null || S[i] == null || R[i-1] == null || S[i-1] == null) continue;
      var cu = R[i-1] <= S[i-1] && R[i] > S[i], cd = R[i-1] >= S[i-1] && R[i] < S[i]; if (!cu && !cd) continue;
      var xx = X(i), yy = Y(R[i]) + (cu ? 6 : -6); g.fillStyle = cu ? UPC : DNC; g.beginPath();
      if (cu){ g.moveTo(xx, yy); g.lineTo(xx - sz, yy + sz * 1.6); g.lineTo(xx + sz, yy + sz * 1.6); } else { g.moveTo(xx, yy); g.lineTo(xx - sz, yy - sz * 1.6); g.lineTo(xx + sz, yy - sz * 1.6); }
      g.closePath(); g.fill(); } }
  var l2 = sp.k === "pane" && sp.p.line2;   // 다른 눈금의 선 (예: 외국인 보유 비율 %), 눈금은 칸 왼쪽 안
  if (l2){ var lo2 = Infinity, hi2 = -Infinity; for (var i2 = a; i2 < b; i2++){ var v2 = l2.arr[i2]; if (v2 == null) continue; lo2 = Math.min(lo2, v2); hi2 = Math.max(hi2, v2); }
    if (isFinite(lo2)){ if (hi2 === lo2){ hi2 += .5; lo2 -= .5; } var pd2 = (hi2 - lo2) * .1, r2 = [lo2 - pd2, hi2 + pd2 * 3], Y2 = function(v){ return pn.y + pn.h - (v - r2[0]) / (r2[1] - r2[0]) * pn.h; };
      g.strokeStyle = l2.color; g.lineWidth = l2.w || 1.4; g.setLineDash(l2.dash || []); g.beginPath(); var pen2 = false;
      for (i2 = Math.max(0, a - 1); i2 < Math.min(l2.arr.length, b + 1); i2++){ v2 = l2.arr[i2]; if (v2 == null){ pen2 = false; continue; } if (pen2) g.lineTo(X(i2), Y2(v2)); else { g.moveTo(X(i2), Y2(v2)); pen2 = true; } }
      g.stroke(); g.setLineDash([]); g.fillStyle = l2.color; g.textAlign = "left";
      g.fillText(l2.fmt(hi2), padL + 4, Math.max(pn.y + F * 2.3, Y2(hi2))); g.fillText(l2.fmt(lo2), padL + 4, Math.min(pn.y + pn.h - F * .6, Y2(lo2))); } }
  g.restore();
  // 지금 값 꼬리표 (보이는 마지막 봉)
  function lastOf(arr){ for (var i = b - 1; i >= a; i--) if (arr[i] != null) return i; return -1; }
  if (bars && (sp.k === "vol" || sp.k === "pane")){ var ib = lastOf(bars); if (ib >= 0){ var bc = sp.k === "vol" ? (D.c[ib] >= D.o[ib]) : bars[ib] >= 0; me.tag(g, geo, pn, Y(bars[ib]), fmt(bars[ib]), bc ? UPC : DNC, F); } }
  drawn.forEach(function(s){ if (!s.color || s.color.indexOf("#") !== 0) return; var j = lastOf(s.arr); if (j >= 0) me.tag(g, geo, pn, Y(s.arr[j]), fmt(s.arr[j]), s.color, F); });
  // 범례 (왼쪽 위) · ☰ ×
  this.legend(g, padL + 3, pn.y + 3, title, ents, F, C, padL + plotW - F * 3.6);
  if (l2){ g.fillStyle = l2.color; g.textAlign = "right"; g.fillText(l2.label, padL + plotW - F * 3.8, pn.y + F * 1.2); }
  this.pbtn(g, geo, pn, F, C, sp, close);
};

// ------------------------------------------------------------ 칸 높이 끌기
// 칸 경계 (위 칸 아래 끝 ~ 아래 칸 위 끝 사이 틈) 또는 맨 아래 날짜 띠
SChart.prototype.edgeAt = function(p, tol){ var PG = this.pg, G = this.geo; if (!PG || !G) return null;
  if (p.x < G.padL - 4 || p.x > G.W) return null;
  for (var i = 0; i < PG.length - 1; i++){ var yc = PG[i].y + PG[i].h + this.gap / 2; if (Math.abs(p.y - yc) <= tol) return {kind:"split", i:i}; }
  if (!this.fitTo && p.y >= G.H - this.bot + 3 && p.y <= G.H + 2 && p.x <= G.padL + G.plotW) return {kind:"total"};
  return null; };
SChart.prototype.hitAt = function(p, tol){ tol = tol || 0;
  for (var k = this.hits.length - 1; k >= 0; k--){ var h = this.hits[k]; if (p.x >= h.x - tol && p.x <= h.x + h.w + tol && p.y >= h.y - tol && p.y <= h.y + h.h + tol) return h; } return null; };
SChart.prototype.rsStart = function(ed, y){ this.rs = {ed:ed, y0:y, hs:this.pg.map(function(p){ return p.h; })}; this.sel = null; this.pan = null;
  if (this.tip) this.tip.style.display = "none"; this.hover = -1; this.my = null; };
SChart.prototype.rsMove = function(y){ var rs = this.rs, PG = this.pg, me = this; if (!rs || !PG) return; var dy = y + (rs.extra || 0) - rs.y0, f = this.fitF || 1;
  function mn(p){ return p.k === "main" ? MINH.main : MINH.sub; }
  if (rs.ed.kind === "split"){ var i = rs.ed.i, A = PG[i], B = PG[i + 1]; if (!A || !B) return;
    dy = Math.max(mn(A) - rs.hs[i], Math.min(rs.hs[i + 1] - mn(B), dy));
    this.ph[A.key] = Math.round((rs.hs[i] + dy) / f); this.ph[B.key] = Math.round((rs.hs[i + 1] - dy) / f); }
  else { var tot = rs.hs.reduce(function(s, h){ return s + h; }, 0), r = Math.max(.35, (tot + dy) / tot);   // (v0.9.13) 위 한도 4 배 없앰 - [＋] 단추와 같게
    PG.forEach(function(p, k){ me.ph[p.key] = Math.max(mn(p), Math.round(rs.hs[k] * r / f)); }); }
  this.draw(); };
SChart.prototype.rsEnd = function(){ if (!this.rs) return false; this.rsAuto(null); this.rs = null; this.savePH(); this.draw(); return true; };
// (v0.9.13) 아래 날짜 띠를 끄는 손가락 · 마우스가 화면 아래 끝 (56 px) 에 닿으면 화면을 내리며 계속 키운다
//   (전에는 손가락이 화면 끝에 닿으면 더 못 끌고, 커진 차트의 날짜 띠가 화면 밖으로 나가 다시 잡을 수 없었음)
function scrollBox(el){ for (var p = el.parentElement; p && p !== document.body; p = p.parentElement){ var s = getComputedStyle(p).overflowY;
  if ((s === "auto" || s === "scroll") && p.scrollHeight > p.clientHeight + 2) return p; } return document.scrollingElement || document.documentElement; }
SChart.prototype.rsAuto = function(clientY){ var me = this;
  if (clientY == null || !this.rs || this.rs.ed.kind !== "total"){ if (this._ra){ clearInterval(this._ra.t); this._ra = null; } return; }
  var vb = window.innerHeight, sb = scrollBox(this.cv); if (sb !== document.scrollingElement && sb !== document.documentElement) vb = Math.min(vb, sb.getBoundingClientRect().bottom);
  var over = clientY - (vb - 56);
  if (over <= 0){ if (this._ra){ clearInterval(this._ra.t); this._ra = null; } return; }
  if (!this._ra) this._ra = {t:setInterval(function(){ var R = me._ra; if (!R || !me.rs){ return; }
    var sp = Math.min(18, 4 + R.over * .3), s0 = sb.scrollTop; sb.scrollTop = s0 + sp;
    if (sb.scrollTop === s0) me.rs.extra = (me.rs.extra || 0) + sp;   // 더 내릴 화면이 없으면 (맨 아래) 끈 거리만큼 그대로 키운다
    me.rsMove(R.cy - me.cv.getBoundingClientRect().top); }, 30)};
  this._ra.over = over; this._ra.cy = clientY; };
SChart.prototype.rsReset = function(ed){ if (ed.kind === "split" && this.pg[ed.i + 1]) this.resetH([this.pg[ed.i].key, this.pg[ed.i + 1].key]); else this.resetH(); };

// ------------------------------------------------------------ 마우스: 끌기 확대 · 휠 · 가운데 버튼 · 오른쪽 끌기 이동 · 칸 경계 끌기 · 범례 누르기
SChart.prototype.bind = function(){
  var me = this, cv = this.cv;
  function pos(e){ var r = cv.getBoundingClientRect(); return {x:e.clientX - r.left, y:e.clientY - r.top}; }
  cv.addEventListener("contextmenu", function(e){ e.preventDefault(); });
  cv.addEventListener("mousedown", function(e){
    if (!me.geo) return; var p = pos(e);
    if (e.button === 1){ e.preventDefault(); me.full(); return; }
    if (e.button === 0){ var ed = me.edgeAt(p, 5); if (ed){ e.preventDefault(); me.rsStart(ed, p.y); me.draw(); return; }
      var h = me.hitAt(p); if (h){ me.hitDown = h.id; return; } }
    if (e.button === 0 && !e.shiftKey && me.drDown(p, e)) return;   // 그리기 도구 · 그림 고르기
    if (me.opt.onDown && e.button === 0 && !e.shiftKey && me.opt.onDown(e, p, me)) return;   // 그리기 도구가 가져감
    if (e.button === 2 || (e.button === 0 && e.shiftKey)){ me.pan = {x:p.x, a:me.a, b:me.b}; cv.style.cursor = "grabbing"; return; }
    if (e.button === 0) me.sel = {x0:p.x, x1:p.x};
  });
  // 범례 · ☰ · × 는 누른 자리에서 뗐을 때 실행 (문서 클릭으로 펼침 칸이 바로 닫히지 않게 전파를 멈춤)
  cv.addEventListener("click", function(e){ var id = me.hitDown; me.hitDown = null; if (!id) return; var h = me.hitAt(pos(e), 3);
    if (h && h.id === id){ e.stopPropagation(); h.fn(); } });
  window.addEventListener("mousemove", function(e){
    if (!me.geo) return; var p = pos(e), G = me.geo;
    if (me.rs){ me.rsAuto(e.clientY); if (!me._ra) me.rsMove(p.y); return; }
    if (me.drMove(p)) return;
    if (me.opt.onDrag && me.opt.onDrag(e, p, me)) return;
    if (me.pan){ var di = Math.round((me.pan.x - p.x) / G.bw), w = me.pan.b - me.pan.a, a = Math.max(0, Math.min(me.D.n - w, me.pan.a + di)); if (a !== me.a){ me.a = a; me.b = a + w; me.draw(); } return; }
    if (me.sel){ me.sel.x1 = Math.max(G.padL, Math.min(G.padL + G.plotW, p.x)); me.draw(); return; }
  });
  window.addEventListener("mouseup", function(e){
    if (me.rsEnd()) return;
    if (me.drUp()) return;
    if (me.opt.onUp && me.opt.onUp(e, me)) return;
    if (me.pan){ me.pan = null; cv.style.cursor = ""; return; }
    if (!me.sel) return; var s = me.sel; me.sel = null; var G = me.geo;
    if (Math.abs(s.x1 - s.x0) > 6){ var i0 = G.I(Math.min(s.x0, s.x1)), i1 = G.I(Math.max(s.x0, s.x1)) + 1; me.setView(Math.max(G.a, i0), Math.min(G.b, i1)); }
    else { me.draw(); if (me.opt.onClick && me.hover >= 0) me.opt.onClick(me.hover); }
  });
  cv.addEventListener("dblclick", function(e){
    var p = pos(e), ed = me.geo && me.edgeAt(p, 5); if (ed){ me.rsReset(ed); return; }
    if (me.hitAt(p, 3)) return;
    if (me.geo && me.opt.store){ var h = me.hit(p), it = h && me.dr.items[h.k];
      if (it && (it.type === "callout" || it.type === "memo")){ me.edit(it, false); return; } if (h) return; }
    me.full(); });
  document.addEventListener("keydown", function(e){
    if ((e.key === "Delete" || e.key === "Backspace") && me.dr.sel >= 0 && cv.offsetParent && !/INPUT|TEXTAREA|SELECT/.test(e.target.tagName || "")){ e.preventDefault(); me.drDelete(); }
    if (e.key === "Escape" && me.dr.tool && me.drSync){ me.dr.tool = null; me.drSync(); } });
  cv.addEventListener("wheel", function(e){
    if (!me.geo) return; e.preventDefault(); var p = pos(e), G = me.geo, w = G.b - G.a, c = Math.max(G.a, Math.min(G.b - 1, G.I(p.x)));
    var f = e.deltaY > 0 ? 1.2 : 1 / 1.2, nw = Math.max(8, Math.min(me.D.n, Math.round(w * f))); if (nw === w) nw = w + (f > 1 ? 1 : -1);
    var r = (c - G.a) / w; me.setView(c - r * nw, c - r * nw + nw);
  }, {passive:false});
  cv.addEventListener("mousemove", function(e){
    if (!me.geo || me.pan || me.rs) return; var p = pos(e), G = me.geo, i = G.I(p.x);
    var ed = !me.sel && me.edgeAt(p, 5), h = !ed && !me.sel && me.hitAt(p);
    cv.style.cursor = ed ? (ed.kind === "split" ? "row-resize" : "ns-resize") : h ? "pointer" : (me.dr.tool ? "crosshair" : "");
    if (ed || h){ me.hideTip(); return; }
    if (p.x < G.padL || p.x > G.padL + G.plotW || i < G.a || i >= G.b){ me.hideTip(); return; }
    me.hover = i; me.my = p.y; me.draw(); me.showTip(i, p);
  });
  cv.addEventListener("mouseleave", function(){ me.hideTip(); });
  // 손가락 (휴대폰): 한 손가락 옆으로 = 말풍선 · 두 손가락 = 확대 · 축소 · 이동 · 두 번 톡 = 전체 (위아래는 화면 스크롤)
  //   칸 경계 · 아래 날짜 띠를 누르고 위아래로 끌기 = 칸 높이, 경계를 두 번 톡 = 기본 높이. 범례 · ☰ · × 를 톡 = 그 동작
  var T = null, lastTap = 0, lastEdge = {t:0, k:""};
  function tpos(t){ var r = cv.getBoundingClientRect(); return {x:t.clientX - r.left, y:t.clientY - r.top}; }
  function tipAt(p){ var G = me.geo, i = G.I(p.x);
    if (p.x < G.padL || p.x > G.padL + G.plotW || i < G.a || i >= G.b){ me.hideTip(); return; }
    me.hover = i; me.my = p.y; me.draw(); me.showTip(i, p); }
  cv.addEventListener("touchstart", function(e){
    if (!me.geo) return;
    if (e.touches.length === 2){ if (T && T.rs) return; var p0 = tpos(e.touches[0]), p1 = tpos(e.touches[1]);
      T = {two:true, d:Math.abs(p1.x - p0.x) || 1, cx:(p0.x + p1.x) / 2, a:me.a, b:me.b}; me.hideTip(); e.preventDefault(); return; }
    var pt = tpos(e.touches[0]), now = Date.now(), ed = me.edgeAt(pt, 14);
    if (ed){ e.preventDefault(); var ek = ed.kind + (ed.i || 0);
      if (now - lastEdge.t < 380 && lastEdge.k === ek){ me.rsReset(ed); lastEdge = {t:0, k:""}; T = null; return; }
      lastEdge = {t:now, k:ek}; me.rsStart(ed, pt.y); me.draw(); T = {rs:true}; return; }
    var h = me.hitAt(pt, 6); if (h){ e.preventDefault(); T = {hit:h.id}; return; }
    if (now - lastTap < 300){ me.full(); lastTap = 0; T = null; e.preventDefault(); return; } lastTap = now;
    T = {two:false, x0:pt.x, y0:pt.y, dir:null};   // 방향은 처음 움직임으로 정함 (옆 = 말풍선, 위아래 = 화면 스크롤)
  }, {passive:false});
  cv.addEventListener("touchmove", function(e){
    if (!T || !me.geo) return; var G = me.geo;
    if (T.rs){ e.preventDefault(); me.rsAuto(e.touches[0].clientY); if (!me._ra) me.rsMove(tpos(e.touches[0]).y); return; }
    if (T.hit){ e.preventDefault(); return; }
    if (T.two && e.touches.length === 2){ e.preventDefault();
      var p0 = tpos(e.touches[0]), p1 = tpos(e.touches[1]), d = Math.abs(p1.x - p0.x) || 1, cx = (p0.x + p1.x) / 2;
      var w = T.b - T.a, nw = Math.max(8, Math.min(me.D.n, Math.round(w * T.d / d)));
      var c = T.a + (T.cx - G.padL) / G.plotW * w, r = (T.cx - G.padL) / G.plotW;
      var a = Math.round(c - r * nw - (cx - T.cx) / G.plotW * nw); a = Math.max(0, Math.min(me.D.n - nw, a));
      if (a !== me.a || a + nw !== me.b){ me.a = a; me.b = a + nw; me.draw(); } return; }
    if (!T.two && e.touches.length === 1){ var p = tpos(e.touches[0]);
      if (!T.dir){ var dx = Math.abs(p.x - T.x0), dy = Math.abs(p.y - T.y0); if (dx < 6 && dy < 6) return; T.dir = dx > dy ? "h" : "v"; if (T.dir === "v") me.hideTip(); }
      if (T.dir === "h"){ e.preventDefault(); tipAt(p); } }
  }, {passive:false});
  cv.addEventListener("touchend", function(e){
    if (T && T.rs){ if (e.touches.length === 0){ me.rsEnd(); T = null; } e.preventDefault(); return; }
    if (T && T.hit){ var id = T.hit; T = null; e.preventDefault(); var h = me.hits.filter(function(x){ return x.id === id; })[0]; if (h) h.fn(); return; }
    if (e.touches.length === 0){ if (T && !T.two && !T.dir && me.geo) tipAt({x:T.x0, y:T.y0}); T = null; } });   // 톡 = 그 날 말풍선
  cv.addEventListener("touchcancel", function(){ if (T && T.rs) me.rsEnd(); T = null; });
};
SChart.prototype.hideTip = function(){ if (this.tip) this.tip.style.display = "none"; if (this.hover !== -1 || this.my != null){ this.hover = -1; this.my = null; this.draw(); } };
SChart.prototype.showTip = function(i, p){
  if (!this.tip || !this.opt.tip || this.sel) return; var I = this.I, h = this.opt.tip(i), ex = [];
  var f1 = function(x){ return x == null ? "-" : x.toFixed(1); };
  if (I.rsi) ex.push("RSI <b>" + f1(I.rsi[i]) + "</b>" + (I.rsis ? " / " + L("신호 ","sig ") + f1(I.rsis[i]) : ""));
  if (I.macd) ex.push("MACD <b>" + (I.macd.m[i] == null ? "-" : I.macd.m[i].toFixed(2)) + "</b>");
  if (I.stoch) ex.push("%K <b>" + f1(I.stoch.k[i]) + "</b>");
  if (I.mfi && !this.D.mfi) ex.push("MFI <b>" + f1(I.mfi[i]) + "</b>");
  if (I.adx) ex.push("ADX <b>" + f1(I.adx.a[i]) + "</b> (+DI " + f1(I.adx.p[i]) + " / -DI " + f1(I.adx.m[i]) + ")");
  if (I.atr) ex.push("ATR <b>" + (I.atr[i] == null ? "-" : I.atr[i].toFixed(2) + "%") + "</b>");
  if (I.cmf) ex.push("CMF <b>" + (I.cmf[i] == null ? "-" : I.cmf[i].toFixed(2)) + "</b>");
  if (ex.length) h += "<br>" + ex.join(" · ");
  var t = this.tip; t.innerHTML = h; t.style.display = "block";
  var tx = p.x + 16; if (tx + t.offsetWidth > this.geo.W - 6) tx = p.x - t.offsetWidth - 16; t.style.left = Math.max(4, tx) + "px"; t.style.top = "12px";
};
window.SChart = SChart;
})();
