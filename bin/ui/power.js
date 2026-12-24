/* StockFlowMonitor v0.9.17 - 전투력 상황판 (화면 쪽). 능력치 계산은 sfm_power.py · power.rs, 여기서는 비중을 곱해 합치고 그린다.
 * index.html 의 공용 함수 (L · N · U · esc · call · select · setView · lsGet · lsSet) 를 쓴다. 3D 는 라이브러리 없이 캔버스에 투영. */
(function(){
"use strict";
function $(i){ return document.getElementById("pw_" + i); }
function sg(x, d){ return (x > 0 ? "+" : x < 0 ? "−" : "") + Math.abs(x).toLocaleString("en-US", {minimumFractionDigits:d == null ? 1 : d, maximumFractionDigits:d == null ? 1 : d}); }
function pc(x, d){ return x == null ? "-" : sg(x * 100, d) + "%"; }
function css(n){ return getComputedStyle(document.documentElement).getPropertyValue(n).trim(); }
function lin(x, a, b){ return Math.max(0, Math.min(100, (x - a) / (b - a) * 100)); }
var TEST = {top:-4.97, bottom:-2.84, all:-3.07, n:149, days:62, from:"2026-08-26", to:"2026-11-25"};   // 2026-12-25 에 한 번 계산한 값 (상위 · 하위 20 % 의 20 거래일 뒤 수익률)
var SECT = [
  ["반도체", "Semiconductors"],
  ["IT · 통신", "IT · Telecom"],
  ["전력 · 배터리", "Power · Battery"],
  ["자동차", "Autos"],
  ["조선 · 기계 · 방산", "Ships · Machinery · Defence"],
  ["금융", "Financials"],
  ["바이오 · 의료", "Biotech · Health"],
  ["소재 · 에너지", "Materials · Energy"],
  ["소비", "Consumer"],
  ["인터넷 · 게임 · 미디어", "Internet · Games · Media"],
  ["건설 · 운송 · 지주", "Construction · Transport · Holdings"]];
var SGRP = [
  ["반도체와반도체장비"],
  ["전자장비와기기", "IT서비스", "통신장비", "전자제품", "소프트웨어", "무선통신서비스", "다각화된통신서비스"],
  ["전기제품", "전기장비", "전기유틸리티", "에너지장비및서비스"],
  ["자동차", "자동차부품"],
  ["조선", "기계", "우주항공과국방"],
  ["은행", "증권", "손해보험", "생명보험", "카드"],
  ["제약", "생물공학", "건강관리장비와용품", "생명과학도구및서비스"],
  ["석유와가스", "화학", "철강", "비철금속"],
  ["식품", "화장품", "담배", "가정용기기와용품", "인터넷과카탈로그소매"],
  ["양방향미디어와서비스", "게임엔터테인먼트", "방송과엔터테인먼트"],
  []];   // 네이버 업종 이름 → 위 묶음 차례, 없으면 마지막 묶음

// ------------------------------------------------------------ 능력치 · 전투력
var STAT = [["추세","Trend"],["수급","Flow"],["거래 힘","Energy"],["재무","Quality"],["가치","Value"],["안정","Stability"]];
var PRE = {short:[30,35,25,0,0,10], bal:[20,25,15,15,10,15], long:[10,10,0,35,30,15]}, WK = "bal";
function power(st, w){ var a = 0, t = 0; w = w || PRE[WK]; st.forEach(function(v, i){ if (v != null && w[i]){ a += v * w[i]; t += w[i]; } }); return t ? a / t * 100 : 0; }
function grade(p){ return p >= 8000 ? 0 : p >= 6500 ? 1 : p >= 5000 ? 2 : p >= 3500 ? 3 : 4; }
function gtag(p){ var g = grade(p); return '<span class="gr g' + g + '">' + "SABCD"[g] + '</span>'; }
var S = [], BY = {}, MK = null, FAV = [], HOLD = [];
function calc(){ S.forEach(function(s){ s.p = power(s.st); s.hp = s.h.map(function(d){ return power([d[0], d[1], d[2], s.st[3], s.st[4], d[3]]); }); var n = s.hp.length - 1; s.d1 = s.hp[n] - s.hp[Math.max(0, n - 1)]; s.d5 = s.hp[n] - s.hp[Math.max(0, n - 5)]; });
  S.slice().sort(function(a, b){ return b.p - a.p; }).forEach(function(s, i){ s.rk = i + 1; }); }
function why(s, i){ var r = s.r;
  if (i === 0) return L("20일선 대비 " + pc(r.d20) + " · 20일선은 60일선 대비 " + pc(r.m2060) + (r.pos60 == null ? "" : " · 60일 가격 범위의 " + Math.round(r.pos60 * 100) + "% 높이"), "vs MA20 " + pc(r.d20) + " · MA20 vs MA60 " + pc(r.m2060) + (r.pos60 == null ? "" : " · at " + Math.round(r.pos60 * 100) + "% of the 60-day range"));
  if (i === 1) return L("외국인 · 기관 20일 순매수가 거래대금의 " + pc(r.r20) + " · 5일 " + pc(r.r5) + (r.gap == null ? "" : " · 외인평단 대비 " + pc(r.gap)), "Foreign + inst. net buying " + pc(r.r20) + " of 20-day turnover · 5-day " + pc(r.r5) + (r.gap == null ? "" : " · vs foreign avg cost " + pc(r.gap)));
  if (i === 2) return L("자금 유입(CMF) " + (r.cmf == null ? "-" : sg(r.cmf, 2)) + " · MFI " + (r.mfi == null ? "-" : Math.round(r.mfi)) + (r.us == null ? "" : " · 오른 날 거래량 " + Math.round(r.us * 100) + "%"), "CMF " + (r.cmf == null ? "-" : sg(r.cmf, 2)) + " · MFI " + (r.mfi == null ? "-" : Math.round(r.mfi)) + (r.us == null ? "" : " · up-day volume " + Math.round(r.us * 100) + "%"));
  if (i === 3) return [r.roe != null && "ROE " + r.roe.toFixed(1) + "%", r.opm != null && L("영업이익률 ", "Op. margin ") + r.opm.toFixed(1) + "%", r.debt != null && L("부채비율 ", "Debt ratio ") + Math.round(r.debt) + "%", r.g != null && (r.gt ? L("분기 영업이익 ", "Quarterly op. profit: ") + {up:L("흑자 전환","turned positive"), loss:L("적자 지속","still a loss"), down:L("적자 전환","turned negative")}[r.gt] : r.g >= 1 ? L("분기 영업이익이 1년 전의 " + (r.g + 1).toFixed(1) + "배", "Quarterly op. profit " + (r.g + 1).toFixed(1) + "x a year ago") : L("분기 영업이익 1년 전 대비 ", "Quarterly op. profit y/y ") + pc(r.g, 0))].filter(Boolean).join(" · ") || L("재무 자료 없음", "No data");
  if (i === 4) return [r.loss ? L("적자", "Loss-making") : r.per != null && "PER " + r.per.toFixed(1) + L("배", "x"), r.pbr != null && "PBR " + r.pbr.toFixed(1) + L("배", "x"), r.up != null && L("목표가까지 ", "To target ") + pc(r.up, 0), r.div != null && L("배당 ", "Dividend ") + r.div.toFixed(1) + "%"].filter(Boolean).join(" · ") || L("자료 없음", "No data");
  return L("변동성(1년 환산) " + Math.round(r.vol * 100) + "% · 60일 최고가 대비 " + pc(r.dd), "Volatility (annual) " + Math.round(r.vol * 100) + "% · vs 60-day high " + pc(r.dd)); }
function avg(xs, f, w){ var a = 0, t = 0; xs.forEach(function(x){ var k = w ? w(x) : 1; a += f(x) * k; t += k; }); return t ? a / t : 0; }

// ------------------------------------------------------------ 위 계기판
function mkt(m){ var x = MK[m], cl = x.daily.map(function(d){ return d.close; }), ma = avg(cl, function(c){ return c; }), f5 = x.daily.slice(0, 5), fi = 0, ab = 0;
  f5.forEach(function(d){ fi += d.f + d.i; }); ["f","i","p"].forEach(function(k){ ab += Math.abs(f5.reduce(function(a, d){ return a + d[k]; }, 0)); });
  var us = S.filter(function(s){ return s.m === m; });
  var ud = x.updown.rise + x.updown.fall, v = [ma && cl[0] ? lin(cl[0] / ma - 1, -.06, .06) : null, ud ? lin(x.updown.rise / ud, .2, .8) : null, ab ? lin(fi / ab, -.5, .5) : null, us.length ? avg(us, function(s){ return s.p; }) / 100 : null];
  return {p: avg(v.filter(function(a){ return a != null; }), function(a){ return a; }) * 100, v: v, x: x}; }
function tile(nm, sub, p, body){ return '<div class="card ptile"><div class="nm"><b>' + nm + '</b><span>' + sub + '</span></div><div class="big">' + N(p) + gtag(p) + '</div>' + body + '</div>'; }
function mini(rows){ return '<div class="pmini">' + rows.map(function(r){ return '<span>' + r[0] + '</span><span class="pbar"><i style="width:' + (r[1] || 0) + '%"></i></span><span>' + (r[2] != null ? r[2] : r[1] == null ? "-" : Math.round(r[1])) + '</span>'; }).join("") + '</div>'; }
function dlt(x){ return '<span class="note">' + L("전날보다 ", "vs previous day ") + '<b class="' + U(Math.round(x)) + '">' + (Math.round(x) ? sg(x, 0) : "0") + '</b></span>'; }
function secs(){ return SECT.map(function(n, i){ return i; }).filter(function(i){ return S.some(function(s){ return s.s === i; }); }).map(function(i){ return SECT[i].concat(i); }).map(function(n){ var i = n[2], xs = S.filter(function(s){ return s.s === i; }); return {i:i, n:L(n[0], n[1]), xs:xs, p:avg(xs, function(s){ return s.p; }), d1:avg(xs, function(s){ return s.d1; }), pct:avg(xs, function(s){ return s.pct; }, function(s){ return s.cap; })}; }).sort(function(a, b){ return b.p - a.p; }); }
function drawTiles(){
  var h = ["KOSPI","KOSDAQ"].map(function(m){ var k = mkt(m), q = k.x.index; return tile(m === "KOSPI" ? L("코스피","KOSPI") : L("코스닥","KOSDAQ"), N(q.price) + ' <b class="' + U(q.ratio) + '">' + sg(q.ratio, 2) + '%</b>', k.p,
    mini([[L("지수 추세","Trend"), k.v[0]], [L("오른 종목","Breadth"), k.v[1]], [L("큰손 수급","Flow"), k.v[2]], [L("대표 종목","Leaders"), k.v[3]]])); });
  var sc = secs(), b = sc[0], z = sc[sc.length - 1];
  h.push(tile(L("가장 강한 업종","Strongest sector"), esc(b.n), b.p, dlt(b.d1) + mini([[esc(b.n), b.p / 100, N(b.p)], [esc(sc[1].n), sc[1].p / 100, N(sc[1].p)], [L("최하위 ","Last: ") + esc(z.n), z.p / 100, N(z.p)]])));
  var none = function(nm, t){ return '<div class="card ptile"><div class="nm"><b>' + nm + '</b></div><div class="note" style="margin-top:6px">' + t + '</div></div>'; };
  var fv = FAV.map(function(c){ return BY[c]; }).filter(Boolean);
  h.push(fv.length ? tile(L("관심 종목","Watchlist"), L("국내 " + fv.length + "종목 평균", fv.length + " KR stocks, mean"), avg(fv, function(s){ return s.p; }), dlt(avg(fv, function(s){ return s.d1; })) + mini(fv.slice().sort(function(a, b){ return b.p - a.p; }).slice(0, 3).map(function(s){ return [esc(s.n), s.p / 100, N(s.p)]; })))
    : none(L("관심 종목","Watchlist"), L("점수를 매긴 국내 관심 종목이 없습니다.","No scored KR stocks in the watchlist.")));
  var hd = HOLD.filter(function(x){ return BY[x.c]; }), wt = function(x){ return x.v; }, cost = 0, val = 0; hd.forEach(function(x){ cost += x.cost; val += x.v; });
  h.push(hd.length ? tile(L("내 계좌","My account"), L("국내 보유 " + hd.length + "종목", hd.length + " KR holdings") + (cost ? ' <b class="' + U(val - cost) + '">' + sg((val / cost - 1) * 100, 1) + '%</b>' : ""), avg(hd, function(x){ return BY[x.c].p; }, wt), dlt(avg(hd, function(x){ return BY[x.c].d1; }, wt)) + mini(hd.slice().sort(function(a, b){ return b.v - a.v; }).slice(0, 3).map(function(x){ var s = BY[x.c]; return [esc(s.n), s.p / 100, N(s.p)]; })))
    : none(L("내 계좌","My account"), L("국내 보유 종목이 없습니다. [내 계좌] 에 매매를 기록하면 여기에 합쳐 보입니다.","No KR holdings. Record trades in [My account] to see them here.")));
  $("tiles").innerHTML = h.join(""); }

// ------------------------------------------------------------ 3D 전장 (라이브러리 없이 캔버스에 투영)
var HOPT = [["p","전투력","Battle power"],["1","수급","Flow"],["0","추세","Trend"],["3","재무","Quality"],["4","가치","Value"]], COPT = [["pct","등락률","Day change"],["d5","전투력 5일 변화","5-day power change"],["p","전투력 등급","Power level"]];
var F = {h:"p", c:"pct", sel:null, vs:null, pick:false, hov:null, spin:false}, cv = null, g = null, W = 0, H = 0, DPR = 1;
var CAM = {a:-.5, p:.74, d:50, x:0, z:0}, HOMECAM = null, HIT = [], CELL = [], SPOT = [], TGT = [], T0 = 0, RAF = 0, PTS = {}, MOVED = 0, calm = matchMedia("(prefers-reduced-motion: reduce)").matches;
var S3 = Math.sqrt(3), HMAX = 7.5, FL = 3.2;
function hx(q, r){ return [S3 * (q + r / 2), 1.5 * r]; }
function layout(asp){   // 업종마다 한 덩어리: 가까운 빈 칸부터 채우고 다른 업종과 한 칸 띄움
  var off = [], R = 9, q, r; for (q = -R; q <= R; q++) for (r = -R; r <= R; r++){ var p = hx(q, r); off.push([q, r, Math.hypot(p[0], p[1]) + Math.atan2(p[1], p[0]) * 1e-4]); } off.sort(function(a, b){ return a[2] - b[2]; });
  var ctr = []; for (q = -34; q <= 34; q++) for (r = -26; r <= 26; r++){ var c = hx(q, r); ctr.push([q, r, Math.hypot(c[0] / asp, c[1])]); } ctr.sort(function(a, b){ return a[2] - b[2]; });
  var block = {}, NB = [[1,0],[-1,0],[0,1],[0,-1],[1,-1],[-1,1]]; CELL = []; SPOT = [];
  var gs = SECT.map(function(n, i){ return S.filter(function(s){ return s.s === i; }).sort(function(a, b){ return b.cap - a.cap; }); }).map(function(xs, i){ return {i:i, xs:xs}; }).filter(function(G){ return G.xs.length; }).sort(function(a, b){ return b.xs.length - a.xs.length; });
  gs.forEach(function(G){ var n = G.xs.length, at = ctr.find(function(c){ for (var k = 0; k < n; k++) if (block[(c[0] + off[k][0]) + "," + (c[1] + off[k][1])]) return false; return true; }), used = [], sx = 0, sz = 0, mz = -1e9;
    G.xs.forEach(function(s, k){ var q = at[0] + off[k][0], r = at[1] + off[k][1], p = hx(q, r); s.x = p[0]; s.z = p[1]; used.push([q, r]); CELL.push({x:p[0], z:p[1], s:G.i}); sx += p[0]; sz += p[1]; mz = Math.max(mz, p[1]); });
    used.forEach(function(u){ block[u[0] + "," + u[1]] = 1; NB.forEach(function(d){ block[(u[0] + d[0]) + "," + (u[1] + d[1])] = 1; }); });
    SPOT.push({i:G.i, x:sx / n, z:sz / n, n:n}); });
  var lo = [1e9, 1e9], hi = [-1e9, -1e9]; S.forEach(function(s){ lo[0] = Math.min(lo[0], s.x); hi[0] = Math.max(hi[0], s.x); lo[1] = Math.min(lo[1], s.z); hi[1] = Math.max(hi[1], s.z); });
  var mx = (lo[0] + hi[0]) / 2, mz = (lo[1] + hi[1]) / 2; S.concat(CELL, SPOT).forEach(function(o){ o.x -= mx; o.z -= mz; });
  var a = Math.log(S.reduce(function(m, s){ return Math.min(m, s.cap); }, 1e18)), b = Math.log(S.reduce(function(m, s){ return Math.max(m, s.cap); }, 0)); S.forEach(function(s){ s.rad = .46 + .5 * (b > a ? (Math.log(s.cap) - a) / (b - a) : .5); }); }
function hval(s){ return F.h === "p" ? s.p / 100 : (s.st[+F.h] == null ? 0 : s.st[+F.h]); }
function proj(x, y, z){ var dx = x - CAM.x, dz = z - CAM.z, ca = Math.cos(CAM.a), sa = Math.sin(CAM.a), X = dx * ca - dz * sa, Z = dx * sa + dz * ca, cp = Math.cos(CAM.p), sp = Math.sin(CAM.p);
  var d = Math.max(.5, CAM.d - y * sp - Z * cp), f = H * FL; return [W / 2 + f * X / d, H * .54 - f * (y * cp - Z * sp) / d, d]; }   // Z 가 클수록 화면 앞쪽
function far(xs, x, z){ var o = [CAM.x, CAM.z, CAM.d], lo = 24, hi = 600; CAM.x = x; CAM.z = z; for (var k = 0; k < 24; k++){ CAM.d = (lo + hi) / 2; var ok = xs.every(function(s){ var a = proj(s.x, 0, s.z), b = proj(s.x, hval(s) / 100 * HMAX + 1.6, s.z); return a[0] > W * .05 && a[0] < W * .95 && a[1] < H * .93 && b[1] > H * .07; }); if (ok) hi = CAM.d; else lo = CAM.d; }
  CAM.x = o[0]; CAM.z = o[1]; CAM.d = o[2]; return hi; }
function fit(){ CAM.x = CAM.z = 0; CAM.d = far(S, 0, 0); HOMECAM = JSON.parse(JSON.stringify(CAM)); }
function rgb(c, k){ return "rgb(" + c.map(function(v){ return Math.max(0, Math.min(255, Math.round(v * k))); }).join(",") + ")"; }
function mix(a, b, t){ return a.map(function(v, i){ return v + (b[i] - v) * t; }); }
var DARK = true, POP = "#16213c";
function rgbOf(c){ var x = document.createElement("canvas").getContext("2d"); x.fillStyle = c; x.fillRect(0, 0, 1, 1); return x.getImageData(0, 0, 1, 1).data; }
function theme(){ var b = rgbOf(css("--bg")), p = rgbOf(css("--panel")), a = p[3] / 255; DARK = (b[0] * 2 + b[1] * 5 + b[2]) / 8 < 128;   // 색상 모드의 --panel 은 비치는 색이라, 뜨는 상자용으로 바탕과 섞은 색을 만듦
  POP = "rgb(" + [0,1,2].map(function(i){ return Math.round(p[i] * a + b[i] * (1 - a)); }).join(",") + ")"; document.getElementById("pwView").style.setProperty("--pop", POP); }
function colOf(s){ var gray = DARK ? [92,98,114] : [170,177,190];
  if (F.c === "p") return mix(gray, DARK ? [236,170,30] : [214,140,0], Math.max(0, Math.min(1, (s.p - 3000) / 5000)));
  var v = F.c === "pct" ? (s.pct || 0) / 4 : s.d5 / 1000; return v === 0 ? gray : mix(gray, v > 0 ? [226,56,66] : [48,112,232], Math.min(1, .2 + .8 * Math.min(1, Math.abs(v)))); }
function poly(ps){ g.beginPath(); ps.forEach(function(p, i){ i ? g.lineTo(p[0], p[1]) : g.moveTo(p[0], p[1]); }); g.closePath(); }
function hexAt(x, y, z, r){ var o = []; for (var k = 0; k < 6; k++){ var t = Math.PI / 3 * k + Math.PI / 6; o.push(proj(x + r * Math.cos(t), y, z + r * Math.sin(t))); } return o; }
function want(){ if (!RAF && shown()) RAF = requestAnimationFrame(frame); }
function frame(now){ RAF = 0; var busy = false;
  S.forEach(function(s){ var t = hval(s) / 100 * HMAX; if (s.y == null) s.y = 0; var d = t - s.y; if (Math.abs(d) > .01 && !calm){ s.y += d * .14; busy = true; } else s.y = t; });
  if (TGT){ ["x","z","d"].forEach(function(k){ if (TGT[k] == null) return; var d = TGT[k] - CAM[k]; if (Math.abs(d) > .03 && !calm){ CAM[k] += d * .14; busy = true; } else { CAM[k] = TGT[k]; delete TGT[k]; } }); }
  if (F.spin && !PTS.n){ CAM.a += .0035; busy = true; }
  draw(); if (busy) want(); }
function draw(){
  g.setTransform(DPR, 0, 0, DPR, 0, 0); var gr = g.createLinearGradient(0, 0, 0, H);
  (DARK ? [[0,"#0a1020"],[.45,"#101a30"],[1,"#0b1220"]] : [[0,"#dfe7f2"],[.45,"#eef3f9"],[1,"#e2e9f2"]]).forEach(function(x){ gr.addColorStop(x[0], x[1]); }); g.fillStyle = gr; g.fillRect(0, 0, W, H);
  var ln = DARK ? "rgba(120,160,230,.10)" : "rgba(60,90,140,.12)", k, a, b; g.strokeStyle = ln; g.lineWidth = 1;
  for (k = -40; k <= 40; k += 4){ a = proj(k, 0, -28); b = proj(k, 0, 28); g.beginPath(); g.moveTo(a[0], a[1]); g.lineTo(b[0], b[1]); g.stroke(); if (Math.abs(k) <= 28){ a = proj(-40, 0, k); b = proj(40, 0, k); g.beginPath(); g.moveTo(a[0], a[1]); g.lineTo(b[0], b[1]); g.stroke(); } }
  CELL.forEach(function(c){ poly(hexAt(c.x, 0, c.z, .97)); g.fillStyle = DARK ? (c.s % 2 ? "rgba(74,98,150,.34)" : "rgba(58,80,128,.42)") : (c.s % 2 ? "rgba(150,170,205,.42)" : "rgba(172,190,220,.5)"); g.fill(); g.strokeStyle = DARK ? "rgba(140,175,240,.25)" : "rgba(70,100,150,.28)"; g.stroke(); });
  S.forEach(function(s){ if (s.y < .05) return; var h = hexAt(s.x, 0, s.z, s.rad), t = hexAt(s.x + s.y * .42, 0, s.z + s.y * .2, s.rad); g.fillStyle = DARK ? "rgba(0,0,0,.16)" : "rgba(40,60,90,.09)"; poly([h[1], h[2], h[3], h[4], t[4], t[5], t[0], t[1]]); g.fill(); });
  var ca = Math.cos(CAM.a), sa = Math.sin(CAM.a), ord = S.map(function(s){ return {s:s, z:(s.x - CAM.x) * sa + (s.z - CAM.z) * ca}; }).sort(function(p, q){ return p.z - q.z; }), camx = CAM.x + Math.sin(CAM.a) * CAM.d * Math.cos(CAM.p), camz = CAM.z + Math.cos(CAM.a) * CAM.d * Math.cos(CAM.p);
  HIT = [];
  ord.forEach(function(o){ var s = o.s, c = colOf(s), lo = hexAt(s.x, 0, s.z, s.rad), hi = hexAt(s.x, s.y, s.z, s.rad), on = s.c === F.sel || s.c === F.vs, dim = (F.sec != null && s.s !== F.sec) || (F.vs && !on) ? .3 : 1, k;
    g.globalAlpha = dim;
    if (on){ poly(hexAt(s.x, .01, s.z, 1.22)); g.strokeStyle = s.c === F.sel ? css("--pw1") : css("--pw2"); g.lineWidth = 3; g.stroke(); }
    for (k = 0; k < 6; k++){ var t = Math.PI / 3 * k + Math.PI / 3, nx = Math.cos(t), nz = Math.sin(t); if (nx * (camx - s.x - nx * s.rad) + nz * (camz - s.z - nz * s.rad) <= 0) continue;
      var j = (k + 1) % 6, q = [lo[k], lo[j], hi[j], hi[k]], lit = nx * Math.cos(-CAM.a + 2.2) + nz * Math.sin(-CAM.a + 2.2); poly(q); g.fillStyle = rgb(c, .56 + .3 * Math.max(0, lit)); g.fill();
      if (s.y > .6){ g.strokeStyle = DARK ? "rgba(255,255,255,.13)" : "rgba(255,255,255,.35)"; g.lineWidth = 1; for (var y = HMAX / 5; y < s.y; y += HMAX / 5){ var u = y / s.y; g.beginPath(); g.moveTo(lo[k][0] + (hi[k][0] - lo[k][0]) * u, lo[k][1] + (hi[k][1] - lo[k][1]) * u); g.lineTo(lo[j][0] + (hi[j][0] - lo[j][0]) * u, lo[j][1] + (hi[j][1] - lo[j][1]) * u); g.stroke(); } }
      HIT.push([s, q]); }
    poly(hi); g.fillStyle = rgb(c, 1.12); g.fill(); g.strokeStyle = on || s.c === F.hov ? "#ffffff" : "rgba(255,255,255,.4)"; g.lineWidth = on || s.c === F.hov ? 2.5 : 1; g.stroke(); HIT.push([s, hi]);
    if (s.p >= 8000 && F.h === "p"){ var t1 = proj(s.x, s.y, s.z), t2 = proj(s.x, s.y + 2.6, s.z), w = s.rad * H * FL / t1[2] * .4, bm = g.createLinearGradient(0, t1[1], 0, t2[1]); bm.addColorStop(0, "rgba(255,196,64,.55)"); bm.addColorStop(1, "rgba(255,196,64,0)"); g.fillStyle = bm; g.fillRect(t1[0] - w, t2[1], w * 2, t1[1] - t2[1]); }
    g.globalAlpha = 1; });
  labels(ord); }
function labels(ord){ var fs = parseFloat(css("--fs")) || 1, F1 = Math.round(11 * fs), used = [], hold = {}; HOLD.forEach(function(x){ hold[x.c] = 1; }); g.textAlign = "center"; g.textBaseline = "middle";
  function put(cx, by, l1, l2, col, force, inv){ g.font = "bold " + F1 + "px 'Malgun Gothic',Arial"; var w = Math.max(g.measureText(l1).width, l2 ? g.measureText(l2).width : 0) + 10, h = (l2 ? F1 * 2.5 : F1 * 1.6), x = Math.max(2, Math.min(W - w - 2, cx - w / 2)), y = by - h - 5;
    var hits = function(){ return used.some(function(u){ return x < u[0] + u[2] + 3 && x + w + 3 > u[0] && y < u[1] + u[3] + 2 && y + h + 2 > u[1]; }); }; while (force && y > h && hits()) y -= h / 2;   // 고른 종목 이름표는 겹치면 위로 밀어 둘 다 보이게
    if (y < 2 || y + h > H - 2) return; if (!force && used.some(function(u){ return x < u[0] + u[2] + 3 && x + w + 3 > u[0] && y < u[1] + u[3] + 2 && y + h + 2 > u[1]; })) return; used.push([x, y, w, h]);
    g.globalAlpha = inv ? .95 : .88; g.fillStyle = inv ? css("--txt") : POP; g.beginPath(); if (g.roundRect) g.roundRect(x, y, w, h, 4); else g.rect(x, y, w, h); g.fill(); g.globalAlpha = 1; g.strokeStyle = col || css("--line"); g.lineWidth = col ? 2 : 1; g.stroke();
    g.fillStyle = inv ? css("--bg") : css("--txt"); g.fillText(l1, x + w / 2, y + (l2 ? h * .31 : h / 2)); if (l2){ g.font = F1 + "px Arial"; g.fillText(l2, x + w / 2, y + h * .72); } }
  var top = function(s){ return proj(s.x, s.y, s.z); }, num = function(s){ return F.h === "p" ? N(s.p) : String(Math.round(hval(s))); };
  [[F.sel, "--pw1"], [F.vs, "--pw2"]].forEach(function(x){ var s = BY[x[0]]; if (s){ var t = top(s); put(t[0], t[1], s.n, num(s), css(x[1]), true); } });
  if (F.hov && F.hov !== F.sel && F.hov !== F.vs){ var s = BY[F.hov], t = top(s); put(t[0], t[1], s.n, num(s), "#ffffff", true); }
  SPOT.forEach(function(p){ if (F.sec != null && p.i !== F.sec) return; var xs = S.filter(function(s){ return s.s === p.i; }), best = xs.reduce(function(a, s){ var q = proj(s.x, 0, s.z + 1.1); return !a || q[1] > a[1] ? q : a; }, null); put(best[0], best[1] + F1 * 2.6, L(SECT[p.i][0], SECT[p.i][1]) + " " + N(avg(xs, function(s){ return s.p; })), null, null, false, true); });
  S.slice().sort(function(a, b){ return (hold[b.c] ? 1e9 : 0) + b.cap - (hold[a.c] ? 1e9 : 0) - a.cap; }).slice(0, W < 600 ? 22 : 60).forEach(function(s){ if (s.c === F.sel || s.c === F.vs || s.c === F.hov) return; if ((F.sec != null && s.s !== F.sec) || F.vs) return; var t = top(s); put(t[0], t[1], (hold[s.c] ? "⚑ " : "") + s.n, num(s)); }); }
function shown(){ return VIEW === "pw" && S.length > 0; }
function size(){ if (!shown()) return; var b = $("fbox"); W = b.clientWidth; H = b.clientHeight; if (!W || !H) return; DPR = Math.min(2, window.devicePixelRatio || 1); cv.width = W * DPR; cv.height = H * DPR; var asp = Math.max(.75, Math.min(2.1, W / H * 1.05)); if (Math.abs(asp - (size.a || 0)) > .25){ size.a = asp; layout(asp); } fit(); want(); }
function hitAt(x, y){ for (var k = HIT.length - 1; k >= 0; k--){ var ps = HIT[k][1], c = false; for (var i = 0, j = ps.length - 1; i < ps.length; j = i++) if ((ps[i][1] > y) !== (ps[j][1] > y) && x < (ps[j][0] - ps[i][0]) * (y - ps[i][1]) / (ps[j][1] - ps[i][1]) + ps[i][0]) c = !c; if (c) return HIT[k][0]; } return null; }
function at(e){ var r = cv.getBoundingClientRect(); return [e.clientX - r.left, e.clientY - r.top]; }
PTS.m = {}; PTS.n = 0;
function bind(){ cv = $("fcv"); g = cv.getContext("2d");
cv.addEventListener("pointerdown", function(e){ cv.setPointerCapture(e.pointerId); PTS.m[e.pointerId] = at(e); PTS.n = Object.keys(PTS.m).length; if (PTS.n === 1) MOVED = 0; $("ftip").style.display = "none"; });
cv.addEventListener("pointermove", function(e){ var p = at(e), o = PTS.m[e.pointerId];
  if (o){ var ks = Object.keys(PTS.m); TGT = {};
    if (ks.length === 2){ var q = PTS.m[ks[0] == e.pointerId ? ks[1] : ks[0]], d0 = Math.hypot(o[0] - q[0], o[1] - q[1]), d1 = Math.hypot(p[0] - q[0], p[1] - q[1]); if (d1 > 5) zoom(d0 / d1); pan((p[0] - o[0]) / 2, (p[1] - o[1]) / 2); }
    else if (e.shiftKey || e.buttons === 2) pan(p[0] - o[0], p[1] - o[1]);
    else { CAM.a -= (p[0] - o[0]) * .006; CAM.p = Math.max(.2, Math.min(1.45, CAM.p + (p[1] - o[1]) * .005)); }
    MOVED += Math.abs(p[0] - o[0]) + Math.abs(p[1] - o[1]); PTS.m[e.pointerId] = p; want(); return; }
  var s = hitAt(p[0], p[1]), c = s ? s.c : null, tip = $("ftip"); if (c !== F.hov){ F.hov = c; want(); } cv.style.cursor = s ? "pointer" : "grab";
  if (!s){ tip.style.display = "none"; return; }
  tip.innerHTML = '<b>' + esc(s.n) + '</b> <span class="note">' + s.c + '</span><br>' + L("전투력 ","Power ") + '<b>' + N(s.p) + '</b> ' + "SABCD"[grade(s.p)] + ' · ' + s.rk + L("위","th") + ' / ' + S.length + '<br>' + N(s.px) + L("원 "," KRW ") + '<b class="' + U(s.pct) + '">' + (s.pct == null ? "-" : sg(s.pct, 2)) + '%</b>'; tip.style.display = "block";
  tip.style.left = Math.max(4, Math.min(W - tip.offsetWidth - 4, p[0] + 16)) + "px"; tip.style.top = Math.max(4, Math.min(H - tip.offsetHeight - 4, p[1] + 16)) + "px"; });
function done(e){ var had = PTS.m[e.pointerId]; delete PTS.m[e.pointerId]; PTS.n = Object.keys(PTS.m).length; if (had && e.type === "pointerup" && MOVED < 6){ var s = hitAt(had[0], had[1]); if (s) pick(s.c); } }
["pointerup","pointercancel"].forEach(function(n){ cv.addEventListener(n, done); }); cv.addEventListener("pointerleave", function(){ $("ftip").style.display = "none"; if (F.hov){ F.hov = null; want(); } }); cv.addEventListener("contextmenu", function(e){ e.preventDefault(); });
cv.addEventListener("wheel", function(e){ e.preventDefault(); TGT = {}; zoom(e.deltaY > 0 ? 1.08 : 1 / 1.08); }, {passive:false}); }
function zoom(k){ CAM.d = Math.max(24, Math.min(600, CAM.d * k)); want(); }
function pan(dx, dy){ var k = CAM.d / (H * FL), ca = Math.cos(CAM.a), sa = Math.sin(CAM.a), X = -dx * k, Z = -dy * k / Math.max(.3, Math.sin(CAM.p)); CAM.x += X * ca + Z * sa; CAM.z += -X * sa + Z * ca; want(); }
function pick(c){ if (F.pick && c !== F.sel){ F.vs = c; F.pick = false; } else if (!F.pick){ F.sel = c; if (F.vs === c) F.vs = null; } drawUnit(); want(); }
function fly(i){ var p = SPOT.filter(function(x){ return x.i === i; })[0]; if (F.sec === i || !p){ F.sec = null; TGT = {x:HOMECAM.x, z:HOMECAM.z, d:HOMECAM.d}; } else { F.sec = i; TGT = {x:p.x, z:p.z, d:far(S.filter(function(s){ return s.s === i; }), p.x, p.z)}; } drawSec(); want(); }

// ------------------------------------------------------------ 능력치 카드 · 대결
function radar(a, b){ var c = 130, R = 88, o = '<svg viewBox="-26 0 312 236" width="100%" style="max-width:390px;display:block;margin:0 auto" role="img" aria-label="' + L("능력치 도표","Stat chart") + '">';
  function P(i, v){ var t = -Math.PI / 2 + Math.PI / 3 * i; return [c + R * v / 100 * Math.cos(t), 118 + R * v / 100 * Math.sin(t)]; }
  [20,40,60,80,100].forEach(function(v){ o += '<polygon points="' + STAT.map(function(_, i){ return P(i, v).map(function(x){ return x.toFixed(1); }).join(","); }).join(" ") + '" fill="none" stroke="var(--line)" stroke-width="1"/>'; });
  STAT.forEach(function(n, i){ var e = P(i, 100); o += '<line x1="' + c + '" y1="118" x2="' + e[0].toFixed(1) + '" y2="' + e[1].toFixed(1) + '" stroke="var(--line)"/>'; });
  [[b, "--pw2"], [a, "--pw1"]].forEach(function(x){ if (!x[0]) return; o += '<polygon points="' + x[0].st.map(function(v, i){ return P(i, v || 0).map(function(z){ return z.toFixed(1); }).join(","); }).join(" ") + '" fill="var(' + x[1] + ')" fill-opacity=".2" stroke="var(' + x[1] + ')" stroke-width="2" stroke-linejoin="round"/>'; x[0].st.forEach(function(v, i){ var p = P(i, v || 0); o += '<circle cx="' + p[0].toFixed(1) + '" cy="' + p[1].toFixed(1) + '" r="4" fill="var(' + x[1] + ')" stroke="var(--panel)" stroke-width="2"/>'; }); });
  STAT.forEach(function(n, i){ var e = P(i, 118), an = i === 0 || i === 3 ? "middle" : i < 3 ? "start" : "end"; o += '<text x="' + e[0].toFixed(1) + '" y="' + (e[1] + 4).toFixed(1) + '" text-anchor="' + an + '" font-size="12" font-weight="700" fill="var(--txt)">' + L(n[0], n[1]) + '</text>'; });
  return o + '</svg>'; }
function line(s){ var v = s.hp, lo = Math.min.apply(0, v), hi = Math.max.apply(0, v), k = hi - lo || 1, pts = v.map(function(x, i){ return [4 + i * 292 / (v.length - 1), 40 - (x - lo) / k * 32]; }); return '<svg viewBox="0 0 300 46" width="100%" height="46" preserveAspectRatio="none" role="img" aria-label="' + L("전투력 20일 변화","Power, last 20 days") + '"><polyline points="' + pts.map(function(p){ return p[0].toFixed(1) + "," + p[1].toFixed(1); }).join(" ") + '" fill="none" stroke="var(--pw1)" stroke-width="2" vector-effect="non-scaling-stroke"/></svg><div class="note" style="display:flex"><span>' + L("20일 전 ","20 days ago ") + N(v[0]) + '</span><span class="sp"></span><span>' + L("지금 ","now ") + N(v[v.length - 1]) + '</span></div>'; }
function drawUnit(){ if (!BY[F.sel]){ F.sel = (FAV.concat(HOLD.map(function(x){ return x.c; })).filter(function(c){ return BY[c]; })[0]) || S[0].c; } if (F.vs && !BY[F.vs]) F.vs = null; var s = BY[F.sel], t = F.vs && BY[F.vs], h;
  var btn = '<button id="pw_uVs" class="' + (F.pick ? "on" : "") + '">' + (t ? L("대결 끝내기","End duel") : F.pick ? L("상대를 눌러 고르세요","Tap an opponent") : L("⚔ 대결 상대 고르기","⚔ Pick an opponent")) + '</button>';
  if (!t){ h = '<div class="hd"><span class="n">' + esc(s.n) + '</span><span class="note">' + s.c + ' · ' + esc(L(SECT[s.s][0], SECT[s.s][1])) + '</span><span class="sp"></span>' + btn + '</div>'
      + '<div class="note">' + N(s.px) + L("원 "," KRW ") + '<b class="' + U(s.pct) + '">' + (s.pct == null ? "-" : sg(s.pct, 2)) + '%</b> <button id="pw_uCh">' + L("차트 보기","Open chart") + '</button></div>'
      + '<div class="pw"><span class="v">' + N(s.p) + '</span>' + gtag(s.p) + '<span class="note">' + L(S.length + "종목 중 " + s.rk + "위", "#" + s.rk + " of " + S.length) + '<br>' + L("전날보다 ","vs previous day ") + '<b class="' + U(Math.round(s.d1)) + '">' + sg(s.d1, 0) + '</b> · ' + L("5일 ","5-day ") + '<b class="' + U(Math.round(s.d5)) + '">' + sg(s.d5, 0) + '</b></span></div>' + radar(s)
      + STAT.map(function(n, i){ var v = s.st[i], w = PRE[WK][i]; return '<div class="strow"><span>' + L(n[0], n[1]) + (w ? '' : ' <span class="note">' + L("(뺌)","(off)") + '</span>') + '</span><span class="pbar"><i style="width:' + (v || 0) + '%;' + (w ? "" : "opacity:.35") + '"></i></span><b>' + (v == null ? "-" : Math.round(v)) + '</b><span class="note">' + esc(why(s, i)) + '</span></div>'; }).join("")
      + '<div style="margin-top:10px">' + line(s) + '</div>'; }
  else { var win = 0, lose = 0; h = '<div class="hd"><span class="n">⚔ ' + L("대결","Duel") + '</span><span class="sp"></span>' + btn + '</div><div class="pw" style="justify-content:space-between"><span><b style="border-bottom:3px solid var(--pw1)">' + esc(s.n) + '</b><br><span class="v">' + N(s.p) + '</span> ' + gtag(s.p) + '</span><span style="text-align:right"><b style="border-bottom:3px solid var(--pw2)">' + esc(t.n) + '</b><br>' + gtag(t.p) + ' <span class="v">' + N(t.p) + '</span></span></div>' + radar(s, t) + '<div class="vs">'
      + STAT.map(function(n, i){ var a = Math.round(s.st[i] || 0), b = Math.round(t.st[i] || 0); if (a > b) win++; if (b > a) lose++; return '<b class="' + (a > b ? "w" : "") + '">' + a + '</b><span class="pbar a"><i style="width:' + a + '%"></i></span><span class="c">' + L(n[0], n[1]) + '</span><span class="pbar r2"><i style="width:' + b + '%"></i></span><b class="' + (b > a ? "w" : "") + '">' + b + '</b>'; }).join("") + '</div><div class="note" style="margin-top:10px">' + L("여섯 능력치 가운데 " + esc(s.n) + " " + win + "개, " + esc(t.n) + " " + lose + "개에서 앞섭니다.", "Of six stats, " + esc(s.n) + " leads in " + win + " and " + esc(t.n) + " in " + lose + ".") + '</div>'; }
  $("unit").innerHTML = h; $("uVs").onclick = function(){ if (F.vs){ F.vs = null; F.pick = false; } else F.pick = !F.pick; drawUnit(); want(); };
  if ($("uCh")) $("uCh").onclick = function(){ select(s.c, false, s.n); setView("day"); }; }

// ------------------------------------------------------------ 아래 칸: 세력 · 업종 · 순위 · 경고 · 검증 · 계산 방법
var TUG = 5, RK = "p";
function seg(id, xs, cur){ return '<span class="seg" id="pw_' + id + '">' + xs.map(function(x){ return '<button data-v="' + x[0] + '" class="' + (String(x[0]) === String(cur) ? "on" : "") + '">' + L(x[1], x[2]) + '</button>'; }).join("") + '</span>'; }
function onseg(id, fn){ $(id).onclick = function(e){ var b = e.target.closest("button"); if (b) fn(b.dataset.v); }; }
function won(x){ var a = Math.abs(x); return (x > 0 ? "+" : x < 0 ? "−" : "") + (a >= 1e4 ? (a / 1e4).toFixed(1) + L("조","T") : N(a) + L("억","x100M")); }
function drawTug(){ var h = '<h3>' + L("시장 세력 싸움","Who is buying") + '<span class="sp"></span>' + seg("sgT", [[1,"1일","1 day"],[5,"5일","5 days"],[20,"20일","20 days"]], TUG) + '</h3>';
  ["KOSPI","KOSDAQ"].forEach(function(m){ var x = MK[m], v = {f:0, i:0, p:0}; x.daily.slice(0, TUG).forEach(function(d){ v.f += d.f; v.i += d.i; v.p += d.p; }); var mx = Math.max(Math.abs(v.f), Math.abs(v.i), Math.abs(v.p)) || 1, u = x.updown, t = u.rise + u.fall + u.steady;
    h += '<div style="margin:8px 0 4px"><b>' + (m === "KOSPI" ? L("코스피","KOSPI") : L("코스닥","KOSDAQ")) + '</b></div><div class="tug">' + [["f","외국인","Foreign"],["i","기관","Inst."],["p","개인","Retail"]].map(function(r){ var a = v[r[0]], w = Math.abs(a) / mx * 34; return '<span>' + L(r[1], r[2]) + '</span><span class="tb"><i style="' + (a >= 0 ? "left:50%" : "right:50%") + ';width:' + w + '%;background:var(' + (a >= 0 ? "--upc" : "--dnc") + ')"></i><span style="' + (a >= 0 ? "left:calc(50% + " + w + "% + 5px)" : "right:calc(50% + " + w + "% + 5px)") + '">' + won(a) + '</span></span>'; }).join("") + '</div>'
      + '<div class="br"><i style="flex:' + u.rise + ';background:var(--upc)"></i><i style="flex:' + u.steady + ';background:var(--mut)"></i><i style="flex:' + u.fall + ';background:var(--dnc)"></i></div><div class="note" style="display:flex"><span>' + L("상승 ","Up ") + u.rise + '</span><span class="sp"></span><span>' + L("보합 ","Flat ") + u.steady + '</span><span class="sp"></span><span>' + L("하락 ","Down ") + u.fall + '</span></div>'; });
  $("pTug").innerHTML = h + '<div class="note" style="margin-top:6px">' + L("오른쪽 = 순매수, 왼쪽 = 순매도 (원)","Right = net buying, left = net selling (KRW)") + '</div>'; onseg("sgT", function(v){ TUG = +v; drawTug(); }); }
function drawSec(){ $("pSec").innerHTML = '<h3>' + L("업종 전투력","Sector power") + '<span class="sp"></span><span class="note">' + L("이름을 누르면 전장에서 확대","Tap to zoom in") + '</span></h3><div class="rk">' + secs().map(function(x, i){ return '<span class="k">' + (i + 1) + '</span><span class="nm" data-s="' + x.i + '" style="' + (F.sec === x.i ? "font-weight:700;color:var(--acc)" : "") + '">' + esc(x.n) + '</span><span class="pbar"><i style="width:' + x.p / 100 + '%"></i></span><span class="r"><b>' + N(x.p) + '</b></span><span class="r ' + U(x.pct) + '">' + sg(x.pct, 2) + '%</span>'; }).join("") + '</div>';
  $("pSec").onclick = function(e){ var b = e.target.closest("[data-s]"); if (b) fly(+b.dataset.s); }; }
function drawRank(){ var key = {p:function(s){ return s.p; }, up:function(s){ return s.d5; }, dn:function(s){ return -s.d5; }}[RK], xs = S.slice().sort(function(a, b){ return key(b) - key(a); }).slice(0, 10);
  $("pRank").innerHTML = '<h3>' + L("종목 순위","Stock ranking") + '<span class="sp"></span>' + seg("sgR", [["p","전투력","Power"],["up","5일 급상승","5-day gain"],["dn","5일 급하락","5-day drop"]], RK) + '</h3><div class="rk">' + xs.map(function(s, i){ return '<span class="k">' + (i + 1) + '</span><span class="nm" data-c="' + s.c + '">' + esc(s.n) + '</span><span class="pbar"><i style="width:' + s.p / 100 + '%"></i></span><span class="r"><b>' + N(s.p) + '</b></span><span class="r ' + U(Math.round(s.d5)) + '">' + sg(s.d5, 0) + '</span>'; }).join("") + '</div><div class="note" style="margin-top:6px">' + L("오른쪽 숫자 = 5일 동안의 변화","Right column = 5-day change") + '</div>';
  onseg("sgR", function(v){ RK = v; drawRank(); }); $("pRank").querySelector(".rk").onclick = function(e){ var b = e.target.closest("[data-c]"); if (b) pick(b.dataset.c); }; }
function drawWarn(){ var o = []; S.forEach(function(s){ if (s.sell != null && s.sell <= 1) o.push([2, s, L("외인평단 아래로 이탈","Fell below foreign avg cost"), s.sell ? L("1일 전","1 day ago") : D(s.date)]); if (s.rsi >= 70) o.push([1, s, L("과열 (RSI " + Math.round(s.rsi) + ")","Overheated (RSI " + Math.round(s.rsi) + ")"), ""]); if (s.r.pos60 != null && s.r.pos60 <= .03) o.push([2, s, L("60일 최저가 부근","Near 60-day low"), ""]); if (s.d5 <= -1500) o.push([1, s, L("전투력 5일 새 급락","Power fell sharply in 5 days"), sg(s.d5, 0)]); });
  o.sort(function(a, b){ return b[0] - a[0] || b[1].cap - a[1].cap; }); $("pWarn").innerHTML = '<h3>' + L("경고","Warnings") + '<span class="note">' + o.length + L("건 가운데 시가총액 큰 순서"," found, by market cap") + '</span></h3><div class="al">' + o.slice(0, 9).map(function(x){ return '<span class="ic ' + (x[0] === 2 ? "c" : "y") + '">!</span><span><b class="nm" style="cursor:pointer" data-c="' + x[1].c + '">' + esc(x[1].n) + '</b> ' + x[2] + '</span><span class="note">' + x[3] + '</span>'; }).join("") + '</div>' + (o.length ? '' : '<div class="note">' + L("지금 해당하는 종목이 없습니다.","None right now.") + '</div>'); $("pWarn").onclick = function(e){ var b = e.target.closest("[data-c]"); if (b) pick(b.dataset.c); }; }
function drawTest(){ var t = TEST, mx = 7; $("pTest").innerHTML = '<h3>⚠ ' + L("전투력이 높으면 오를까?","Does high power mean gains?") + '</h3><div class="note" style="color:var(--txt)">' + L("<b>아니요, 최근 자료에서는 그렇지 않았습니다.</b> 전투력은 지금 상태를 모은 점수이고 매수 추천이 아닙니다.","<b>No, not in recent data.</b> Power sums up the current state; it is not a buy signal.") + '</div><div class="tug" style="grid-template-columns:7.5em 1fr;margin-top:8px">' + [[L("전투력 상위 20%","Top 20%"), t.top], [L(TEST.n + "종목 평균","All " + TEST.n), t.all], [L("전투력 하위 20%","Bottom 20%"), t.bottom]].map(function(r){ var w = Math.abs(r[1]) / mx * 45; return '<span>' + r[0] + '</span><span class="tb" style="background-position:80% 0"><i style="' + (r[1] >= 0 ? "left:80%" : "right:20%") + ';width:' + w + '%;background:var(' + (r[1] >= 0 ? "--upc" : "--dnc") + ')"></i><span style="left:calc(80% + 6px)">' + sg(r[1], 1) + '%</span></span>'; }).join("") + '</div><div class="note" style="margin-top:6px">' + L("미리 해 둔 시험: 점수를 매긴 다음 날 시가에 사서 20거래일 뒤 종가까지의 평균 (" + t.from + " ~ " + t.to + ", " + t.days + "일치). 재무 · 가치를 뺀 네 능력치로 계산. 기간이 짧아 결론을 내리기는 이릅니다.","A test run beforehand: mean return from next-day open to close 20 trading days later (" + t.from + " to " + t.to + ", " + t.days + " days), four daily stats only. The period is short.") + '</div>'; }
function drawHow(){ $("pHow").innerHTML = '<h3>' + L("전투력 계산","How power is computed") + '</h3><div class="note">' + L("능력치마다 0 ~ 100점, 아래 비중으로 더해 0 ~ 10,000 으로 보입니다. 등급: S 8,000 · A 6,500 · B 5,000 · C 3,500 이상.","Each stat is 0-100; the weighted sum is shown as 0-10,000. Grades: S 8,000 · A 6,500 · B 5,000 · C 3,500 and up.") + '</div>' + mini(STAT.map(function(n, i){ return [L(n[0], n[1]), PRE[WK][i] * 2.5, PRE[WK][i] + "%"]; })) + '<div class="note" style="margin-top:6px">' + L("추세 = 이동평균 · 60일 위치 / 수급 = 외국인 · 기관 순매수, 외인평단 / 거래 힘 = CMF · MFI · 오른 날 거래량 / 재무 = ROE · 이익률 · 부채 · 이익 성장 / 가치 = PER · PBR · 목표가 · 배당 / 안정 = 변동성 · 최고가 대비","Trend = moving averages, 60-day position / Flow = foreign + institutional buying, foreign avg cost / Energy = CMF, MFI, up-day volume / Quality = ROE, margin, debt, profit growth / Value = PER, PBR, target price, dividend / Stability = volatility, distance from high") + '</div>'; }
function drawTbl(){ var xs = S.slice().sort(function(a, b){ return b.p - a.p; }); $("ftbl").innerHTML = '<table><tr><th>#</th><th class="l">' + L("종목","Stock") + '</th><th class="l">' + L("업종","Sector") + '</th><th>' + L("전투력","Power") + '</th><th>' + L("5일 변화","5-day") + '</th>' + STAT.map(function(n){ return '<th>' + L(n[0], n[1]) + '</th>'; }).join("") + '<th>' + L("등락률","Change") + '</th></tr>' + xs.map(function(s){ return '<tr class="row" data-c="' + s.c + '"><td>' + s.rk + '</td><td class="l">' + esc(s.n) + '</td><td class="l">' + esc(L(SECT[s.s][0], SECT[s.s][1])) + '</td><td><b>' + N(s.p) + '</b> ' + "SABCD"[grade(s.p)] + '</td><td class="' + U(Math.round(s.d5)) + '">' + sg(s.d5, 0) + '</td>' + s.st.map(function(v){ return '<td style="background:rgba(210,142,5,' + ((v || 0) / 100 * .42).toFixed(2) + ')">' + (v == null ? "-" : Math.round(v)) + '</td>'; }).join("") + '<td class="' + U(s.pct) + '">' + (s.pct == null ? "-" : sg(s.pct, 2)) + '%</td></tr>'; }).join("") + '</table>'; $("ftbl").onclick = function(e){ var r = e.target.closest("[data-c]"); if (r) pick(r.dataset.c); }; }
function legend(){ function sw(v){ var o = {pct:v, d5:v * 250, p:5500 + v * 1250}; return '<span class="sw" style="background:' + rgb(colOf(o), 1.05) + '"></span>'; }
  var nm = HOPT.filter(function(o){ return o[0] === F.h; })[0], cn = COPT.filter(function(o){ return o[0] === F.c; })[0], ends = F.c === "pct" ? ["−4%","+4%"] : F.c === "d5" ? ["−1,000","+1,000"] : ["3,000","8,000"];
  $("flgd").innerHTML = '<span>' + L("기둥 높이 = ","Height = ") + L(nm[1], nm[2]) + '</span><span>' + L("굵기 = 시가총액","Width = market cap") + '</span><span>' + L(cn[1], cn[2]) + ' ' + ends[0] + ' ' + [-4,-2,0,2,4].map(sw).join("") + ' ' + ends[1] + '</span><span>⚑ ' + L("내 보유","My holdings") + '</span><span class="sp"></span><span>' + L("끌기 = 돌리기 · 휠 / 두 손가락 = 확대 · 누르기 = 선택","Drag = rotate · wheel / pinch = zoom · tap = select") + '</span>'; }
function opts(){ $("fH").innerHTML = HOPT.map(function(o){ return '<option value="' + o[0] + '"' + (o[0] === F.h ? " selected" : "") + '>' + L(o[1], o[2]) + '</option>'; }).join(""); $("fC").innerHTML = COPT.map(function(o){ return '<option value="' + o[0] + '"' + (o[0] === F.c ? " selected" : "") + '>' + L(o[1], o[2]) + '</option>'; }).join(""); }
function asof(){ var d = S.reduce(function(a, s){ return s.date > a ? s.date : a; }, ""), k = {KOSPI:0, KOSDAQ:0}, miss = 0; S.forEach(function(s){ k[s.m]++; if (s.miss) miss++; });
  $("asof").textContent = L(D(d) + " 일별 자료 · 코스피 " + k.KOSPI + " + 코스닥 " + k.KOSDAQ + "종목 (시가총액 상위 + 관심 · 보유) · " + STAMP + " 에 받음", "Daily data of " + D(d) + " · KOSPI " + k.KOSPI + " + KOSDAQ " + k.KOSDAQ + " (largest + watchlist + holdings) · loaded " + STAMP)
    + (LOST.length ? L(" · 받지 못함 " + LOST.length, " · failed " + LOST.length) : "") + (SHORT.length ? L(" · 상장 60일 미만 등 자료가 짧아 뺌 " + SHORT.length, " · too little history " + SHORT.length) : "") + (miss ? L(" · 재무 · 가치 일부 못 받음 " + miss, " · financials missing " + miss) : ""); }
function all(){ if (!S.length) return; calc(); asof(); opts(); drawTiles(); drawUnit(); drawTug(); drawSec(); drawRank(); drawWarn(); drawTest(); drawHow(); drawTbl(); if (W) draw(); legend(); want(); }
function segSet(id, v){ Array.prototype.forEach.call($(id).children, function(b){ b.classList.toggle("on", b.dataset.v === v); }); }

// ------------------------------------------------------------ 자료 받기: 목록 · 시장 → 24 종목씩 점수. 지난번 화면을 먼저 보이고 새로 받는다
var STAMP = "", LOST = [], SHORT = [], BUSY = false, AT = 0, READY = false, KEEP = "sfm_power_board";
function put(list, mk, stamp, lost, short){ var old = BY; BY = {}; S = list; MK = mk; STAMP = stamp; LOST = lost; SHORT = short;
  S.forEach(function(s){ var k = SGRP.findIndex(function(g){ return g.indexOf(s.g) >= 0; }); s.s = k < 0 ? SECT.length - 1 : k; s.y = old[s.c] ? old[s.c].y : 0; BY[s.c] = s; });
  F.sec = null; F.hov = null; HIT = []; $("body").style.display = "flex"; size.a = 0; theme(); calc(); size(); all(); }
function say(t, p){ $("load").style.display = t ? "" : "none"; $("msg").textContent = t || ""; $("prog").style.width = (p || 0) + "%"; }
async function holdings(){ try { var r = await call("portfolio", null); if (!r.ok) return [];
    return r.result.positions.filter(function(p){ return p.qty > 0 && p.market === "KR" && p.eval; }).map(function(p){ return {c:p.code, v:p.eval, cost:p.cost || 0}; }); } catch(e){ return []; } }
async function load(){
  if (BUSY) return; BUSY = true; $("go").disabled = true;
  try {
    say(L("종목 목록과 시장 자료를 받는 중…","Loading the stock list and market data…"), 2);
    FAV = OV.map(function(o){ return o.code; }).filter(function(c){ return /^\d.{5}$/.test(c); }); HOLD = await holdings();
    var r = await call("power_base", FAV.concat(HOLD.map(function(x){ return x.c; }))); if (!r.ok) throw new Error(r.error);
    var b = r.result, got = {}, lost = [], short = [], n = b.stocks.length;
    for (var k = 0; k < n; k += 24){
      say(L("능력치를 계산하는 중… " + k + " / " + n + "종목","Scoring… " + k + " / " + n), 4 + 96 * k / n);
      r = await call("power_rows", b.stocks.slice(k, k + 24).map(function(s){ return [s.c, s.g]; })); if (!r.ok) throw new Error(r.error);
      r.result.rows.forEach(function(x){ got[x.c] = x; }); lost = lost.concat(r.result.failed); short = short.concat(r.result.short); }
    var list = b.stocks.filter(function(s){ return got[s.c]; }).map(function(s){ return Object.assign({}, s, got[s.c]); });
    if (list.length < n / 2) throw new Error(L("종목 자료를 절반도 받지 못했습니다 (" + list.length + " / " + n + "). 인터넷 연결을 확인하고 [새로 받기] 를 눌러 주세요.","Fewer than half of the stocks loaded (" + list.length + " / " + n + "). Check the connection and press [Refresh]."));
    AT = Date.now(); lsSet(KEEP, {v:1, list:list, mk:b.market, t:b.time, lost:lost, short:short}); say(""); put(list, b.market, b.time, lost, short);
  } catch(e){ say(L("받지 못했습니다: ","Could not load: ") + (e && e.message || e) + (S.length ? L(" (아래는 " + STAMP + " 에 받은 자료)"," (below: data loaded " + STAMP + ")") : ""), 0); }
  BUSY = false; $("go").disabled = false; }
var CSS = `:root{--pw1:#d28e05;--pw2:#00a888;--upc:#e5484d;--dnc:#3b82f6}
:root[data-display=light],:root[data-display=raonx_classic]{--pw1:#c98600;--pw2:#00997b}
#pw_body{display:flex;flex-direction:column;gap:10px}
#pwView .card h3{margin:0 0 8px;font-size:1.05em;display:flex;flex-wrap:wrap;gap:4px 8px;align-items:center}#pwView .card h3 .sp{flex:1}#pwView .hd .sp,#pwView .lgd .sp,#pwView .note .sp{flex:1}#pwView>*,#pw_body>*{flex-shrink:0}
#pwView .card h3{margin:0 0 8px;font-size:1.05em;display:flex;flex-wrap:wrap;gap:4px 8px;align-items:center}
#pwView .note{color:var(--mut);font-size:.9em;line-height:1.5}
#pwView #pw_tiles{display:grid;grid-template-columns:repeat(5,minmax(0,1fr));gap:10px}
#pwView .ptile .nm{color:var(--mut);display:flex;gap:6px;align-items:baseline}
#pwView .ptile .big{font-size:2.1em;font-weight:700;line-height:1.15;display:flex;align-items:center;gap:8px}
#pwView .gr{display:inline-flex;align-items:center;justify-content:center;min-width:1.7em;height:1.7em;border-radius:6px;font-size:.6em;font-weight:700;border:2px solid var(--pw1);color:var(--txt);background:rgba(210,142,5,.16)}
#pwView .gr.g3{border-color:var(--mut);background:transparent}#pwView .gr.g4{border-color:var(--mut);border-style:dashed;background:transparent}
#pwView .pmini{display:grid;grid-template-columns:auto 1fr auto;gap:2px 6px;align-items:center;font-size:.85em;color:var(--mut);margin-top:4px}
#pwView .pbar{height:7px;border-radius:4px;background:rgba(128,128,128,.22);overflow:hidden}
#pwView .pbar i{display:block;height:100%;border-radius:4px;background:var(--pw1)}
#pwView .pbar.r2 i{background:var(--pw2)}
#pwView #pw_stage{display:grid;grid-template-columns:minmax(0,1.9fr) minmax(320px,1fr);gap:10px}
#pwView #pw_fieldcard{padding:8px;display:flex;flex-direction:column;gap:6px}
#pwView #pw_fbox{position:relative;flex:1 1 auto;min-height:clamp(340px,60vh,680px);border-radius:6px;overflow:hidden}
#pwView #pw_fcv{position:absolute;inset:0;width:100%;height:100%;display:block;touch-action:none;cursor:grab}
#pwView #pw_ftip{position:absolute;display:none;pointer-events:none;background:var(--pop);border:1px solid var(--acc);border-radius:5px;padding:6px 9px;line-height:1.5;white-space:nowrap;box-shadow:0 3px 12px rgba(0,0,0,.35)}
#pwView #pw_ftbl{flex:1 1 0;min-height:clamp(340px,60vh,680px);overflow:auto;display:none}
#pwView table{border-collapse:collapse;width:100%;font-variant-numeric:tabular-nums}
#pwView th,#pwView td{border-bottom:1px solid var(--line);padding:4px 8px;text-align:right;white-space:nowrap}
#pwView th{position:sticky;top:0;background:var(--pop);color:var(--mut)}
#pwView td.l,#pwView th.l{text-align:left}#pwView tr.row{cursor:pointer}#pwView tr.row:hover td{background:rgba(var(--acc-rgb),.08)}
#pwView .lgd{display:flex;flex-wrap:wrap;gap:4px 14px;align-items:center;color:var(--mut);font-size:.9em}
#pwView .lgd .sw{display:inline-block;width:26px;height:10px;vertical-align:middle}
#pwView .hd{display:flex;flex-wrap:wrap;align-items:baseline;gap:4px 10px}
#pwView .hd .n{font-size:1.35em;font-weight:700}
#pwView .pw{display:flex;align-items:center;gap:10px;margin:4px 0}
#pwView .pw .v{font-size:2.5em;font-weight:700;line-height:1;font-variant-numeric:tabular-nums}
#pwView .pw .gr{font-size:1.1em}
#pwView .strow{display:grid;grid-template-columns:4.6em 1fr 2.4em;gap:0 8px;align-items:center;margin-top:7px}
#pwView .strow b{font-variant-numeric:tabular-nums;text-align:right}
#pwView .strow .note{grid-column:2 / 4;font-size:.84em;line-height:1.4}
#pwView .vs{display:grid;grid-template-columns:2.4em 1fr 4.6em 1fr 2.4em;gap:7px 8px;align-items:center}
#pwView .vs .pbar.a{transform:scaleX(-1)}#pwView .vs .c{text-align:center;color:var(--mut)}#pwView .vs b.w{text-decoration:underline;text-underline-offset:3px}
#pwView #pw_row2{display:grid;grid-template-columns:repeat(12,minmax(0,1fr));gap:10px}
#pwView #pw_row2 .card{grid-column:span 4}
#pwView .tug{display:grid;grid-template-columns:3.6em 1fr;gap:5px 8px;align-items:center}
#pwView .tb{position:relative;height:18px;background:linear-gradient(var(--line),var(--line)) center/1px 100% no-repeat}
#pwView .tb i{position:absolute;top:3px;height:12px;border-radius:3px}
#pwView .tb span{position:absolute;top:0;line-height:18px;font-size:.88em;font-variant-numeric:tabular-nums;white-space:nowrap}
#pwView .br{display:flex;gap:2px;height:12px;margin:3px 0 1px}#pwView .br i{display:block;border-radius:3px}
#pwView .rk{display:grid;grid-template-columns:1.6em minmax(5em,8.5em) 1fr 3.6em 4em;gap:3px 8px;align-items:center;font-variant-numeric:tabular-nums}
#pwView .rk span.r{text-align:right}#pwView .rk .k{color:var(--mut);text-align:right}
#pwView #pw_pSec .rk{grid-template-columns:1.6em minmax(6em,11.5em) 1fr 3.6em 4em}#pwView .rk .nm{overflow:hidden;text-overflow:ellipsis;white-space:nowrap;cursor:pointer}#pwView .rk .nm:hover{text-decoration:underline}
#pwView .al{display:grid;grid-template-columns:auto 1fr auto;gap:5px 9px;align-items:center}
#pwView .al .ic{width:1.5em;height:1.5em;border-radius:50%;display:inline-flex;align-items:center;justify-content:center;font-weight:700;border:2px solid #f18a59}
#pwView .al .ic.c{border-color:#dc3c3d}#pwView .al .ic.y{border-color:#fbb315}
#pwView .warn{border-left:3px solid #fbb315}
@media (max-width:1250px){#pwView #pw_tiles{grid-template-columns:repeat(3,minmax(0,1fr))}#pwView #pw_tiles>:last-child{grid-column:span 2}#pwView #pw_stage{grid-template-columns:minmax(0,1fr)}#pwView #pw_row2 .card{grid-column:span 6}}
@media (max-width:700px){#pwView #pw_tiles{grid-template-columns:repeat(2,minmax(0,1fr))}#pwView #pw_row2 .card{grid-column:span 12}#pwView #pw_fbox,#pwView #pw_ftbl{min-height:52vh}#pwView .ptile .big{font-size:1.6em}}`;
var HTML = `  <div class="toolbar"><b data-en="Battle power board">전투력 상황판</b><span class="note" id="pw_asof"></span><span class="sp"></span><button id="pw_go" data-en="Refresh">새로 받기</button></div>
  <div class="card" id="pw_load" style="display:none"><div id="pw_msg"></div><div class="pbar" style="margin-top:6px"><i id="pw_prog" style="width:0"></i></div></div>
  <div id="pw_body" style="display:none">
  <section id="pw_tiles"></section>
  <section id="pw_stage">
    <div class="card" id="pw_fieldcard">
      <div class="toolbar">
        <span class="seg" id="pw_sgView"><button data-v="3d" class="on" data-en="3D field">3D 전장</button><button data-v="tbl" data-en="Table">표</button></span>
        <span class="note" data-en="Weighting">보는 방식</span><span class="seg" id="pw_sgW"><button data-v="short" data-en="Short-term">단기</button><button data-v="bal" class="on" data-en="Balanced">균형</button><button data-v="long" data-en="Long-term">장기</button></span>
        <span class="note" data-en="Height">높이</span><select id="pw_fH"></select>
        <span class="note" data-en="Colour">색</span><select id="pw_fC"></select>
        <span class="sp"></span>
        <button id="pw_zOut">−</button><button id="pw_zIn">＋</button><button id="pw_zHome" data-en="Reset view">처음 시점</button><button id="pw_zSpin" data-en="Auto-rotate">자동 회전</button>
      </div>
      <div id="pw_fbox"><canvas id="pw_fcv"></canvas><div id="pw_ftip"></div></div>
      <div id="pw_ftbl"></div>
      <div class="lgd" id="pw_flgd"></div>
    </div>
    <div class="card" id="pw_unit"></div>
  </section>
  <section id="pw_row2">
    <div class="card" id="pw_pTug"></div><div class="card" id="pw_pSec"></div><div class="card" id="pw_pRank"></div>
    <div class="card" id="pw_pWarn"></div><div class="card warn" id="pw_pTest"></div><div class="card" id="pw_pHow"></div>
  </section>
  </div>
`;
function init(){ READY = true;
  var st = document.createElement("style"); st.textContent = CSS; document.head.appendChild(st);
  var el = document.getElementById("pwView"); el.innerHTML = HTML; if (window.DISPLAY_CONTROLS && DISPLAY_CONTROLS.translate) DISPLAY_CONTROLS.translate(el);
  var o = lsGet("sfm_power_opt", {}); if (PRE[o.w]) WK = o.w; if (HOPT.some(function(x){ return x[0] === o.h; })) F.h = o.h; if (COPT.some(function(x){ return x[0] === o.c; })) F.c = o.c; segSet("sgW", WK);
  function keep(){ lsSet("sfm_power_opt", {w:WK, h:F.h, c:F.c}); }
  bind();
  onseg("sgW", function(v){ WK = v; segSet("sgW", v); keep(); all(); });
  onseg("sgView", function(v){ segSet("sgView", v); $("fbox").style.display = v === "3d" ? "" : "none"; $("ftbl").style.display = v === "tbl" ? "block" : "none"; $("flgd").style.display = v === "3d" ? "" : "none"; if (v === "3d") size(); });
  $("fH").onchange = function(){ F.h = this.value; keep(); legend(); want(); }; $("fC").onchange = function(){ F.c = this.value; keep(); if (W) draw(); legend(); };
  $("zIn").onclick = function(){ TGT = {}; zoom(.9); }; $("zOut").onclick = function(){ TGT = {}; zoom(1.1); };
  $("zHome").onclick = function(){ F.sec = null; var a = HOMECAM; CAM.a = a.a; CAM.p = a.p; TGT = {x:a.x, z:a.z, d:a.d}; drawSec(); want(); };
  $("zSpin").onclick = function(){ F.spin = !F.spin; this.classList.toggle("on", F.spin); want(); };
  $("go").onclick = load;
  document.addEventListener("displaylang", function(){ setTimeout(all, 0); });          // LANG 을 바꾸는 index.html 의 처리 뒤에
  new MutationObserver(function(){ if (!shown()) return; clearTimeout(size.t); size.t = setTimeout(function(){ if (!shown()) return; theme(); size(); if (W) draw(); legend(); }, 30); }).observe(document.documentElement, {attributes:true});
  window.addEventListener("resize", size);
  var c = lsGet(KEEP, null); if (c && c.v === 1 && c.list && c.list.length && c.mk){ FAV = OV.map(function(x){ return x.code; }); try { put(c.list, c.mk, c.t, c.lost || [], c.short || []); } catch(e){ S = []; $("body").style.display = "none"; lsSet(KEEP, null); } } }
window.pwState = function(){ return {cam:CAM, home:HOMECAM, f:F, s:S, by:BY, w:PRE[WK], hmax:HMAX, proj:proj, hit:hitAt, busy:BUSY, hold:HOLD, draw:draw}; };   // 시험에서 읽음
window.pwLoad = function(){ if (!READY) init(); if (S.length){ theme(); size(); want(); } if (Date.now() - AT > 600000) load(); };
})();
