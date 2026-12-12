// Runs oneko.js in Chromium along the recording's pointer path, with its
// Math.random replaced by the port's own generator and seed and its
// requestAnimationFrame driven by hand, one tick per 101 ms; writes what the
// cat showed each tick, and screenshots of chosen ticks, for a comparison with
// harness/out/oneko-sequence.json (the port's real module along the same path).
//
//   PLAYWRIGHT=…/node_modules/playwright node scripts/oneko-compare.mjs ONEKO_JS ONEKO_GIF SEQUENCE OUT_DIR
import { createRequire } from "node:module";
import fs from "node:fs";
import path from "node:path";
const { chromium } = createRequire(import.meta.url)(process.env.PLAYWRIGHT || "playwright");

const [onekoJs, onekoGif, sequencePath, out] = process.argv.slice(2);
const sequence = JSON.parse(fs.readFileSync(sequencePath, "utf8"));
fs.mkdirSync(out, { recursive: true });
fs.copyFileSync(onekoGif, path.join(out, "oneko.gif"));
fs.copyFileSync(onekoJs, path.join(out, "oneko.js"));
fs.writeFileSync(path.join(out, "page.html"), `<!doctype html><html><head><style>
html,body{margin:0;width:1240px;height:800px;background:#313338;overflow:hidden}
#pointer{position:fixed;width:6px;height:6px;margin:-3px 0 0 -3px;background:#ff4d4d;border-radius:3px}
</style><script>
// The port's xorshift, in BigInt so every step is the same 64-bit arithmetic.
let s = (BigInt(${sequence.seed}) | 1n) & 0xffffffffffffffffn;
const M = 0xffffffffffffffffn;
Math.random = () => { s ^= (s << 13n) & M; s ^= s >> 7n; s ^= (s << 17n) & M; return Number(s >> 11n) / 2 ** 53; };
window.__raf = [];
window.requestAnimationFrame = (f) => { window.__raf.push(f); return 1; };
window.matchMedia = () => ({ matches: false });
</script></head><body><div id="pointer"></div><script src="oneko.js"></script></body></html>`);

const browser = await chromium.launch(process.env.CHROMIUM ? { executablePath: process.env.CHROMIUM } : {});
const page = await browser.newPage({ viewport: { width: 1240, height: 800 } });
await page.goto("file://" + path.resolve(out, "page.html"));
await page.waitForFunction(() => document.getElementById("oneko"));
const shown = [];
const shots = new Set([0, 10, 20, 30, 50, 60, 70, 90]);
for (const frame of sequence.frames) {
  const [x, y] = frame.pointer;
  const state = await page.evaluate(({ x, y, tick }) => {
    document.dispatchEvent(new MouseEvent("mousemove", { clientX: x, clientY: y }));
    const p = document.getElementById("pointer");
    p.style.left = x + "px"; p.style.top = y + "px";
    const queued = window.__raf; window.__raf = [];
    // oneko.js reads a timestamp of 0 as none, which no browser hands it.
    for (const f of queued) f((tick + 1) * 101);
    const el = document.getElementById("oneko");
    return { left: el.style.left, top: el.style.top, bg: el.style.backgroundPosition };
  }, { x, y, tick: frame.tick });
  shown.push({ tick: frame.tick, ...state });
  if (shots.has(frame.tick)) {
    await page.screenshot({ path: path.join(out, `browser-${String(frame.tick).padStart(3, "0")}.png`) });
  }
}
await browser.close();
fs.writeFileSync(path.join(out, "browser-sequence.json"), JSON.stringify(shown, null, 1));

// The comparison: the same place and the same sprite, tick by tick.
let same = 0;
const differences = [];
for (let i = 0; i < shown.length; i++) {
  const port = sequence.frames[i];
  const b = shown[i];
  const [bx, by] = (b.bg || "0px 0px").split(" ").map((v) => -parseFloat(v) || 0);
  const left = parseFloat(b.left), top = parseFloat(b.top);
  const ok = Math.abs(left - port.x) < 0.01 && Math.abs(top - port.y) < 0.01 && bx === port.crop[0] && by === port.crop[1];
  if (ok) same++; else differences.push({ tick: port.tick, port: [port.x, port.y, port.crop[0], port.crop[1]], browser: [left, top, bx, by] });
}
console.log(`${same}/${shown.length} ticks identical`);
if (differences.length) console.log(JSON.stringify(differences.slice(0, 10)));
fs.writeFileSync(path.join(out, "comparison.txt"), `${same}/${shown.length} ticks identical\n${JSON.stringify(differences, null, 1)}\n`);
