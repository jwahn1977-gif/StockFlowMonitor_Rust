// WebView2 창 점검 (개발용): 디버깅 포트로 붙어 화면 안 JS 를 실행하고 화면 그림을 찍는다.
// 사용: node cdp_check.mjs <포트> eval "<JS 식>"        → 결과 JSON 출력 (Promise 는 기다림)
//       node cdp_check.mjs <포트> shot <png 경로> [배율]  → 창 화면 그림 (배율 2.4 = 4K 폭 근처)
//       node cdp_check.mjs <포트> logs <초>               → 그동안의 콘솔 · 예외 출력
//       node cdp_check.mjs <포트> reloadlogs <초>         → 화면을 다시 읽고 시작 때의 콘솔 · 예외까지 출력
import fs from "node:fs";

const [port, cmd, arg, arg2] = process.argv.slice(2);
const list = await (await fetch(`http://127.0.0.1:${port}/json`)).json();
const page = list.find((t) => t.type === "page");
if (!page) { console.error("창을 찾지 못함", list); process.exit(2); }
const ws = new WebSocket(page.webSocketDebuggerUrl);
await new Promise((r, j) => { ws.onopen = r; ws.onerror = j; });
let id = 0;
const wait = new Map();
const events = [];
ws.onmessage = (m) => {
  const d = JSON.parse(m.data);
  if (d.id && wait.has(d.id)) { wait.get(d.id)(d); wait.delete(d.id); } else if (d.method) events.push(d);
};
const send = (method, params = {}) => new Promise((r) => { const k = ++id; wait.set(k, r); ws.send(JSON.stringify({ id: k, method, params })); });

if (cmd === "eval") {
  const r = await send("Runtime.evaluate", { expression: arg, awaitPromise: true, returnByValue: true });
  console.log(JSON.stringify(r.result?.result?.value ?? r.result?.exceptionDetails ?? r, null, 0));
} else if (cmd === "shot") {
  const scale = Number(arg2 || 1);
  const m = await send("Runtime.evaluate", { expression: "[innerWidth, innerHeight]", returnByValue: true });
  const [w, h] = m.result.result.value;
  const r = await send("Page.captureScreenshot", { format: "png", captureBeyondViewport: false, clip: { x: 0, y: 0, width: w, height: h, scale } });
  fs.writeFileSync(arg, Buffer.from(r.result.data, "base64"));
  console.log(JSON.stringify({ file: arg, css: [w, h], scale }));
} else if (cmd === "logs" || cmd === "reloadlogs") {
  await send("Runtime.enable");
  await send("Log.enable");
  if (cmd === "reloadlogs") await send("Page.reload", { ignoreCache: true }); // 시작 때 나는 오류까지 받기
  await new Promise((r) => setTimeout(r, Number(arg || 5) * 1000));
  for (const e of events) {
    if (e.method === "Runtime.consoleAPICalled") console.log("console." + e.params.type, e.params.args.map((a) => a.value ?? a.description).join(" "));
    else if (e.method === "Runtime.exceptionThrown") console.log("예외", e.params.exceptionDetails.exception?.description ?? e.params.exceptionDetails.text);
    else if (e.method === "Log.entryAdded") console.log("log." + e.params.entry.level, e.params.entry.text);
  }
}
ws.close();
