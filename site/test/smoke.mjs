import assert from "node:assert/strict";
import { chromium } from "playwright-core";

// Serve only built assets through interception. No requests leave the page.
const browser = await chromium.launch({ channel: "chrome", args: ["--enable-unsafe-swiftshader"] });
try {
  const page = await browser.newPage({ timezoneId: "America/Los_Angeles" });
  page.setDefaultTimeout(5000);
  const errors = [];
  page.on("pageerror", error => errors.push(error.message));
  const assets = ["index.html", "app.js", "style.css", "schedule.json", "maplibre-gl.js", "maplibre-gl.css", "robots.txt"];
  const tilePattern = "https://cyberjapandata.gsi.go.jp/xyz/pale/";
  const firstTile = page.waitForRequest(request => request.url().startsWith(tilePattern));
  await page.route("**/*", route => {
    const url = new URL(route.request().url());
    if (url.href.startsWith(tilePattern)) {
      return route.fulfill({
        contentType: "image/png", headers: { "access-control-allow-origin": "*" },
        body: Buffer.from("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=", "base64"),
      });
    }
    const path = url.pathname.slice("/preview/".length);
    if (url.origin === "http://localhost" && url.pathname.startsWith("/preview/") && assets.includes(path))
      return route.fulfill({ path: "dist-test/" + path });
    errors.push(url.href);
    return route.abort();
  });
  await page.clock.setFixedTime(new Date("2032-01-02T05:00:00Z"));
  await page.goto("http://localhost/preview/index.html");
  const $ = selector => page.locator(selector);
  const click = name => page.getByRole("button", { name, exact: true }).click();
  async function checkPins() {
    const pins = await $(".pin").evaluateAll(nodes => nodes.map(node => ({
      names: node.title.split("、"), rect: node.getBoundingClientRect().toJSON(),
    })));
    assert.deepEqual(pins.flatMap(pin => pin.names).sort(),
      ["第一ホール", "第二ホール", "第三映画館", "劇場", "休止中", "未取得"].sort());
    for (const [i, { rect: a }] of pins.entries()) {
      for (const { rect: b } of pins.slice(i + 1)) {
        assert.ok(a.right + 10 <= b.left || b.right + 10 <= a.left ||
          a.bottom + 18 <= b.top || b.bottom + 18 <= a.top, "map pins need tip and focus clearance");
      }
    }
  }
  await $("article").first().waitFor();
  await $(".pin").first().waitFor();
  await page.getByText("地理院タイル").waitFor();
  await firstTile;
  await checkPins();
  assert.equal(await $(".pin[aria-label='休止中、未取得']").count(), 1);
  assert.equal(await page.getByText("地理院タイル").getAttribute("href"),
    "https://maps.gsi.go.jp/development/ichiran.html");
  assert.equal(await $(".correction").getAttribute("href"), "https://github.com/Zagzuz/butai/issues");
  assert.equal(await $(".badge").innerText(), "非公式");
  assert.equal(await $('meta[name="robots"]').getAttribute("content"), "noindex");
  const robots = await page.evaluate(async () => (await fetch("./robots.txt")).text());
  assert.deepEqual(robots.trim().split(/\r?\n/), ["User-agent: *", "Disallow: /"]);
  assert.match(await $("#updated").innerText(), /2032-01-02 14:00/);
  assert.equal(await $("article").count(), 3);
  assert.equal(await $("article img, article script").count(), 0);
  assert.equal(await $("h3").first().textContent(), "<img src=x onerror=alert(1)>");
  assert.equal(await $("article a").first().getAttribute("href"), "https://example.org/list");
  assert.equal(await $("article.cinema a").first().getAttribute("href"), "https://example.org/post");
  await $("article summary").first().click();
  assert.match(await $("article details").first().innerText(), /<script>/);
  assert.match(await $(".warning").innerText(), /2031-12-31 23:59/);
  await click("今夜");
  assert.equal(await $("article").count(), 1);
  await click("今週末");
  assert.equal(await $("h3").innerText(), "映画の会");
  assert.equal(await $(".when strong").innerText(), "未定");
  await click("寄席");
  assert.equal(await $("article").count(), 0);
  assert.equal(await $(".pin[aria-label*=第二ホール]").count(), 0);
  await click("すべて");
  await click("すべての予定");
  const shared = $(".pin[aria-label='第一ホール、第二ホール']");
  await shared.click();
  assert.equal(await $(".place").count(), 2);
  await $(".place.comedy button").click();
  assert.equal(await $(".place h2").innerText(), "第二ホール");
  assert.equal(await $(".place .notice").innerText(), "情報が不完全な場合があります");
  await shared.click();
  await $(".place.yose button").click();
  assert.equal(await $(".place h2").innerText(), "第一ホール");
  await $("#reset").click();
  await $(".venue-link").first().click();
  assert.equal(await $("article").count(), 1);
  assert.equal(await $(".place .notice").innerText(), "情報が不完全な場合があります");
  await $("#venues").click();
  assert.equal(await $(".place").count(), 6);
  assert.equal(await $(".notice").count(), 4);
  assert.match(await $("#results").innerText(), /掲載停止中/);
  assert.match(await $("#results").innerText(), /取得履歴なし/);
  assert.ok(await $("a").evaluateAll(nodes => nodes.every(a => /^https?:/.test(a.href))));
  await $(".place.comedy button").click();
  assert.match(await $("#results").innerText(), /リンクのみ/);
  await $(".back").click();
  await $(".place.theater button").click();
  assert.match(await $("#results").innerText(), /取得した日程に公演・上映はありません/);
  await page.setViewportSize({ width: 360, height: 740 });
  await $("#shows").click();
  assert.ok(await page.evaluate(() => document.body.scrollWidth <= innerWidth));
  await $("#reset").click();
  await checkPins();
  await $(".pin[aria-label='第三映画館']").click();
  assert.equal(await $(".place h2").innerText(), "第三映画館");
  assert.deepEqual(await $(".when strong").allInnerTexts(), ["未定", "公開日"]);
  assert.ok(await $(".when strong").last().evaluate(el =>
    el.clientHeight <= Math.ceil(parseFloat(getComputedStyle(el).lineHeight)) && el.scrollWidth <= el.clientWidth));
  assert.equal(await $(".notice").count(), 0);
  await page.route("**/maplibre-gl.js", route => route.abort());
  await page.reload();
  await $("#map-error").waitFor();
  await $("#venues").click();
  assert.equal(await $(".place").count(), 6);
  await page.route("**/schedule.json", route => route.fulfill({ status: 404 }));
  await page.reload();
  await page.getByText(/読み込めません/).waitFor();
  assert.deepEqual(errors, []);
  console.log("Static site smoke checks passed");
} finally {
  await browser.close();
}
