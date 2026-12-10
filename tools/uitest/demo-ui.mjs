// 演示动图的设置界面部分：实时操作 mock 界面并连续截图，输出帧和 ffconcat 时长表。
// 先 bash stage.sh 并在 target/uistage 起 http.server 8765。用法：node demo-ui.mjs <输出目录>
import puppeteer from "puppeteer-core";
import { writeFileSync } from "node:fs";
const out = process.argv[2];
const browser = await puppeteer.launch({ executablePath: "C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe", headless: true, args: ["--lang=zh-CN"] });
const page = await browser.newPage();
await page.setViewport({ width: 1120, height: 630 });
const errs = []; page.on("pageerror", (e) => errs.push(e.message));
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
await page.goto("http://localhost:8765/?lang=zh-CN&cfg=readme-zh.json", { waitUntil: "networkidle0" });
await sleep(800);
for (let i = 0; i < 6 && (await page.$(".guide")); i++) { await page.evaluate(() => document.querySelector(".guide .btn.primary")?.click()); await sleep(400); }
await page.evaluate(() => document.querySelector(".toast-close")?.click());
// 假光标 + 说明条（截图里看不到系统光标）
await page.evaluate(() => {
  const c = document.createElement("div");
  c.id = "demo-cursor";
  c.innerHTML = '<svg width="21" height="29" viewBox="0 0 16 22"><path d="M1 1v17l4.5-4 3 7 3-1.3-3-6.8H15z" fill="#fff" stroke="#111" stroke-width="1.2" stroke-linejoin="round"/></svg>';
  Object.assign(c.style, { position: "fixed", left: "560px", top: "350px", zIndex: 99999, pointerEvents: "none" });
  document.body.appendChild(c);
  document.addEventListener("mousemove", (e) => { c.style.left = e.clientX + "px"; c.style.top = e.clientY + "px"; }, true);
  const cap = document.createElement("div");
  cap.id = "demo-cap";
  Object.assign(cap.style, { position: "fixed", right: "24px", bottom: "24px", zIndex: 99998, background: "rgba(17,20,24,.86)", color: "#fff", padding: "8px 16px", borderRadius: "8px", font: "17px 'Microsoft YaHei UI', sans-serif", display: "none" });
  document.body.appendChild(cap);
});
const caption = (s) => page.evaluate((s) => { const c = document.getElementById("demo-cap"); c.textContent = s; c.style.display = s ? "" : "none"; }, s);
let mx = 560, my = 350;
await page.mouse.move(mx, my);
const center = async (sel, pick) => page.evaluate((sel, pick) => {
  const els = [...document.querySelectorAll(sel)];
  const el = pick ? els.find((e) => e.textContent.includes(pick)) : els[0];
  if (!el) return null;
  el.scrollIntoView({ block: "nearest" });
  const r = el.getBoundingClientRect();
  return [r.left + r.width / 2, r.top + r.height / 2];
}, sel, pick);
async function moveTo(p, ms = 700) {
  const n = Math.max(1, Math.round(ms / 25));
  const [x0, y0] = [mx, my];
  for (let i = 1; i <= n; i++) { const k = i / n, e = k * k * (3 - 2 * k); await page.mouse.move(x0 + (p[0] - x0) * e, y0 + (p[1] - y0) * e); await sleep(25); }
  [mx, my] = p;
}
async function click(sel, pick, ms) { const p = await center(sel, pick); if (!p) throw new Error("not found " + sel + " " + pick); await moveTo(p, ms); await sleep(150); await page.mouse.click(p[0], p[1]); }

// 连续截图
const frames = [];
let rec = true;
const loop = (async () => {
  while (rec) {
    const t = Date.now();
    const path = `${out}/${String(frames.length).padStart(4, "0")}.png`;
    await page.screenshot({ path });
    frames.push({ path, t });
    const d = Date.now() - t; if (d < 80) await sleep(80 - d);
  }
})();

await caption("程序分组：一类程序共用一套手势");
await sleep(700);
await click(".sidebar .nav-item", "浏览器", 900);
await sleep(2600);
await caption("组内所有浏览器都能用分组里的手势");
await moveTo((await center(".row", "打开下载内容")) ?? [800, 400], 800);
await sleep(1600);
await caption("轨迹、方向箭头、手势名分别开关");
await click(".sidebar .nav-item", "偏好设置", 900);
await sleep(400);
await page.evaluate(() => document.querySelector(".fb")?.scrollIntoView({ block: "start" }));
await sleep(2600);
await click(".fb-layer", "箭头", 800);
await sleep(3400);
await caption("约 50 个内置手势，也能录你自己的");
await sleep(2000);
rec = false; await loop;
const lines = ["ffconcat version 1.0"];
frames.forEach((f, i) => { lines.push(`file '${f.path.replace(/\\/g, "/")}'`); lines.push(`duration ${(((frames[i + 1]?.t ?? f.t + 80) - f.t) / 1000).toFixed(3)}`); });
lines.push(`file '${frames.at(-1).path.replace(/\\/g, "/")}'`);
writeFileSync(`${out}/list.ffconcat`, lines.join("\n"));
console.log("frames", frames.length, "secs", ((frames.at(-1).t - frames[0].t) / 1000).toFixed(1), "errors", errs.length ? errs : "none");
await browser.close();
