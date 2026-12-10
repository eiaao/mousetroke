// 逐帧截图确定性场景：node demo-frames.mjs <scene.html> <输出目录> [fps] [只截这些秒,逗号分隔]
import puppeteer from "puppeteer-core";
import { pathToFileURL } from "node:url";
const [scene, out, fps = "12", only = ""] = process.argv.slice(2);
const browser = await puppeteer.launch({ executablePath: "C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe", headless: true });
const page = await browser.newPage();
await page.setViewport({ width: 960, height: 540 });
const errs = []; page.on("pageerror", (e) => errs.push(e.message));
await page.goto(pathToFileURL(scene).href);
await page.evaluate(() => document.fonts.ready);
const total = await page.evaluate(() => window.TOTAL);
const times = only ? only.split(",").map(Number) : Array.from({ length: Math.round(total * +fps) }, (_, i) => i / +fps);
let n = 0;
for (const t of times) {
  await page.evaluate((t) => window.render(t), t);
  await page.screenshot({ path: `${out}/${String(n++).padStart(4, "0")}.png` });
}
console.log("frames", n, "errors", errs.length ? errs : "none");
await browser.close();
