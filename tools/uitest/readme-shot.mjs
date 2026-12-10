// README 用的设置界面截图：node readme-shot.mjs <lang> <输出.png> [cfg] [侧栏要打开的作用域名] [是否展开第一条手势 1/0]
// README 当前截图：先 bash stage.sh，再
//   node readme-shot.mjs zh-CN settings-zh.png readme-zh.json 浏览器 0
//   node readme-shot.mjs en-US settings-en.png readme-en.json Browsers 0
// readme-*.json = 内置默认配置（去掉 macOS 预设）+ 4 个分组，“浏览器”里放两条示例手势。
import puppeteer from "puppeteer-core";
const [lang = "en-US", out = "shot.png", cfg = "default.json", scope = "", open = "1"] = process.argv.slice(2);
const browser = await puppeteer.launch({ executablePath: "C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe", headless: true, args: [`--lang=${lang}`] });
const page = await browser.newPage();
await page.setViewport({ width: 1180, height: 760, deviceScaleFactor: 2 });
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const errors = [];
page.on("pageerror", (e) => errors.push(e.message));
await page.goto(`http://localhost:8765/?lang=${lang}&cfg=${cfg}`, { waitUntil: "networkidle0" });
await sleep(800);
// 跳过使用引导
for (let i = 0; i < 6 && (await page.$(".guide")); i++) { await page.evaluate(() => document.querySelector(".guide .btn.primary")?.click()); await sleep(500); }
await page.evaluate(() => document.querySelector(".toast-close")?.click());
await sleep(300);
if (scope) {
  await page.evaluate((s) => [...document.querySelectorAll(".sidebar .nav-item")].find((b) => b.textContent.includes(s))?.click(), scope);
  await sleep(700);
}
// 展开列表里第一条手势
if (open === "1") await page.evaluate(() => document.querySelector(".row")?.click());
await sleep(900);
await page.mouse.move(5, 5);
await sleep(300);
await page.screenshot({ path: out });
if (errors.length) console.log("ERR", errors);
await browser.close();
