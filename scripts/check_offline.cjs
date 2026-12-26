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
  async function click(x, y) {
    await page.mouse.click(x, y);
    await page.mouse.move(4, 4);
    await page.waitForTimeout(400);
    return page.screenshot({clip});
  }
  const copper = await click(116, 124);
  assert(!before.equals(copper), "material change left the same readings");
  assert(before.equals(await click(1175, 24)), "reset failed");
  assert(copper.equals(await click(1175, 24)), "undo reset failed");
  assert(copper.equals(await click(394, 612)), "axis click changed frequency");
  assert(!copper.equals(await click(731, 614)), "plot click did not tune frequency");
  await click(1249, 24);
  await page.reload();
  await page.waitForSelector("#startup_status", {state:"detached"});
  assert.equal(await page.locator("html").getAttribute("lang"), "zh-CN");
  assert.deepEqual(errors, []);
  console.log(standalone ? "Offline HTML passed" : "Offline site reload passed");
  await ctx.close();
}

// A first swipe on the graph should scroll the phone layout without
// changing frequency. Compare the reading strip after a tap and reset.
async function checkTouch(browser) {
  const ctx = await browser.newContext({
    locale: "zh-CN", viewport: {width: 390, height: 844}, hasTouch: true, offline: true
  });
  const page = await ctx.newPage();
  await page.goto(pathToFileURL(path.resolve("dist/WireBondLab.html")).href);
  await page.waitForSelector("#startup_status", {state: "detached"});
  const sample = async () => {
    await page.waitForTimeout(800);
    return page.screenshot({clip: {x: 20, y: 325, width: 338, height: 116}});
  };
  const initial = await sample();
  const client = await ctx.newCDPSession(page);
  for (let step = 0; step <= 10; step++) {
    await client.send("Input.dispatchTouchEvent", {
      type: step ? "touchMove" : "touchStart", touchPoints: [{x: 176, y: 797 - 24 * step}]
    });
    await page.waitForTimeout(36);
  }
  await client.send("Input.dispatchTouchEvent", {type: "touchEnd", touchPoints: []});
  const scrolled = await sample();
  assert(!scrolled.equals(initial), "first swipe did not scroll");
  await page.touchscreen.tap(155, 630);
  assert(!scrolled.equals(await sample()), "plot tap did not select a frequency");
  await page.touchscreen.tap(310, 24);
  assert(scrolled.equals(await sample()), "swipe changed the default readings");
  console.log("Phone swipe, tap and reset passed");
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
    await checkTouch(browser);
  } catch (e) {
    console.error(e);
    process.exitCode = 1;
  } finally {
    if (browser) await browser.close();
    site.close();
  }
});
