// Takes pictures and timings of the built site in headless Chrome, with no packages.
// node tools/shoot.mjs --out work/shots/01 --query "film=1" --size 1920x1080 --marks all
// node tools/shoot.mjs --out work/shots/01 --query "" --size 390x844 --wait 2500
// node tools/shoot.mjs --out work/shots/01 --query "film=1" --perf 12      (real time, frame times only)
// node tools/shoot.mjs --out film/frames --query "film=1" --frames 30      (every frame, for the video)
import { spawn } from "node:child_process";
import { createServer } from "node:http";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { extname, join, normalize, resolve } from "node:path";

const arg = (name, fallback) => { const i = process.argv.indexOf("--" + name); return i < 0 ? fallback : process.argv[i + 1]; };
const root = resolve(arg("root", "web/dist"));
const out = resolve(arg("out", "work/shots/tmp"));
const [width, height] = arg("size", "1920x1080").split("x").map(Number);
const tag = arg("tag", `${width}x${height}`);
const chrome = ["C:/Program Files/Google/Chrome/Application/chrome.exe", "/usr/bin/google-chrome", "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"].find(existsSync);
const types = { ".html": "text/html; charset=utf-8", ".js": "text/javascript", ".css": "text/css", ".json": "application/json", ".wasm": "application/wasm", ".svg": "image/svg+xml", ".woff2": "font/woff2", ".png": "image/png" };
mkdirSync(out, { recursive: true });

const server = createServer((req, res) => {
  const path = normalize(decodeURIComponent(new URL(req.url, "http://x").pathname)).replace(/^[\\/]+/, "") || "index.html";
  const file = join(root, path);
  if (!file.startsWith(root) || !existsSync(file)) { res.writeHead(404).end(); return; }
  res.writeHead(200, { "content-type": types[extname(file)] ?? "application/octet-stream" }).end(readFileSync(file));
});
await new Promise((ok) => server.listen(0, "127.0.0.1", ok));
const port = server.address().port;

const profile = mkdtempSync(join(tmpdir(), "shot-"));
const proc = spawn(chrome, ["--headless=new", "--remote-debugging-port=0", `--user-data-dir=${profile}`, "--no-first-run", "--hide-scrollbars", "--mute-audio", `--window-size=${width},${height}`, "about:blank"], { stdio: ["ignore", "ignore", "pipe"] });
const endpoint = await new Promise((ok, bad) => {
  let text = "";
  proc.stderr.on("data", (d) => { text += d; const m = text.match(/ws:\/\/\S+/); if (m) ok(m[0]); });
  setTimeout(() => bad(new Error("Chrome did not start: " + text.slice(0, 400))), 20000);
});
const ws = new WebSocket(endpoint);
await new Promise((ok) => (ws.onopen = ok));
let next = 1; const waiting = new Map(); const log = [];
ws.onmessage = ({ data }) => {
  const m = JSON.parse(data);
  if (m.id) { const w = waiting.get(m.id); waiting.delete(m.id); m.error ? w.bad(new Error(JSON.stringify(m.error))) : w.ok(m.result); return; }
  if (m.method === "Runtime.consoleAPICalled" && ["error", "warning"].includes(m.params.type)) log.push(`${m.params.type}: ${m.params.args.map((a) => a.value ?? a.description).join(" ").slice(0, 400)}`);
  if (m.method === "Runtime.exceptionThrown") log.push("exception: " + (m.params.exceptionDetails.exception?.description ?? m.params.exceptionDetails.text).slice(0, 600));
  if (m.method === "Log.entryAdded" && m.params.entry.level === "error") log.push("log: " + m.params.entry.text + " " + (m.params.entry.url ?? ""));
};
const raw = (method, params, sessionId) => new Promise((ok, bad) => { const id = next++; waiting.set(id, { ok, bad }); ws.send(JSON.stringify({ id, method, params, sessionId })); });
const { targetId } = await raw("Target.createTarget", { url: "about:blank" });
const { sessionId } = await raw("Target.attachToTarget", { targetId, flatten: true });
const send = (method, params = {}) => raw(method, params, sessionId);
const run = async (expression) => { const r = await send("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true }); if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description ?? r.exceptionDetails.text); return r.result.value; };
const sleep = (ms) => new Promise((ok) => setTimeout(ok, ms));
const shot = async (name, quality) => {
  const { data } = await send("Page.captureScreenshot", quality ? { format: "jpeg", quality } : { format: "png" });
  const file = join(out, `${name}.${quality ? "jpg" : "png"}`); writeFileSync(file, Buffer.from(data, "base64")); return file;
};

const result = { query: arg("query", ""), size: `${width}x${height}` };
try {
  await Promise.all(["Page.enable", "Runtime.enable", "Log.enable"].map((m) => send(m)));
  await send("Emulation.setDeviceMetricsOverride", { width, height, deviceScaleFactor: Number(arg("dpr", "1")), mobile: width < 700 });
  if (process.argv.includes("--still")) await send("Emulation.setEmulatedMedia", { features: [{ name: "prefers-reduced-motion", value: "reduce" }] });
  const started = Date.now();
  await send("Page.navigate", { url: `http://127.0.0.1:${port}/?${result.query}${arg("hash", "") ? "#" + arg("hash", "") : ""}` });
  let film = result.query.includes("film=1") && !process.argv.includes("--plain");
  if (film) { let i = 0; for (; i < 100 && !(await run("Boolean(window.shutoutFilm?.ready)").catch(() => false)); i++) await sleep(100); if (i === 100) { film = false; result.note = "no window.shutoutFilm; plain screenshot"; } }
  if (!film) await sleep(Number(arg("wait", "2500")));
  result.ready_ms = Date.now() - started;
  result.gpu = await run(`(() => { const g = document.createElement("canvas").getContext("webgl2"); if (!g) return "no webgl2"; const e = g.getExtension("WEBGL_debug_renderer_info"); return e ? g.getParameter(e.UNMASKED_RENDERER_WEBGL) : "unknown"; })()`);
  const script = arg("run", ""); if (script) { result.run = await run(readFileSync(script, "utf8")); await sleep(Number(arg("wait", "800"))); }
  if (arg("perf", "")) {
    result.perf = await run(`new Promise((done) => { const t = []; let last = performance.now(), end = last + ${Number(arg("perf"))} * 1000; window.shutoutFilm?.play?.(); const f = (n) => { t.push(n - last); last = n; n < end ? requestAnimationFrame(f) : (t.sort((a, b) => a - b), done({ frames: t.length, median_ms: t[t.length >> 1], p95_ms: t[Math.floor(t.length * .95)], worst_ms: t.at(-1), over_50ms: t.filter((x) => x > 50).length })); }; requestAnimationFrame(f); })`);
  } else if (arg("frames", "")) {
    const fps = Number(arg("frames")), total = await run("window.shutoutFilm.duration"), from = Number(arg("from", "0")), to = Math.min(total, Number(arg("to", "1e9")));
    for (let k = Math.round(from * fps); k / fps < to; k++) { await run(`window.shutoutFilm.seek(${k / fps})`); await shot(String(k).padStart(6, "0"), 95); }
    result.frames = { fps, from, to };
  } else if (film && arg("marks", "all") === "all") {
    const marks = await run("window.shutoutFilm.marks"); result.marks = marks;
    for (const [name, t] of Object.entries(marks)) { await run(`window.shutoutFilm.seek(${t})`); await sleep(120); await shot(`${tag}-${String(Math.round(t * 10)).padStart(4, "0")}-${name}`); }
  } else if (film) {
    for (const t of arg("marks").split(",").map(Number)) { await run(`window.shutoutFilm.seek(${t})`); await sleep(120); await shot(`${tag}-${String(Math.round(t * 10)).padStart(4, "0")}`); }
  } else {
    const steps = Number(arg("scroll", "0"));
    for (let i = 0; i <= steps; i++) { if (i) { await run(`window.scrollTo(0, ${i} * innerHeight * ${Number(arg("step", "0.9"))})`); await sleep(500); } await shot(`${tag}-page-${String(i).padStart(2, "0")}`); }
  }
} catch (error) { result.error = String(error.message ?? error); }
result.console = log;
writeFileSync(join(out, `${tag}${arg("perf", "") ? "-perf" : ""}.json`), JSON.stringify(result, null, 1));
console.log(JSON.stringify(result, null, 1));
ws.close(); proc.kill(); server.close();
await sleep(500);
try { rmSync(profile, { recursive: true, force: true }); } catch { /* Chrome may still hold a file; the folder is in temp */ }
process.exit(result.error ? 1 : 0);
