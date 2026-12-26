// Drive the release build with actual networking disabled after installation.
const { chromium } = require("playwright-core");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const http = require("node:http");
const path = require("node:path");
const { pathToFileURL } = require("node:url");

const site = http.createServer((req, res) => {
  const name = path.basename(req.url.endsWith("/") ? "index.html" : req.url);
  const file = path.join("dist", name);
  if (!fs.existsSync(file) || !fs.statSync(file).isFile()) {
    res.writeHead(404).end();
    return;
  }
  const types = {".js": "text/javascript", ".wasm": "application/wasm", ".svg": "image/svg+xml"};
  res.setHeader("Content-Type", types[path.extname(name)] || "text/html");
  fs.createReadStream(file).pipe(res);
});

async function check(browser, standalone) {
  const ctx = await browser.newContext({locale:"en-US", viewport:{width:1280,height:820}});
  const page = await ctx.newPage();
  page.setDefaultTimeout(18000);
  const errors = [];
  page.on("pageerror", e => errors.push(e.message));
  if (standalone) {
    await ctx.setOffline(true);
    await page.goto(pathToFileURL(path.resolve("dist/WireBondLab.html")).href);
  } else {
    await page.goto("http://127.0.0.1:" + site.address().port + "/wirebond-lab/");
    await page.waitForFunction(() => !!navigator.serviceWorker.controller);
    await ctx.setOffline(true);
    await page.reload();
  }
  await page.waitForSelector("#startup_status", {state:"detached"});
  await page.waitForTimeout(500);
  // Only sample the equivalent readings. Changing the wire material must
  // update these pixels, away from the clicked button and the moving pointer.
  const clip = {x:370, y:443, width:850, height:90};
  const before = await page.screenshot({clip});
  await page.mouse.click(116,119);
  await page.waitForTimeout(400);
  assert(!before.equals(await page.screenshot({clip})), "readings did not change");
  assert.deepEqual(errors, []);
  console.log(standalone ? "Offline HTML passed" : "Offline site reload passed");
  await ctx.close();
}

site.listen(0,"127.0.0.1",async () => {
  let browser;
  try {
    browser = await chromium.launch({
      executablePath: process.env.CHROME_BIN || "/usr/bin/google-chrome",
      args:["--use-angle=swiftshader","--enable-unsafe-swiftshader"]
    });
    await check(browser,true);
    await check(browser,false);
  } catch (e) {
    console.error(e);
    process.exitCode = 1;
  } finally {
    if (browser) await browser.close();
    site.close();
  }
});
