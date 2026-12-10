// node site-grp.mjs <outdir>
import puppeteer from "puppeteer-core";
const out = process.argv[2];
const browser = await puppeteer.launch({ executablePath: "C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe", headless: true });
const page = await browser.newPage();
const errs = []; page.on("pageerror", (e) => errs.push(e.message));
for (const [lang, path, dark, w] of [["zh", "", 0, 1440], ["zh", "", 1, 1440], ["en", "en/", 0, 1440], ["ja", "ja/", 0, 1440], ["zh", "", 0, 390]]) {
  await page.setViewport({ width: w, height: 900 });
  await page.emulateMediaFeatures([{ name: "prefers-color-scheme", value: dark ? "dark" : "light" }]);
  await page.goto("http://localhost:8791/" + path, { waitUntil: "networkidle0" });
  await page.evaluate(() => document.getElementById("groups").scrollIntoView({ behavior: "instant", block: "center" }));
  await new Promise((r) => setTimeout(r, 2500));
  await (await page.$("#groups")).screenshot({ path: `${out}/grp-${lang}${dark ? "-dark" : ""}-${w}.png` });
}
console.log("errors:", errs.length ? errs : "none");
await browser.close();
