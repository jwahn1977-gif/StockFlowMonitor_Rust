// Display controls - the house standard for every HTML page (skill ui-display-controls, user rule 2026-10-09, 한/EN 2026-10-17):
//   colour mode 색상 (default) / 다크 / 라이트 / RAONX 클래식 (+ accent colour in 색상),
//     RAONX 클래식 (2026-11-28 사용자 'fegate의 스타일은 따라가면서 이름은 raonx classic' -> '클래식 자리 교체'): 옛 '클래식' (Win2000 회색) 자리를
//     바꿈 - 저장된 'classic' · ?display=classic 은 RAONX 클래식으로 읽음. FEGate for Ship 5.0 화면 색 (SVDUI.dll ucColor,
//     출처 = StructAuto 뷰어 'FEGate' 스킨 2026-11-16 · codex\ML\StructAuto_Pro\dev\docs\FEGate_GUI_스타일_분석_20261116.md).
//     FEGate 에서 띄운 화면 (주소 ?from=FEGate, 또는 data-from="fegate") 은 모드를 따로 기억하고 처음 값이 RAONX 클래식.
//   text size  가 [−] [slider] [＋] 100% [↺]   exactly 5 % per step, 70..150 %
//   page width 폭 [−] 100% [＋] [전체폭]         10 % per step, 50..200 % of <main>'s own max-width; 전체폭 = whole window
//   language   [한][EN] (+[中] with data-zh="on")   <html lang> + content swap (below)
// Load it in <head> BEFORE <style>:  <script src="display_controls.js" data-key="myapp_display"></script>
//   data-lang="off"        hide the 한/EN buttons (page has its own language system)
//   data-lang-default="en" first-visit language (default: <html lang>, else ko)
//   data-accent="#3DBCC5"  first accent colour of 색상 mode (default #8b6cf6)
//   data-zh-web="off"      中 without web translation: data-zh / data-zh-title / data-zh-placeholder, else window.DISPLAY_ZH
//                          {English: 中文} (page dictionary, set before translate), else the English text (2026-10-29)
//   data-zh="on"           add the [中] button: shows <div data-only="zh"> blocks / data-zh="…" texts when the page has them,
//                          and web-translates (Google -> MyMemory, internet) whatever Korean text is still visible (2026-10-26)
// Put <span id="displayCtl"></span> in the header (without it a small floating bar is added top-right).
// Colours: use only var(--bg) var(--panel) var(--txt) var(--mut) var(--line) var(--acc) rgba(var(--acc-rgb),a)
// var(--field) var(--fieldtxt); text sizes as calc(14px * var(--fs)).  Settings in localStorage (guarded).
// Language content:
//   long blocks  <div data-only="ko">…</div><div data-only="en">…</div>[<div data-only="zh">…</div>]   (only the chosen one is shown)
//   short text   <b data-en="Save" data-zh="保存">저장</b> · data-en-title="…" · data-en-placeholder="…"  (Korean is the source text)
//   never web-translated: header bar, <code> <pre> <script> <style>, [translate=no]
//   dynamic DOM  DISPLAY_CONTROLS.translate(el) after inserting; listen: document.addEventListener("displaylang", e => e.detail)
(function(){
  "use strict";
  var me = document.currentScript, KEY = (me && me.getAttribute("data-key")) || "display_controls";
  var LANG_ON = !(me && me.getAttribute("data-lang") === "off");
  var ZH_ON = LANG_ON && !!(me && me.getAttribute("data-zh") === "on");
  var ZH_WEB = ZH_ON && !(me && me.getAttribute("data-zh-web") === "off");   // off = no web translation (private screens)
  var MODES = ["color", "dark", "light", "raonx_classic"];
  function okMode(m){ return m === "classic" || m === "fegate" ? "raonx_classic" : m; }   // 옛 '클래식' · 'fegate' 저장값 · 주소

  var LBL = {
    ko: {color: "색상", dark: "다크", light: "라이트", classic: "클래식", raonx_classic: "RAONX 클래식", mode: "화면 색상 모드", acc: "강조 색 (색상 모드)", fs: "가", fsT: "글씨 크기 — 한 번에 5%",
         fd: "글씨 작게 (5%)", fu: "글씨 크게 (5%)", fv: "누르면 100%", fr: "100% 로", pw: "폭", pwT: "화면 폭 — 한 번에 10%", pd: "좁게 (10%)",
         pv: "누르면 기본 폭", pu: "넓게 (10%)", full: "전체폭", fullT: "창 전체 폭 / 되돌리기", all: "전체", langT: "언어 — 한국어 / English"},
    en: {color: "Color", dark: "Dark", light: "Light", classic: "Classic", raonx_classic: "RAONX Classic", mode: "Color mode", acc: "Accent color", fs: "A", fsT: "Text size — 5% per step",
         fd: "Smaller (5%)", fu: "Larger (5%)", fv: "Click for 100%", fr: "Reset to 100%", pw: "Width", pwT: "Page width — 10% per step", pd: "Narrower (10%)",
         pv: "Click for default width", pu: "Wider (10%)", full: "Full", fullT: "Full window width / restore", all: "Full", langT: "Language — 한국어 / English"},
    zh: {color: "彩色", dark: "深色", light: "浅色", classic: "经典", raonx_classic: "RAONX 经典", mode: "颜色模式", acc: "强调色", fs: "字", fsT: "字号 — 每次 5%",
         fd: "缩小 (5%)", fu: "放大 (5%)", fv: "点击恢复 100%", fr: "恢复 100%", pw: "宽度", pwT: "页面宽度 — 每次 10%", pd: "变窄 (10%)",
         pv: "点击恢复默认宽度", pu: "变宽 (10%)", full: "全宽", fullT: "窗口全宽 / 还原", all: "全宽", langT: "语言 — 한국어 / English / 中文",
         busy: "网页翻译中", fail: "网页翻译失败 (需要联网) - 显示韩文原文"}};
  LBL.ko.langT = ZH_ON ? "언어 — 한국어 / English / 中文 (중국어는 들어 있는 번역문, 없으면 웹 번역)" : LBL.ko.langT;
  LBL.en.langT = ZH_ON ? "Language — 한국어 / English / 中文 (Chinese: built-in text, else web translation)" : LBL.en.langT;
  var root = document.documentElement;
  function okLang(l){ l = String(l || "").slice(0, 2); return l === "en" ? "en" : l === "zh" && ZH_ON ? "zh" : "ko"; }
  var defLang = okLang((me && me.getAttribute("data-lang-default")) || root.getAttribute("lang") || "ko");
  // data-accent="#3DBCC5" = 처음 강조 색 (2026-12-08, 흐름도 v3 — 색상 모드의 기본 색을 그 화면 고유 색으로). 없으면 #8b6cf6
  var ACC0 = ((me && me.getAttribute("data-accent")) || "").match(/^#[0-9a-fA-F]{6}$/) ? me.getAttribute("data-accent") : "#8b6cf6";
  var ST = {mode: "color", mode_fg: "raonx_classic", fs: 100, pw: 100, full: false, accent: ACC0, lang: defLang};
  // FEGate 에서 띄운 창 (2026-11-28): 모드를 mode_fg 에 따로 기억 (처음 = RAONX 클래식) - 평소 창의 모드는 그대로
  var FROM_FG = false;
  try { FROM_FG = /^fegate$/i.test(new URLSearchParams(window.location.search).get("from") || "") ||
                  /^fegate$/i.test((me && me.getAttribute("data-from")) || ""); } catch(e){}
  function clampFs(v){ v = Math.round((+v || 100) / 5) * 5; return Math.max(70, Math.min(150, v)); }
  function clampPw(v){ v = Math.round((+v || 100) / 10) * 10; return Math.max(50, Math.min(200, v)); }
  function okHex(s){ return /^#[0-9a-fA-F]{6}$/.test(s || "") ? s : null; }
  try { var s = JSON.parse(window.localStorage.getItem(KEY) || "null");
    if(s && typeof s === "object"){ if(MODES.indexOf(okMode(s.mode)) >= 0) ST.mode = okMode(s.mode);
      if(MODES.indexOf(okMode(s.mode_fg)) >= 0) ST.mode_fg = okMode(s.mode_fg);
      if(s.fs) ST.fs = clampFs(s.fs);
      if(s.pw) ST.pw = clampPw(s.pw); ST.full = !!s.full; if(okHex(s.accent)) ST.accent = s.accent;
      if(LANG_ON && s.lang) ST.lang = okLang(s.lang); } } catch(e){}
  // 문서용 캡처 (2026-10-26): 주소에 ?display=light (dark · color · classic) [&lang=en] -> 저장된 설정을 무시하고 기본 크기로, 저장하지 않음
  var DOC = null;
  try { var qp = new URLSearchParams(window.location.search); DOC = okMode(qp.get("display"));
    if(MODES.indexOf(DOC) >= 0){ ST = {mode: DOC, mode_fg: DOC, fs: 100, pw: 100, full: false, accent: ACC0,
      lang: qp.get("lang") ? okLang(qp.get("lang")) : defLang}; } else DOC = null; } catch(e){ DOC = null; }
  function save(){ if(DOC) return; try { window.localStorage.setItem(KEY, JSON.stringify(ST)); } catch(e){} }
  function L(){ return LBL[okLang(root.getAttribute("lang"))]; }
  function M(){ return FROM_FG ? ST.mode_fg : ST.mode; }             // 지금 화면에 쓰는 모드

  var T = {
    dark:    "--bg:#0f1722;--panel:#172334;--txt:#e6eef5;--mut:#9fb3c8;--line:rgba(255,255,255,.14);--acc:#3EBEC7;--acc-rgb:62,190,199;--field:rgba(0,0,0,.28);--fieldtxt:#fff;",
    light:   "--bg:#f2f5f8;--panel:#ffffff;--txt:#1f2d3a;--mut:#5b6b7c;--line:#d3dbe3;--acc:#01679A;--acc-rgb:1,103,154;--field:#ffffff;--fieldtxt:#1f2d3a;",
    color:   "--bg:#0b1630;--panel:rgba(255,255,255,.06);--txt:#eef1fb;--mut:#a9b3d6;--line:rgba(255,255,255,.15);--field:rgba(0,0,0,.28);--fieldtxt:#fff;",
    // RAONX 클래식 = FEGate for Ship 5.0 실제 화면 실측 (2026-11-28, 그림 픽셀): 창 #f0f0f0 · 목록 #fff 테두리 #7a7a7a · 입력칸 테두리 #848484 ·
    // 단추 #e6e6e6 + #7f9db9 · 줄 단추 #d9e3eb · 눌린 단추 #c0e5fb→#9cbfd1 굵게 + #696969 · 칸 머리 #c5d3e1 · 칸 제목 띠 #485880→#6c84c1 흰 글씨 ·
    // 탭 #ffffff→#c8c8c8 / 고른 탭 #7397c3→#55708f 흰 굵게 · accept #cad1df · cancel #e4a6a0 · 도구 · 메뉴 줄 바탕 #f1f4fb (세로 띠 #fafafd→#d8dde8 은 아이콘 묶음 상자 안에만) · 상태 #d7dfeb · 고른 줄 #0000d0
    raonx_classic: "--bg:#f0f0f0;--panel:#f0f0f0;--txt:#000;--mut:#4a4a4a;--line:#a0a0a0;--acc:#0000d0;--acc-rgb:0,0,208;--field:#ffffff;--fieldtxt:#000;" +
      "--rc-bd:#7f9db9;--rc-btn:#e6e6e6;--rc-btn2:#d9e3eb;--rc-hover:#dce8f6;--rc-push:linear-gradient(180deg,#c0e5fb,#9cbfd1);--rc-push-bd:#696969;" +
      "--rc-yellow:linear-gradient(180deg,#fbe68d,#d1bf6d);--rc-head:#c5d3e1;--rc-title:linear-gradient(90deg,#485880,#6c84c1);" +
      "--rc-tab:linear-gradient(180deg,#ffffff,#c8c8c8);--rc-tab-on:linear-gradient(180deg,#7397c3,#55708f);--rc-tab-bd:#b4b4b4;--rc-ok:#cad1df;--rc-no:#e4a6a0;" +
      "--rc-list-bd:#7a7a7a;--rc-input-bd:#848484;--rc-tool:#f1f4fb;--rc-toolgroup:linear-gradient(180deg,#fafafd,#d8dde8);--rc-toolgroup-bd:#b5bece;--rc-menu:#f1f4fb;--rc-status:#d7dfeb;--rc-sel:#0000d0;"
  };
  // RAONX 클래식 부품 모양 - :where() 로 약하게 (특이도 0): 각 화면이 정한 모양이 있으면 그것이 이기고, 없는 곳만 FEGate 모양
  var W = ':where(:root[data-display="raonx_classic"])';
  var RC = W + " body{font-family:Arial,'Malgun Gothic',sans-serif}" +
    "\n" + W + " :is(button,select,textarea,input:not([type=checkbox]):not([type=radio]):not([type=range]):not([type=color])){border-radius:0}" +
    "\n" + W + " button{background:var(--rc-btn);color:#000;border:1px solid var(--rc-bd)}" +
    "\n" + W + " button:hover:not(:disabled){background:var(--rc-hover)}" +
    "\n" + W + " :is(button.on,button.active,button[aria-pressed=true],button:active:not(:disabled)){background:var(--rc-push);border:1px solid var(--rc-push-bd);box-shadow:inset 1px 1px 0 #a0a0a0;color:#000;font-weight:700}" +
    "\n" + W + " :is(button.pri,button.primary){background:var(--rc-ok);color:#000;font-weight:700}" +
    "\n" + W + " :is(input,textarea){background:#fff;color:#000;border:1px solid var(--rc-input-bd)}" +
    "\n" + W + " select{background:#fff;color:#000;border:1px solid var(--rc-bd)}" +
    "\n" + W + " :is(input[type=checkbox],input[type=radio],input[type=range]){accent-color:var(--rc-sel)}" +
    "\n" + W + " :is(th,thead td){background:var(--rc-head);color:#000}" +
    "\n" + W + " header{background:var(--rc-tool);border-bottom:2px solid #f8f8f8}" +
    "\n" + W + " :is([role=tab],.tab){background:var(--rc-tab);border:1px solid var(--rc-tab-bd);border-bottom:0;color:#000}" +
    "\n" + W + " :is([role=tab][aria-selected=true],.tab.on,.tab.active){background:var(--rc-tab-on);color:#fff;font-weight:700}" +
    "\n" + W + " :is(footer,.statusbar,.status-bar){background:var(--rc-status);border-top:1px solid #a0b0c4}" +
    "\n" + W + " ::selection{background:var(--rc-sel);color:#fff}";
  var R = function(m){ return ':root[data-display="' + m + '"]'; };
  var CSS = MODES.map(function(m){ return R(m) + "{" + T[m] + "}"; }).join("\n") +
    "\n:root{background:var(--bg)} body{min-height:100vh}" +
    "\nheader{--fs:1;font-size:14px} header dialog, header .modal{--fs:var(--fs-page,1)}" +   // the header keeps a fixed size
    "\n" + R("color") + " body{background:radial-gradient(1100px 560px at 12% -10%,rgba(var(--acc-rgb),.30),transparent 60%),var(--bg)}" +
    "\n" + RC +
    "\n:root[lang|=en] [data-only=ko], :root:not([lang|=en]) [data-only=en], :root:not([lang|=zh]) [data-only=zh]," +   // language blocks
    " :root[lang|=zh].zh-doc [data-only=ko]{display:none !important}" +                                       // zh: built-in blocks if any
    "\n.dcx .zhs{font-size:11px;color:var(--mut)}" +
    "\n.dcx{display:inline-flex;align-items:center;gap:6px;flex-wrap:wrap;color:var(--mut);font-size:calc(12px * var(--fs))}" +
    "\n.dcx.float{position:fixed;top:8px;right:10px;z-index:9999;background:var(--panel);border:1px solid var(--line);border-radius:10px;padding:4px 8px}" +
    "\n.dcx select,.dcx button{font:inherit;color:var(--txt);background:var(--field);border:1px solid var(--line);border-radius:6px;padding:2px 6px;cursor:pointer;min-width:24px}" +
    "\n.dcx button:hover{border-color:var(--acc)} .dcx button:disabled{opacity:.4;cursor:default} .dcx button.on{border-color:var(--acc);background:rgba(var(--acc-rgb),.22)}" +
    "\n.dcx .g{display:inline-flex;align-items:center;gap:3px;padding-left:6px;border-left:1px solid var(--line)}" +
    "\n.dcx input[type=range]{width:96px;accent-color:var(--acc)} .dcx input[type=color]{width:26px;height:22px;padding:0;border:1px solid var(--line);border-radius:5px}" +
    "\n.dcx b{min-width:3.1em;text-align:center;color:var(--txt);cursor:pointer;font-weight:600}";
  var st = document.createElement("style"); st.textContent = CSS; (document.head || root).appendChild(st);

  // ---- language: swap short texts (data-en · data-en-title · data-en-placeholder); Korean original kept in data-ko*
  // 中文 without web translation (2026-10-29): data-zh* attributes, else the page dictionary window.DISPLAY_ZH {English: 中文},
  // else (data-zh-web="off") the English text - nothing leaves the PC. null = keep Korean (web translation fills it in later)
  function zhOf(n, attr, enText){
    if(n.hasAttribute(attr)) return n.getAttribute(attr);
    var d = window.DISPLAY_ZH;
    if(d && enText != null && Object.prototype.hasOwnProperty.call(d, enText)) return d[enText];
    return ZH_WEB ? null : enText;
  }
  function translate(el){
    if(!LANG_ON) return;
    var en = ST.lang === "en", zh = ST.lang === "zh", scope = el || document;
    var list = scope.querySelectorAll ? scope.querySelectorAll("[data-en],[data-en-title],[data-en-placeholder]") : [];
    for(var i = 0; i < list.length; i++){
      var n = list[i];
      if(n.hasAttribute("data-en")){
        if(!n.hasAttribute("data-ko")) n.setAttribute("data-ko", n.innerHTML);
        var z = zh ? zhOf(n, "data-zh", n.getAttribute("data-en")) : null;
        n.innerHTML = en ? n.getAttribute("data-en") : z != null ? z : n.getAttribute("data-ko");
      }
      [["data-en-title", "data-ko-title", "title", "data-zh-title"], ["data-en-placeholder", "data-ko-placeholder", "placeholder", "data-zh-placeholder"]].forEach(function(a){
        if(!n.hasAttribute(a[0])) return;
        if(!n.hasAttribute(a[1])) n.setAttribute(a[1], n.getAttribute(a[2]) || "");
        var z = zh ? zhOf(n, a[3], n.getAttribute(a[0])) : null;
        n.setAttribute(a[2], en ? n.getAttribute(a[0]) : z != null ? z : n.getAttribute(a[1]));
      });
    }
  }

  // ---- 中文 web translation: visible Korean text nodes (outside the bar, code, pre) -> zh-CN, originals restored on leaving
  var ZORIG = [], ZRUN = 0, HANGUL = /[\uac00-\ud7a3]/, ZCK = KEY + "_zh";
  var ZCACHE = {}; try { ZCACHE = JSON.parse(window.localStorage.getItem(ZCK) || "{}") || {}; } catch(e){ ZCACHE = {}; }
  function zhStatus(t){ if(UI && UI.zhs) UI.zhs.textContent = t || ""; }
  function zhNodes(){
    var out = [], w = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT, {acceptNode: function(n){
      var p = n.parentElement;
      if(!p || !HANGUL.test(n.nodeValue) || p.closest(".dcx, code, pre, script, style, [translate=no]")) return NodeFilter.FILTER_REJECT;
      return p.offsetParent !== null || p.tagName === "TITLE" ? NodeFilter.FILTER_ACCEPT : NodeFilter.FILTER_REJECT; }});
    while(w.nextNode()) out.push(w.currentNode);
    return out;
  }
  function gtx(text){
    return fetch("https://translate.googleapis.com/translate_a/single?client=gtx&sl=ko&tl=zh-CN&dt=t&q=" + encodeURIComponent(text))
      .then(function(r){ if(!r.ok) throw new Error("gtx " + r.status); return r.json(); })
      .then(function(j){ return (j[0] || []).map(function(x){ return x[0]; }).join(""); })
      .catch(function(){
        return fetch("https://api.mymemory.translated.net/get?q=" + encodeURIComponent(text) + "&langpair=ko|zh-CN")
          .then(function(r){ return r.json(); }).then(function(j){ var t = j && j.responseData && j.responseData.translatedText; if(!t) throw new Error("mym"); return t; });
      });
  }
  function zhWeb(on){
    var run = ++ZRUN;
    if(!on){ ZORIG.forEach(function(x){ x[0].nodeValue = x[1]; }); ZORIG = []; zhStatus(""); return; }
    var nodes = zhNodes(), todo = [];
    nodes.forEach(function(n){ var k = n.nodeValue.trim(); ZORIG.push([n, n.nodeValue]);
      if(ZCACHE[k]) n.nodeValue = n.nodeValue.replace(k, ZCACHE[k]); else todo.push(n); });
    if(!todo.length){ zhStatus(""); return; }
    var batches = [], cur = [], len = 0;                       // 한 번에 약 1500 자 (줄바꿈으로 묶고 줄 수가 맞으면 나눔)
    todo.forEach(function(n){ var k = n.nodeValue.trim().replace(/\s*\n\s*/g, " ");
      if(len + k.length > 1500 && cur.length){ batches.push(cur); cur = []; len = 0; } cur.push([n, k]); len += k.length + 1; });
    if(cur.length) batches.push(cur);
    var done = 0, failed = false;
    zhStatus(L().busy ? L().busy + " 0/" + todo.length : "");
    function one(b){
      return gtx(b.map(function(x){ return x[1]; }).join("\n")).then(function(t){
        var parts = t.split("\n");
        if(parts.length !== b.length) return Promise.all(b.map(function(x){ return gtx(x[1]).then(function(y){ return [x, y]; }); }))
          .then(function(rs){ rs.forEach(function(r){ ZCACHE[r[0][1]] = r[1]; }); });
        b.forEach(function(x, i){ ZCACHE[x[1]] = parts[i]; });
      }).then(function(){
        if(run !== ZRUN) return;
        b.forEach(function(x){ var k = x[0].nodeValue.trim(); var v = ZCACHE[k.replace(/\s*\n\s*/g, " ")]; if(v) x[0].nodeValue = x[0].nodeValue.replace(k, v); });
        done += b.length; zhStatus(L().busy + " " + done + "/" + todo.length);
      }).catch(function(){ failed = true; });
    }
    var i = 0;
    function next(){ if(run !== ZRUN) return Promise.resolve(); if(i >= batches.length) return Promise.resolve(); return one(batches[i++]).then(next); }
    Promise.all([next(), next(), next()]).then(function(){
      if(run !== ZRUN) return;
      zhStatus(failed ? L().fail : "");
      try { window.localStorage.setItem(ZCK, JSON.stringify(ZCACHE)); } catch(e){}
    });
  }

  var MAIN = null, BASE = null, UI = null, lastLang = null;
  function rgb(h){ return [1, 3, 5].map(function(i){ return parseInt(h.substr(i, 2), 16); }); }
  function apply(){
    root.setAttribute("data-display", M());
    root.style.setProperty("--fs", String(ST.fs / 100));
    root.style.setProperty("--fs-page", String(ST.fs / 100));
    if(M() === "color"){ root.style.setProperty("--acc", ST.accent); root.style.setProperty("--acc-rgb", rgb(ST.accent).join(",")); }
    else { root.style.removeProperty("--acc"); root.style.removeProperty("--acc-rgb"); }
    // 2026-12-03: 펼친 목록 상자 · 스크롤 막대 · 날짜 고르기 같은 운영체제가 그리는 부품도 모드를 따르게 (다크에서 회색 바탕 + 흰 글씨로 안 보였음)
    root.style.colorScheme = (M() === "light" || M() === "raonx_classic") ? "light" : "dark";
    if(document.head && !document.getElementById("dcScheme")){
      var sc = document.createElement("style"); sc.id = "dcScheme";
      sc.textContent = "select option,select optgroup{background-color:Canvas;color:CanvasText}";
      document.head.appendChild(sc);
    }
    if(LANG_ON) root.setAttribute("lang", ST.lang);
    if(!MAIN && document.body){
      MAIN = document.querySelector("body > main") || document.querySelector("[data-pagewidth]");
      if(MAIN){ var mw = getComputedStyle(MAIN).maxWidth; BASE = /px$/.test(mw) ? parseFloat(mw) : null; }
    }
    if(MAIN){
      MAIN.style.maxWidth = ST.full ? "none" : BASE ? Math.round(BASE * ST.pw / 100) + "px" : ST.pw < 100 ? ST.pw + "%" : "";
      MAIN.style.marginLeft = MAIN.style.marginRight = "auto";
    }
    if(UI){
      UI.sel.value = M(); UI.col.hidden = M() !== "color"; UI.col.value = ST.accent;
      UI.rng.value = String(ST.fs); UI.fv.textContent = ST.fs + "%"; UI.fd.disabled = ST.fs <= 70; UI.fu.disabled = ST.fs >= 150;
      UI.pv.textContent = ST.full ? L().all : ST.pw + "%"; UI.pd.disabled = !ST.full && ST.pw <= 50; UI.pu.disabled = !ST.full && ST.pw >= 200;
      UI.full.className = ST.full ? "on" : "";
      if(UI.ko){ UI.ko.className = ST.lang === "ko" ? "on" : ""; UI.en.className = ST.lang === "en" ? "on" : ""; }
      if(UI.zh) UI.zh.className = ST.lang === "zh" ? "on" : "";
    }
    if(LANG_ON && document.body && lastLang !== ST.lang){
      var first = lastLang === null; lastLang = ST.lang; translate();
      if(ZH_ON){ if(document.querySelector("[data-only=zh]")) root.classList.add("zh-doc"); if(ZH_WEB) zhWeb(ST.lang === "zh"); }
      if(UI && !first) build();   // relabel the bar itself
      try { document.dispatchEvent(new CustomEvent("displaylang", {detail: ST.lang})); } catch(e){}
      if(window.onDisplayLang) window.onDisplayLang(ST.lang);
    }
  }
  function set(k, v){ if(k === "mode" && FROM_FG) k = "mode_fg"; ST[k] = v; save(); apply(); }
  function build(){
    var host = document.getElementById("displayCtl");
    if(!host){ host = document.querySelector(".dcx.float"); }
    if(!host){ host = document.createElement("span"); host.className = "float"; document.body.appendChild(host); }
    host.classList.add("dcx");
    var X = L();
    host.innerHTML = '<select title="' + X.mode + '">' + MODES.map(function(m){ return '<option value="' + m + '">' + X[m] + '</option>'; }).join("") + '</select>' +
      '<input type="color" title="' + X.acc + '" hidden>' +
      '<span class="g" title="' + X.fsT + '">' + X.fs + '<button data-k="fd" title="' + X.fd + '">−</button><input type="range" min="70" max="150" step="5">' +
      '<button data-k="fu" title="' + X.fu + '">＋</button><b data-k="fv" title="' + X.fv + '">100%</b><button data-k="fr" title="' + X.fr + '">↺</button></span>' +
      '<span class="g" title="' + X.pwT + '">' + X.pw + '<button data-k="pd" title="' + X.pd + '">−</button><b data-k="pv" title="' + X.pv + '">100%</b>' +
      '<button data-k="pu" title="' + X.pu + '">＋</button><button data-k="full" title="' + X.fullT + '">' + X.full + '</button></span>' +
      (LANG_ON ? '<span class="g" title="' + X.langT + '"><button data-k="ko" lang="ko">한</button><button data-k="en" lang="en">EN</button>' +
        (ZH_ON ? '<button data-k="zh" lang="zh">中</button><span class="zhs" data-k="zhs"></span>' : '') + '</span>' : '');
    var g = function(k){ return host.querySelector('[data-k="' + k + '"]'); };
    UI = {sel: host.querySelector("select"), col: host.querySelector("input[type=color]"), rng: host.querySelector("input[type=range]"),
          fd: g("fd"), fu: g("fu"), fv: g("fv"), fr: g("fr"), pd: g("pd"), pu: g("pu"), pv: g("pv"), full: g("full"), ko: g("ko"), en: g("en"),
          zh: g("zh"), zhs: g("zhs")};
    UI.sel.onchange = function(){ set("mode", UI.sel.value); };
    UI.col.oninput = function(){ if(okHex(UI.col.value)) set("accent", UI.col.value); };
    UI.rng.oninput = function(){ set("fs", clampFs(UI.rng.value)); };
    UI.fd.onclick = function(){ set("fs", clampFs(ST.fs - 5)); };
    UI.fu.onclick = function(){ set("fs", clampFs(ST.fs + 5)); };
    UI.fv.onclick = UI.fr.onclick = function(){ set("fs", 100); };
    UI.pd.onclick = function(){ ST.full = false; set("pw", clampPw(ST.pw - 10)); };
    UI.pu.onclick = function(){ ST.full = false; set("pw", clampPw(ST.pw + 10)); };
    UI.pv.onclick = function(){ ST.full = false; set("pw", 100); };
    UI.full.onclick = function(){ set("full", !ST.full); if(window.onDisplayFull) window.onDisplayFull(ST.full); };
    if(UI.ko){ UI.ko.onclick = function(){ set("lang", "ko"); }; UI.en.onclick = function(){ set("lang", "en"); }; }
    if(UI.zh) UI.zh.onclick = function(){ set("lang", "zh"); };
    apply();
  }
  apply();
  if(document.readyState === "loading") document.addEventListener("DOMContentLoaded", build); else build();
  window.DISPLAY_CONTROLS = {get: function(){ var o = JSON.parse(JSON.stringify(ST)); o.shown = M(); o.from_fegate = FROM_FG; return o; },
                             set: set, relabel: build, translate: translate};
})();
