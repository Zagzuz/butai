import assert from "node:assert/strict";
import { launch, fixtureServer, fixturePage, tilePattern } from "./browser.mjs";

// Serve only built assets through interception. No requests leave the page.
const browser = await launch();
try {
  const page = await browser.newPage({ timezoneId: "America/Los_Angeles" });
  page.setDefaultTimeout(5000);
  const errors = [];
  page.on("pageerror", error => errors.push(error.message));
  const serve = fixtureServer(errors);
  await page.route("**/*", serve);
  await page.clock.setFixedTime(new Date("2032-01-02T05:00:00Z"));
  await page.goto("http://localhost/preview/index.html");
  const $ = selector => page.locator(selector);
  const view = name => $("button[data-view=" + name + "]:visible").click();
  const click = name => page.getByRole("button", { name, exact: true }).click();
  const filters = () => $("#expand").click();
  const closeSheet = async () => {
    await click("閉じる");
    await $("#list-panel #filters").waitFor({ state: "attached" });
  };
  async function checkPins() {
    const pins = await $(".pin").evaluateAll(nodes => nodes.map(node => ({
      names: node.title.split("、"), rect: node.getBoundingClientRect().toJSON(),
    })));
    assert.deepEqual(pins.flatMap(pin => pin.names).sort(),
      ["第一ホール", "市民館第二ホール", "第三映画館", "劇場", "休止中", "未取得"].sort());
    for (const [i, { rect: a }] of pins.entries()) {
      for (const { rect: b } of pins.slice(i + 1)) {
        assert.ok(a.right + 10 <= b.left || b.right + 10 <= a.left ||
          a.bottom + 18 <= b.top || b.bottom + 18 <= a.top, "map pins need tip and focus clearance");
      }
    }
  }
  await $("article").first().waitFor();
  const lettering = await page.evaluate(async () => {
    const fonts = await document.fonts.load('800 32px "Barlow Condensed"', "BUTAI 18:00");
    const license = await fetch("./fonts/barlowcondensed-OFL.txt");
    return [fonts[0]?.status, (await license.text()).includes("SIL OPEN FONT LICENSE")];
  });
  assert.deepEqual(lettering, ["loaded", true]);
  assert.ok(await $(".atlas").isHidden());
  assert.equal(await $(".pin").count(), 0);
  const skip = $(".skip");
  const resting = await skip.boundingBox();
  await page.keyboard.press("Tab");
  assert.ok(await skip.evaluate(el => el === document.activeElement && getComputedStyle(el).clipPath === "none"));
  assert.deepEqual(await skip.boundingBox(), resting);
  await page.keyboard.press("Enter");
  assert.ok(await $("#results").evaluate(el => el === document.activeElement));
  const firstTile = page.waitForRequest(request => request.url().startsWith(tilePattern));
  await view("map");
  await $(".pin").first().waitFor();
  await page.getByText("地理院タイル").waitFor();
  await firstTile;
  await checkPins();
  assert.equal(await $(".pin[aria-label='見本市、2会場、休止中、未取得、未対応の会場 1']").count(), 1);
  assert.equal(await page.getByText("地理院タイル").getAttribute("href"),
    "https://maps.gsi.go.jp/development/ichiran.html");
  await view("list");
  assert.equal(await $("footer .correction").getAttribute("href"), "https://github.com/Zagzuz/butai/issues");
  assert.equal(await $("header .badge").innerText(), "非公式");
  assert.equal(await $('meta[name="robots"]').getAttribute("content"), "noindex");
  const icon = await $('link[rel="icon"]').evaluate(async link => {
    const image = new Image();
    image.src = link.href;
    await image.decode();
    return image.src;
  });
  assert.equal(icon, "http://localhost/preview/favicon.svg");
  const robots = await page.evaluate(async () => (await fetch("./robots.txt")).text());
  assert.deepEqual(robots.trim().split(/\r?\n/), ["User-agent: *", "Disallow: /"]);
  assert.match(await $("#updated").innerText(), /2032-01-02 14:00/);
  assert.equal((await $("body").innerText()).match(/14:00/g)?.length, 1);
  assert.ok(await $(".summary time").isHidden());
  await $(".summary summary").click();
  assert.match(await $(".summary details").innerText(), /公式情報/);
  await $(".summary summary").click();
  assert.equal(await $("article").count(), 3);
  assert.equal(await $("article img, article script").count(), 0);
  assert.equal(await $('article svg.venue-tile[aria-hidden=true][focusable=false]').count(), 3);
  assert.equal(await $("article.yose circle.tile-body").count(), 1);
  assert.equal(await $("article.yose .venue-tile text").textContent(), "第");
  assert.equal(await $("article.yose .time-icon").count(), 1);
  assert.equal(await $("article.cinema path.tile-body").count(), 2);
  assert.equal(await $("article.cinema .venue-tile g").count(), 0);
  assert.equal((await $("article .venue-tile").first().boundingBox()).width, 64);
  assert.equal(await $("article h4").first().textContent(), "<img src=x onerror=alert(1)>");
  assert.equal(await $("article a").first().getAttribute("href"), "https://example.org/list");
  assert.equal(await $("article.cinema a").first().getAttribute("href"), "https://example.org/post");
  // The time and title open details without swallowing the links or disclosure.
  await $("article").first().click({ position: { x: 12, y: 24 } });
  assert.equal(await $("dialog").count(), 0);
  await $("#ticket-pane .outline").click();
  assert.equal((await $('dialog .venue-tile[aria-hidden=true][focusable=false]').boundingBox()).width, 160);
  assert.ok((await $("dialog").boundingBox()).width < 576);
  assert.equal(await $("dialog h2").innerText(), "<img src=x onerror=alert(1)>");
  const searches = title => [
    "https://t.pia.jp/pia/search_all.do?kw=" + encodeURIComponent(title),
    "https://l-tike.com/search/?keyword=" + encodeURIComponent(title),
  ];
  assert.deepEqual(await $("dialog a").evaluateAll(links => links.map(a => a.href)),
    ["https://example.org/list", ...searches("<img src=x onerror=alert(1)>")]);
  await page.keyboard.press("Escape");
  await $("article.cinema .listing").first().click();
  await $("#ticket-pane .outline").click();
  assert.deepEqual(await $("dialog a").evaluateAll(links => links.map(a => a.href)),
    ["https://example.org/post", "https://example.org/list", ...searches("映画の会")]);
  await page.keyboard.press("Escape");
  await $("article summary").first().click();
  assert.match(await $("article details").first().innerText(), /<script>/);
  assert.match(await $("article .warning").textContent(), /2031-12-31 23:59/);
  await click("情報");
  assert.match(await $("dialog").innerText(), /非公式の無料サイト/);
  assert.match(await $("dialog").innerText(), /TMDB API.*推薦・認定は受けていません/);
  assert.equal(await $("dialog p[lang=en]").innerText(),
    "This product uses the TMDB API but is not endorsed or certified by TMDB.");
  await $('dialog img[alt=TMDB][src="tmdb.svg"]').evaluate(img => img.decode());
  await page.keyboard.press("Escape");
  assert.ok(await $("#about").evaluate(el => el === document.activeElement));
  await click("情報");
  await click("閉じる");
  assert.equal(await $("dialog[open]").count(), 0);

  async function checkHint(target) {
    const hint = await target.locator("#hint").boundingBox();
    const { width, height } = target.viewportSize();
    const fields = await target.locator(".query .fields").boundingBox();
    const categories = await target.locator("#category").boundingBox();
    assert.ok(hint.x >= 0 && hint.x + hint.width <= width && hint.y + hint.height <= height);
    assert.ok(hint.y >= fields.y + fields.height);
    assert.ok(hint.y + hint.height <= categories.y || hint.x + hint.width <= categories.x);
  }
  await $("#results").evaluate(el => { el.scrollTop = 0; });
  assert.ok(await $("#list-panel #period").isVisible());
  assert.ok(await $("#expand").isHidden());
  const categoryRow = await $("#category").boundingBox();
  const hints = ["午前 12:00より前", "昼 12:00〜16:59", "夕 17:00〜17:59", "夜 18:00〜"];
  assert.deepEqual(await $("#tod button").allTextContents(), ["午前", "昼", "夕", "夜"]);
  for (const [i, chip] of (await $("#tod button").all()).entries()) {
    await chip.hover();
    assert.equal(await $("#hint").innerText(), hints[i]);
    await checkHint(page);
    assert.deepEqual(await $("#category").boundingBox(), categoryRow);
  }
  const night = $("[data-tod=night]");
  await night.hover();
  assert.equal(await $("#hint").innerText(), "夜 18:00〜");
  assert.equal(await $("#hint").getAttribute("aria-hidden"), "true");
  assert.equal(await night.evaluate(el => document.getElementById(el.ariaDescribedByElements[0].id).textContent),
    "18:00以降");
  await page.keyboard.press("Escape");
  assert.ok(await $("#hint").isHidden());
  await page.mouse.move(1, 1);
  await night.focus();
  assert.ok(await $("#hint").isVisible());
  await night.click();
  assert.deepEqual(await $("#category").boundingBox(), categoryRow);
  assert.equal(await $("article").count(), 1);
  assert.equal(await $("#applied:visible, #clear:visible").count(), 0);
  await view("map");
  assert.equal(await $(".pin").count(), 1);
  await filters();
  await $("#active button").click();
  await closeSheet();
  await view("timeline");
  assert.ok(await $(".atlas").isHidden());
  assert.equal(await $(".timeline .venue-tile").count(), 0);
  assert.equal(await $(".now span").innerText(), "14:00");
  assert.equal(await $(".block.past").count(), 2);
  assert.equal(await $(".block").count(), 3);
  const [earlier, later] = await $(".block.past").evaluateAll(nodes =>
    nodes.map(node => node.getBoundingClientRect().toJSON()));
  assert.ok(earlier.right > later.left && earlier.bottom <= later.top);
  assert.ok(earlier.width >= 96);
  assert.equal(earlier.width, (await $(".tick").first().boundingBox()).width);
  assert.equal(await $(".lane.comedy").count(), 0);
  const block = $(".block:not(.past)");
  await block.click();
  assert.equal(await $("dialog h2").innerText(), "<img src=x onerror=alert(1)>");
  assert.match(await $("dialog").innerText(), /出演.*<script>/);
  assert.match(await $("dialog").innerText(), /更新されていません/);
  assert.equal(await $("dialog .links a").getAttribute("href"), "https://example.org/list");
  await page.keyboard.press("Escape");
  assert.ok(await block.evaluate(el => el === document.activeElement));
  await click("次の開催日");
  assert.equal(await $(".now").count(), 0);
  assert.equal(await $(".untimed button").innerText(), "未定　映画の会");
  await $(".untimed button").click();
  assert.match(await $("dialog").innerText(), /手動掲載/);
  await page.keyboard.press("Escape");
  await filters();
  await page.getByRole("searchbox").fill("　演 目");
  await page.waitForURL(url => url.searchParams.get("q") === "　演 目");
  await click("映画");
  await closeSheet();
  const sharedUrl = page.url();
  assert.equal(new URL(sharedUrl).searchParams.get("date"), "2032-01-03");
  assert.equal(new URL(sharedUrl).searchParams.get("cat"), "cinema");
  await view("map");
  assert.equal(await $(".pin").count(), 1);
  await page.goBack();
  await $(".timeline").waitFor();
  assert.equal(page.url(), sharedUrl);
  await page.reload();
  await $(".untimed").waitFor();
  await filters();
  assert.equal(await page.getByRole("searchbox").inputValue(), "　演 目");
  assert.equal(await $("#category [aria-pressed=true]").innerText(), "映画");
  await closeSheet();
  await page.goto("http://localhost/preview/index.html");
  await $(".timeline").waitFor();
  await filters();
  assert.equal(await page.getByRole("searchbox").inputValue(), "");
  await closeSheet();
  await view("list");
  await page.waitForSelector("article");

  // Real touch input, including Chrome's synthesized click after release.
  const phone = await browser.newPage({ hasTouch: true, isMobile: true, viewport: { width: 320, height: 568 } });
  phone.setDefaultTimeout(5000);
  phone.on("pageerror", error => errors.push(error.message));
  await phone.route("**/*", serve);
  await phone.clock.setFixedTime(new Date("2032-01-02T05:00:00Z"));
  await phone.goto("http://localhost/preview/index.html");
  const touchNight = phone.locator("[data-tod=night]");
  const expand = phone.locator("#expand");
  const closeFilters = () => phone.getByRole("button", { name: "閉じる" }).tap();
  const updated = phone.locator(".summary time");
  const notice = phone.locator(".summary summary");
  async function checkUpdate() {
    assert.ok(await updated.isVisible());
    assert.equal(await updated.innerText(), "14:00更新");
    assert.ok(await phone.locator(".summary").evaluate(row => row.scrollWidth <= row.clientWidth));
  }
  async function checkListNotice() {
    await checkUpdate();
    assert.ok(await notice.isVisible());
    assert.equal(await notice.innerText(), "情報が不完全な場合があります");
    const box = await notice.boundingBox();
    const time = await updated.boundingBox();
    assert.ok(box.height >= 44);
    assert.ok(box.y <= time.y && time.y + time.height <= box.y + box.height,
      "the notice shares the update row");
  }
  await expand.waitFor();
  assert.ok(await touchNight.isHidden());
  await checkListNotice();
  await notice.tap();
  assert.match(await phone.locator(".summary details").innerText(), /公式情報/);
  await notice.tap();
  assert.ok(await phone.locator("#updated").isHidden());
  assert.ok(await phone.locator("#tools nav").isHidden());
  assert.ok(await phone.locator(".banner").isVisible());
  await phone.locator("#browse").tap();
  assert.equal(await phone.locator(".place").count(), 6);
  await phone.locator(".back").tap();
  await phone.locator("article").first().waitFor();
  assert.equal((await phone.locator("article .venue-tile").first().boundingBox()).width, 44);
  assert.ok(await phone.locator("article .venue-link, article a").evaluateAll(links =>
    links.length === 6 && links.every(link => link.offsetWidth >= 44 && link.offsetHeight >= 44)));
  await phone.locator("article").first().tap({ position: { x: 20, y: 40 } });
  assert.ok(await phone.locator("dialog[open]").evaluate(dialog =>
    dialog.scrollTop === 0 && dialog.scrollWidth <= dialog.clientWidth));
  await phone.keyboard.press("Escape");
  assert.ok(await phone.locator(".atlas").isHidden());
  assert.equal(await phone.locator(".pin").count(), 0);
  const restingRow = await phone.locator("article").first().boundingBox();
  await expand.tap();
  await touchNight.waitFor();
  assert.equal(await phone.locator("dialog[open]").count(), 1);
  assert.ok(await phone.locator("#category").evaluate(row => row.scrollWidth <= row.clientWidth));
  assert.deepEqual(await phone.locator("article").first().boundingBox(), restingRow);
  const session = await phone.context().newCDPSession(phone);
  for (const [i, chip] of (await phone.locator("#tod button").all()).entries()) {
    const box = await chip.boundingBox();
    await session.send("Input.dispatchTouchEvent", {
      type: "touchStart", touchPoints: [{ x: box.x + 20, y: box.y + 20 }],
    });
    await phone.locator("#hint").waitFor();
    assert.equal(await phone.locator("#hint").innerText(), hints[i]);
    await checkHint(phone);
    await session.send("Input.dispatchTouchEvent", { type: "touchEnd", touchPoints: [] });
    assert.ok(await phone.locator("#hint").isVisible());
    assert.equal(await chip.getAttribute("aria-pressed"), "false");
  }
  await phone.locator("#hint").waitFor({ state: "hidden" });
  assert.equal(await touchNight.getAttribute("aria-pressed"), "false");
  await touchNight.tap();
  assert.equal(await touchNight.getAttribute("aria-pressed"), "true");
  await phone.locator("#active button").tap();
  await closeFilters();
  assert.deepEqual(await phone.locator("article").first().boundingBox(), restingRow);
  await phone.locator(".bottom [data-view=timeline]").tap();
  const grid = phone.locator(".timeline");
  await grid.waitFor();
  assert.ok(await phone.locator("#tools nav").isHidden());
  assert.ok(await phone.locator(".banner").isVisible());
  const restingGrid = await grid.boundingBox();
  await expand.press("Enter");
  await touchNight.focus();
  await checkHint(phone);
  assert.equal(await phone.locator("#hint").innerText(), "夜 18:00〜");
  await phone.keyboard.press("Escape");
  assert.ok(await phone.locator("#hint").isHidden());
  assert.ok(await phone.locator("dialog[open]").isVisible());
  await phone.keyboard.press("Escape");
  assert.ok(await expand.evaluate(el => document.activeElement === el));
  assert.deepEqual(await grid.boundingBox(), restingGrid);
  await expand.tap();
  await phone.locator("[data-period=today]").tap();
  await phone.locator("[data-category=yose]").tap();
  await touchNight.tap();
  await phone.getByRole("searchbox").fill("script");
  await closeFilters();
  await phone.waitForURL(url => url.searchParams.get("q") === "script");
  assert.deepEqual(Object.fromEntries(new URL(phone.url()).searchParams),
    { view: "timeline", date: "today", cat: "yose", tod: "night", q: "script" });
  await phone.reload();
  await grid.waitFor();
  assert.equal(await phone.locator("#applied").textContent(), "今日・寄席・夜・script");
  await checkUpdate();
  assert.equal(await phone.locator(".block").count(), 1);
  await phone.locator("#about").tap();
  assert.match(await phone.locator("dialog").innerText(), /最終更新 2032-01-02 14:00.*情報が不完全な場合があります/s);
  await phone.keyboard.press("Escape");
  await phone.locator("#clear").tap();
  assert.equal(new URL(phone.url()).search, "?view=timeline");
  assert.deepEqual(await grid.boundingBox(), restingGrid);
  await phone.locator("#browse").tap();
  assert.equal(await phone.locator(".place").count(), 6);
  await phone.locator(".back").tap();
  await grid.waitFor();
  assert.ok(await phone.evaluate(() => document.body.scrollWidth <= innerWidth));
  const firstBlock = phone.locator(".block").first();
  const hour = (await phone.locator(".tick").first().boundingBox()).width;
  assert.ok(hour >= 72);
  assert.equal((await firstBlock.boundingBox()).width, hour);
  assert.match(await firstBlock.getAttribute("aria-label"), /13:30 新春特別公演の昼席 第一ホール/);
  assert.ok(await firstBlock.locator("span").evaluateAll(textFits, 6), "the first six characters fit inside the title");
  assert.equal(await phone.locator(".lane.comedy").count(), 0);
  const label = phone.locator(".lane .venue").first();
  const left = (await label.boundingBox()).x;
  assert.ok(await grid.evaluate(el => el.scrollWidth > el.clientWidth));
  const start = await firstBlock.evaluate(el => el.offsetLeft);
  for (const offset of [0, 1, hour - 1]) {
    await grid.evaluate((el, x) => { el.scrollLeft = x; }, start + offset);
    assert.ok(await firstBlock.evaluate(el => {
      const { right, top } = el.getBoundingClientRect();
      return el.contains(document.elementFromPoint(right - 0.5, top + 10));
    }), "the exposed part of a tile stays tappable up to the venue column");
  }
  await firstBlock.focus();
  assert.ok((await firstBlock.boundingBox()).x >= left + (await label.boundingBox()).width);
  await grid.evaluate(el => { el.scrollLeft = el.scrollWidth; });
  assert.equal((await label.boundingBox()).x, left);
  await phone.locator(".bottom [data-view=map]").tap();
  const cluster = phone.locator(".pin[title*=第一ホール]");
  await cluster.waitFor();
  const camera = await cluster.boundingBox();
  await cluster.tap();
  assert.match(await phone.locator(".directory").innerText(), /見本市の会場/);
  await phone.getByRole("button", { name: "地図に戻る" }).tap();
  await cluster.waitFor();
  const restored = await cluster.boundingBox();
  // MapLibre rounds fractional marker positions at the end of a redraw.
  assert.ok(Math.abs(restored.x - camera.x) < 1 && Math.abs(restored.y - camera.y) < 1);
  assert.ok(await phone.locator(".banner").isVisible());
  await expand.tap();
  await touchNight.tap();
  await closeFilters();
  await checkUpdate();
  assert.equal(await phone.locator(".pin").count(), 1);
  await phone.locator(".bottom [data-view=list]").tap();
  assert.equal(await phone.locator("article").count(), 1);
  await expand.tap();
  await phone.locator("[data-category=cinema]").tap();
  await closeFilters();
  assert.equal(await phone.locator("#applied").innerText(), "映画・夜");
  await checkListNotice();
  await phone.close();
  await checkCompactSchedule(browser, serve, errors);
  await checkTicketText(browser, serve, errors);
  await checkDaySwipes(browser, serve, errors);
  await checkLongList(browser, serve, errors);
  await checkTicketPane(browser, serve, errors);
  await checkTileInk(browser, serve, errors);
  await checkPosters(browser, serve, errors);
  await checkThemes(browser, serve, errors);
  await view("map");
  await filters();
  await click("今夜");
  assert.equal(await $("article").count(), 1);
  await click("今週末");
  assert.equal(await $("article h4").innerText(), "映画の会");
  assert.equal(await $(".when strong").innerText(), "時刻未定");
  await click("寄席");
  assert.equal(await $("article").count(), 0);
  assert.equal(await $(".pin[aria-label*=第二ホール]").count(), 0);
  await $('#category [data-category=""]').click();
  await $('[data-period=all]').click();
  await closeSheet();
  const shared = $(".pin[aria-label='見本市、2会場、第一ホール、市民館第二ホール、未対応の会場 1']");
  await shared.click();
  assert.equal(await $(".place").count(), 2);
  assert.equal(await $("#tools nav [aria-pressed=true]").innerText(), "地図");
  assert.equal(new URL(page.url()).searchParams.get("view"), "map");
  assert.ok(await $(".atlas").evaluate(el => el.clientWidth > innerWidth * 0.6));
  await $(".place.comedy button").click();
  assert.equal(await $(".place h2").innerText(), "市民館第二ホール");
  assert.match(await $(".place").innerText(), /上演情報は未対応/);
  await shared.click();
  await $(".place.yose button").click();
  assert.equal(await $(".place h2").innerText(), "第一ホール");
  await checkDarkMap(page);
  await $("#reset").click();
  await $(".venue-link").first().click();
  assert.equal(await $("article").count(), 1);
  assert.equal(await $(".place .notice").innerText(), "情報が不完全な場合があります");
  await $("#venues").click();
  assert.ok(await $(".atlas").isHidden());
  assert.equal(await $("#tools nav [aria-pressed=true]").innerText(), "会場一覧");
  assert.equal(await $(".place").count(), 6);
  assert.equal(await $(".notice").count(), 2);
  assert.match(await $("#results").innerText(), /掲載停止中/);
  assert.match(await $("#results").innerText(), /取得履歴なし/);
  assert.ok(await $("a").evaluateAll(nodes => nodes.every(a => /^https?:/.test(a.href))));
  await $(".place.comedy button").click();
  assert.match(await $("#results").innerText(), /上演情報は未対応/);
  await $(".back").click();
  await $(".place.theater button").waitFor();
  await $(".place.theater button").click();
  assert.match(await $("#results").innerText(), /掲載中の予定はありません/);
  await click("地図で見る");
  await $(".pin[aria-pressed=true][title=劇場]").waitFor();
  await $("#reset").click();
  await page.setViewportSize({ width: 360, height: 740 });
  await view("list");
  assert.equal(await $("article").count(), 3);
  assert.ok(await page.evaluate(() => document.body.scrollWidth <= innerWidth));
  await view("map");
  await $("#reset").click();
  await checkPins();
  await $(".pin[aria-label='映画、第三映画館']").click();
  assert.equal(await $(".place h2").innerText(), "第三映画館");
  assert.deepEqual(await $(".when strong").allInnerTexts(), ["時刻未定", "公開日"]);
  assert.ok(await $(".when strong").last().evaluate(el =>
    el.clientHeight <= Math.ceil(parseFloat(getComputedStyle(el).lineHeight)) && el.scrollWidth <= el.clientWidth));
  assert.equal(await $(".notice").count(), 0);
  await page.route("**/maplibre-gl.js", route => route.abort());
  await page.reload();
  await view("map");
  await $("#map-error").waitFor();
  await $("#browse").click();
  assert.equal(await $(".place").count(), 6);
  await page.route("**/schedule.json", route => route.fulfill({ status: 404 }));
  await page.reload();
  await page.getByText(/読み込めません/).waitFor();
  assert.deepEqual(errors, []);
  console.log("Static site smoke checks passed");
} finally {
  await browser.close();
}

async function checkDaySwipes(browser, serve, errors) {
  const { page, data } = await fixturePage(browser, serve, errors, { hasTouch: true, isMobile: true });
  page.setDefaultTimeout(5000);
  const first = "2032-01-02", middle = "2032-01-05", last = "2032-01-06";
  const filters = { view: "timeline", cat: "yose", tod: "morning,noon,night", q: "新春" };
  // The 3rd has only nonmatching shows, the 4th has none. The first two
  // matching days scroll vertically, the last has only one listing.
  const show = data.events[0];
  data.events = [{ ...show, date: "2032-01-03", title: "昼席" }];
  for (let i = 0; i < 9; i++) {
    const venue_id = "hall-" + i;
    data.venues.push({ ...data.venues[0], id: venue_id, name_ja: "第" + (i + 1) + "ホール", status: "fresh" });
    for (const date of [first, middle]) {
      data.events.push({ ...show, venue_id, date, time: i % 2 ? "11:00" : "10:00", title: "新春朝席 " + date },
        { ...show, venue_id, date, time: i % 2 ? "20:30" : "21:00", title: "新春夜席" });
    }
  }
  data.events.push({ ...show, date: last, title: "新春特別公演 " + last });
  const session = await page.context().newCDPSession(page);
  async function touch(type, ...touchPoints) {
    const finish = type === "touchEnd" || type === "touchCancel";
    if (finish) {
      // CDP can acknowledge release before passive listeners run. Wait for
      // this event to bubble past the grid, even when the day won't change.
      await page.evaluate(name => {
        window.touchFinished = false;
        window.addEventListener(name, () => {
          window.animated = document.querySelector(".day-track").getAnimations({ subtree: true }).length > 0;
          window.touchFinished = true;
        }, { once: true, passive: true });
      }, type.toLowerCase());
    }
    await session.send("Input.dispatchTouchEvent", { type, touchPoints });
    if (finish) {
      await page.waitForFunction(() => window.touchFinished && document.querySelector(".day-pull").hidden);
      assert.equal(await page.locator(".timeline").count(), 1);
      assert.equal((await grid.boundingBox()).x, 0);
    }
  }
  // Chrome 159 can replay a fourth move during the next CDP gesture, even
  // across navigation. Report invalid input separately from a missing hint.
  await page.addInitScript(() => {
    let start;
    window.addEventListener("touchstart", e => {
      start = e.timeStamp;
      window.claimed = false;
    }, { passive: true });
    window.addEventListener("touchmove", e => {
      if (e.timeStamp < start) throw new Error("CDP delivered a touchmove older than touchstart");
      if (e.defaultPrevented) window.claimed = true;
    }, { passive: true });
  });
  const grid = page.locator(".timeline:not([inert])");
  const preview = page.locator(".timeline[inert]");
  const hint = page.locator(".day-pull");
  let reduce;
  async function pull(dx, dy = 0, x = page.viewportSize().width / 2) {
    const box = await grid.boundingBox();
    const y = Math.round(box.y + box.height * 0.7);
    await touch("touchStart", { x, y });
    assert.equal(await preview.count(), 0);
    for (const fraction of [0.25, 0.5, 1])
      await touch("touchMove", { x: x + dx * fraction, y: y + dy * fraction });
    assert.deepEqual(errors, []);
  }
  async function checkDay(date) {
    await grid.waitFor();
    assert.deepEqual(Object.fromEntries(new URL(page.url()).searchParams), { ...filters, date });
    assert.equal(await page.locator(".dates [aria-pressed=true]").getAttribute("data-day"), date);
    assert.ok(await hint.isHidden());
  }
  async function checkHint(text, dx, target) {
    await hint.waitFor();
    assert.equal(await hint.innerText(), text);
    const box = await hint.boundingBox();
    const { width, height } = page.viewportSize();
    assert.ok(box.x >= 0 && box.x + box.width <= width);
    assert.ok(box.y >= 0 && box.y + box.height <= height);
    const current = await grid.boundingBox();
    assert.ok(Math.abs(dx > 0 ? box.x - current.x : box.x + box.width - current.x - current.width) <= 1,
      "the hint stays on the pulled edge of the current day");
    assert.ok(await hint.evaluate(el => {
      const style = getComputedStyle(el);
      return el.checkVisibility({ opacityProperty: true }) && style.color !== style.backgroundColor &&
        el.scrollWidth <= el.clientWidth && el.scrollHeight <= el.clientHeight;
    }), "pull hint should be visible and fit its header cell");
    assert.equal(await preview.count(), target && !reduce ? 1 : 0);
    if (reduce) {
      assert.equal(current.x, 0);
    } else if (target) {
      assert.equal(current.x, dx);
      const neighbor = await preview.boundingBox();
      assert.deepEqual(neighbor, { ...current, x: dx < 0 ? dx + width : dx - width });
      assert.ok((await preview.innerText()).includes(target));
      assert.ok(await preview.evaluate((el, forward) => forward ? el.scrollLeft === 0 :
        el.scrollWidth - el.clientWidth - el.scrollLeft <= 1, dx < 0));
    } else {
      assert.ok(current.x / dx > 0 && current.x / dx < 1, "resist at the day limit");
    }
  }
  async function release(type = "touchEnd") {
    await touch(type);
    assert.equal(await page.evaluate(() => window.animated), !reduce);
  }
  async function ignoredPull(dx, x) {
    await pull(dx, 0, x);
    assert.ok(await hint.isHidden());
    assert.equal(await preview.count(), 0);
    await touch("touchEnd");
    assert.equal(await page.evaluate(() => window.claimed), false);
  }
  async function finishNativeScroll() {
    // Momentum can outlast touchend. Listen before releasing so even a
    // drag without inertia finishes before the next gesture.
    await grid.evaluate(el => {
      window.scrollFinished = false;
      el.addEventListener("scrollend", () => { window.scrollFinished = true; }, { once: true });
    });
    await touch("touchEnd");
    await page.waitForFunction(() => window.scrollFinished);
    assert.equal(await page.evaluate(() => window.claimed), false);
  }
  const atEnd = el => el.scrollWidth - el.clientWidth - el.scrollLeft <= 1;
  async function swipeTo(dx, date) {
    const url = page.url();
    await pull(dx);
    await checkHint(dx < 0 ? "翌日" : "前日", dx, date);
    assert.equal(page.url(), url);
    await release();
    await checkDay(date);
    if (dx < 0) assert.equal(await grid.evaluate(el => el.scrollLeft), 0);
    else assert.ok(await grid.evaluate(atEnd));
  }
  async function checkPhone(width, height, colorScheme, reducedMotion) {
    reduce = reducedMotion === "reduce";
    await page.setViewportSize({ width, height });
    await page.emulateMedia({ colorScheme, reducedMotion });
    await page.goto("http://localhost/preview/index.html?" + new URLSearchParams({ ...filters, date: first }));
    await checkDay(first);
    assert.equal(await page.locator("html").getAttribute("data-theme"), colorScheme);
    // Start inside the reserved screen edge. A little native scroll puts
    // the start under the sticky label while most of the tile is exposed.
    const tile = grid.locator(".block").first();
    await tile.evaluate(el => { el.closest(".timeline").scrollLeft = el.offsetLeft; });
    await pull(-28, 0, width - 10);
    await page.waitForFunction(() => {
      const el = document.querySelector(".block");
      return el.closest(".timeline").scrollLeft > el.offsetLeft;
    });
    assert.ok(await tile.evaluate(el => {
      const { right, top } = el.getBoundingClientRect();
      return el.contains(document.elementFromPoint(right - 10, top + 20));
    }), "a drag from the screen edge must not hide the tile");
    await finishNativeScroll();
    await checkDay(first);
    await grid.evaluate(el => { el.scrollLeft = 0; });
    assert.equal(await grid.evaluate(el => el.scrollLeft), 0);
    await pull(96);
    await checkHint("初日", 96);
    await release();
    await checkDay(first);
    assert.equal(await grid.evaluate(el => el.scrollLeft), 0);

    await grid.evaluate(el => { el.scrollLeft = el.scrollWidth - el.clientWidth - 32; });
    assert.ok(!await grid.evaluate(atEnd));
    await pull(-128);
    // CDP can acknowledge touchMove before the compositor's scroll is
    // visible to JS. The drag itself must reach the edge before release.
    await page.waitForFunction(atEnd, await grid.elementHandle());
    assert.ok(await hint.isHidden());
    await finishNativeScroll();
    await checkDay(first);

    await ignoredPull(-96, width - 12);
    await checkDay(first);
    await pull(-59);
    await checkHint("翌日", -59, middle);
    await release();
    await checkDay(first);
    await pull(-96);
    await checkHint("翌日", -96, middle);
    await release("touchCancel");
    await checkDay(first);
    await pull(-72, -140);
    await page.waitForFunction(() => document.querySelector(".timeline").scrollTop > 0);
    await finishNativeScroll();
    assert.ok(await grid.evaluate(el => el.scrollTop > 0));
    await checkDay(first);
    assert.ok(await grid.evaluate(atEnd));

    // Reverse immediately at each landing, with no intervening touch or scroll.
    await swipeTo(-60, middle);
    await swipeTo(96, first);
    await swipeTo(-100, middle);
    await ignoredPull(96, 12);
    await checkDay(middle);

    await grid.evaluate(el => { el.scrollLeft = el.scrollWidth; });
    await swipeTo(-90, last);
    await page.reload();
    await checkDay(last);
    await grid.evaluate(el => { el.scrollLeft = el.scrollWidth; });
    await pull(-96);
    await checkHint("最終日", -96);
    await release();
    await checkDay(last);
    assert.ok(await grid.evaluate(atEnd));

    // After going back, return to the left edge for another previous day.
    await grid.evaluate(el => { el.scrollLeft = 0; });
    await swipeTo(96, middle);
    await grid.evaluate(el => { el.scrollLeft = 0; });
    await swipeTo(96, first);

    const empty = new URLSearchParams({ ...filters, date: last, q: "該当なし" });
    await page.goto("http://localhost/preview/index.html?" + empty);
    await grid.waitFor();
    assert.equal(await page.locator(".dates").count(), 0);
    await grid.evaluate(el => { el.scrollLeft = el.scrollWidth; });
    await pull(-96);
    await checkHint("予定なし", -96);
    await release();
    assert.ok(await hint.isHidden());
    assert.deepEqual(Object.fromEntries(new URL(page.url()).searchParams), Object.fromEntries(empty));
  }
  for (const [width, height] of [[390, 844], [320, 568]]) {
    for (const theme of ["light", "dark"]) {
      await checkPhone(width, height, theme, "no-preference");
      await checkPhone(width, height, theme, "reduce");
    }
  }

  // A touch-capable desktop still uses the day strip, even when the grid scrolls.
  await page.setViewportSize({ width: 1024, height: 768 });
  await page.goto("http://localhost/preview/index.html?" + new URLSearchParams({ ...filters, date: first }));
  await grid.evaluate(el => { el.scrollLeft = el.scrollWidth; });
  await ignoredPull(-96);
  await checkDay(first);
  await page.locator(`[data-day="${middle}"]`).tap();
  await checkDay(middle);
  await page.close();
}

async function checkCompactSchedule(browser, serve, errors) {
  const { page, data } = await fixturePage(browser, serve, errors);
  for (const venue of data.venues) {
    if (venue.status === "stale") venue.status = "fresh";
  }
  // Two dates and three programme sections, including a long title.
  data.events = ["19:10", "21:00", "09:05", "09:10"].map((time, i) => ({
    ...data.events[2], time, date: i < 2 ? "2032-01-02" : "2032-01-03",
    title: "新春特別公演".repeat(i ? 1 : 5), performers: [], program: [],
  }));
  // Earlier starts supply two more timeline rows without changing the list.
  for (const venue_id of ["failure", "theater"])
    data.events.push({ ...data.events[0], venue_id, time: "10:00" });
  const view = name => page.locator(".bottom [data-view=" + name + "]").click();
  async function visibleRows(selector) {
    return page.locator(selector).evaluateAll(rows => {
      const bottom = document.querySelector(".bottom").getBoundingClientRect().top;
      return rows.filter(row => {
        const box = row.getBoundingClientRect();
        return box.top >= 0 && box.bottom <= bottom;
      }).length;
    });
  }
  for (const [width, height] of [[320, 568], [390, 844]]) {
    await page.setViewportSize({ width, height });
    for (const colorScheme of ["light", "dark"]) {
      await page.emulateMedia({ colorScheme });
      await page.goto("http://localhost/preview/index.html?view=list");
      const first = page.locator(".listing").first();
      await first.waitFor();
      const strip = await page.locator(".list-dates").boundingBox();
      assert.equal(strip.height, 40);
      assert.ok(await page.locator(".list-dates button").evaluateAll(buttons =>
        buttons.length === 4 && buttons.every(button => {
          const rect = button.getBoundingClientRect();
          const x = rect.left + rect.width / 2;
          return rect.width >= 44 && rect.height >= 44 &&
            [rect.top + 1, rect.bottom - 1].every(y => button.contains(document.elementFromPoint(x, y)));
        })), "both arrows and both dates have full hit targets, including the transparent edge");
      assert.ok((await first.boundingBox()).y <= 180 + strip.height);
      // Keep the original four-ticket density for the same usable list height.
      if (height === 568) {
        assert.ok(await visibleRows("article") >= 3);
        await page.setViewportSize({ width, height: height + strip.height });
      }
      assert.ok(await visibleRows("article") >= 4);
      await page.setViewportSize({ width, height });
      await first.click();
      assert.equal(await page.locator("dialog h2").innerText(), data.events[0].title);
      await page.keyboard.press("Escape");
      await view("timeline");
      assert.ok((await page.locator(".timeline").boundingBox()).y <= 253);
      assert.ok(await visibleRows(".lane") >= 3);
      await page.locator("[data-day='2032-01-03']").click();
      assert.equal(new URL(page.url()).searchParams.get("date"), "2032-01-03");
      await page.locator("#expand").click();
      assert.equal(await page.locator("dialog input[type=date]").inputValue(), "2032-01-03");
      assert.ok(await page.locator("dialog").evaluate(el => el.scrollWidth <= el.clientWidth));
      await page.keyboard.press("Escape");
    }
  }
  await page.locator("#expand").click();
  await page.setViewportSize({ width: 1280, height: 800 });
  await page.locator("#list-panel #filters").waitFor({ state: "attached" });
  assert.equal(await page.locator("dialog[open]").count(), 0);
  assert.equal(await page.locator("#applied").innerText(), "2032-01-03");
  await page.locator("#expand").click();
  assert.equal(await page.locator("dialog #period [aria-pressed=true]").innerText(), "2032-01-03");
  await page.keyboard.press("Escape");
  // Even with an active filter, dates and the filter summary share one row.
  const desktopView = name => page.locator(".track [data-view=" + name + "]").click();
  for (const width of [1024, 1280, 1440, 1920]) {
    await page.setViewportSize({ width, height: 768 });
    assert.ok(await page.locator(".timeline").evaluate(el => el.clientWidth >= innerWidth - 20));
    assert.ok(await page.locator("#tools").evaluate(el =>
      el.scrollWidth <= el.clientWidth && el.offsetHeight <= 64 &&
      el.querySelector(".dates [aria-pressed=true]").offsetWidth > 0));
    await desktopView("list");
    assert.ok(await page.locator(".atlas").isHidden());
    const [a, b] = await page.locator("article").evaluateAll(rows =>
      rows.map(row => row.getBoundingClientRect().toJSON()));
    assert.equal(await page.locator(".list-dates").count(), 1);
    assert.equal(await page.locator("#list-panel .list-dates button:disabled").count(), 2);
    assert.deepEqual(await page.locator("#list-panel #tod button:visible").allTextContents(), ["午前", "昼", "夕", "夜"]);
    assert.ok(a.x === b.x && a.bottom <= b.top);
    const panel = await page.locator("#list-panel").boundingBox();
    const column = await page.locator("#results").boundingBox();
    const tools = await page.locator("#tools").boundingBox();
    const edge = width / 32;
    assert.equal((await page.locator("h1").boundingBox()).x, edge);
    assert.equal((await page.locator("#tools nav").boundingBox()).x, edge);
    const pane = await page.locator("#ticket-pane").boundingBox();
    assert.equal(a.x, edge);
    assert.equal(width - panel.x - panel.width, a.x);
    assert.equal(panel.x, edge);
    assert.ok(Math.abs(width - pane.x - pane.width - edge) < 1);
    assert.ok(pane.x >= a.right + 16 && a.width > pane.width);
    assert.equal(panel.y, tools.y + tools.height);
    assert.ok(panel.y + panel.height <= column.y);
    assert.equal(pane.y, column.y);
    assert.ok(pane.height <= column.height);
    assert.ok(await page.locator("#filters, #period, #tod, #category").evaluateAll(groups =>
      groups.every(group => group.scrollWidth <= group.clientWidth)), "only the day strip can scroll horizontally");
    assert.equal(await page.locator("#list-panel #period [aria-pressed=true]").innerText(), "2032-01-03");
    await desktopView("timeline");
  }
  await page.close();
}

// Noto CJK's font bounds can exceed the CSS line height, inflating both
// scrollHeight and range rectangles. Require each occupied line to fit.
function textFits(nodes, prefixLength) {
  return nodes.length > 0 && nodes.every(node => {
    const range = document.createRange();
    range.selectNodeContents(node);
    if (prefixLength) range.setEnd(node.firstChild, prefixLength);
    const box = node.getBoundingClientRect();
    const lineHeight = parseFloat(getComputedStyle(node).lineHeight);
    const fragments = [...range.getClientRects()].filter(r => r.width);
    return fragments.length > 0 && fragments.every(r => {
      const line = Math.floor((r.top + r.height / 2 - box.top) / lineHeight);
      return r.left >= box.left && r.right <= box.right && line >= 0 &&
        (line + 1) * lineHeight <= Math.ceil(box.height);
    });
  });
}

// Measure visual lines across text nodes, including breaks the browser adds
// without a <wbr>. Ignore collapsed spaces and minor font baseline differences.
async function checkWrapping(labels, patterns, maxLines = Infinity) {
  const rows = await labels.evaluateAll(nodes => nodes.map(node => {
    const walk = document.createTreeWalker(node, NodeFilter.SHOW_TEXT);
    const range = document.createRange();
    const lines = [];
    let middle;
    for (let text = walk.nextNode(); text; text = walk.nextNode()) {
      for (let i = 0; i < text.length; i++) {
        if (/\s/.test(text.data[i])) continue;
        range.setStart(text, i);
        range.setEnd(text, i + 1);
        const rect = range.getBoundingClientRect();
        if (middle === undefined || middle < rect.top || middle > rect.bottom) {
          lines.push("");
          middle = rect.top + rect.height / 2;
        }
        lines[lines.length - 1] += text.data[i];
      }
    }
    return lines;
  }));
  assert.equal(rows.length, patterns.length);
  for (const [i, pattern] of patterns.entries()) {
    const lines = rows[i];
    assert.ok(lines.length <= maxLines, lines.join(" / "));
    for (const phrase of pattern.split("|")) {
      assert.ok(lines.some(line => line.includes(phrase.trim())), `${phrase} split in ${lines.join(" / ")}`);
    }
  }
}

async function checkTicketText(browser, serve, errors) {
  const { page, data } = await fixturePage(browser, serve, errors, { isMobile: true });
  const film = data.events.find(e => e.venue_id === "cinema");
  const cinema = data.venues.find(v => v.id === film.venue_id);
  // Bars mark acceptable breaks, not characters in the schedule.
  const venuePatterns = [
    "市民館第二|ホール", "アップリンク|京都", "神戸新開地・|喜楽館", "なんば|グランド|花月", "森ノ宮|よしもと|漫才劇場",
    "よしもと|お笑い|森ノ宮|劇場", "シネ・|リーブル|神戸", "パルシネマ|しんこうえん", "シアターセブン",
  ];
  const titlePatterns = [
    "太陽を盗んだ男 |4K|デジタルリマスター", "映画 |ひつじのショーン |かぼちゃ畑の怪物！|【日本語吹替版】",
    "このごにおよんで|愛など", "特別上映 |アマデウス |4Kレストア版", "アマデウス |4Kレストア版",
    "映画 |ひつじのショーン |かぼちゃ畑の怪物！ |【日本語吹替版】", "新春特別公演", "追加公演",
  ];
  const plain = pattern => pattern.replaceAll("|", "");
  const names = venuePatterns.map(plain);
  data.venues = names.map((name_ja, i) => ({ ...cinema, id: "cinema-" + i, name_ja }));
  const titles = [...titlePatterns.map(plain), "AB12".repeat(64)];
  // Cover every printed slot on a future date so morning shows are visible.
  const times = ["10:00", "12:00", "14:00", "17:30", "18:00", "19:00", "21:00", null, null];
  data.events = titles.map((title, i) => ({
    ...film, title, venue_id: data.venues[i].id, origin: "scraped", date: "2032-01-03", time: times[i],
  }));
  await page.reload();
  const listings = page.locator(".listing");
  await listings.first().waitFor();
  await page.evaluate(() => document.fonts.ready);
  async function checkSize(width, height) {
    await page.setViewportSize({ width, height });
    assert.deepEqual(await listings.allTextContents(), titles);
    assert.ok(await page.locator("body, #results, article, .listing, article .links, .venue-link").evaluateAll(nodes =>
      nodes.every(el => el.scrollWidth <= el.clientWidth)));
    const venues = page.locator("article .venue-link");
    assert.deepEqual(await venues.allTextContents(), names);
    await checkWrapping(venues, venuePatterns);
    await checkWrapping(listings.filter({ hasNotText: "AB12" }), titlePatterns);
    assert.ok(await listings.evaluateAll(textFits), "every line of each listing title fits");
    assert.ok(await page.locator(".when .time").evaluateAll(times => times.every(time =>
      time.offsetWidth <= time.parentElement.clientWidth)));
    if (width >= 1024) {
      const slots = page.locator(".slot");
      assert.deepEqual(await slots.allTextContents(), ["午前", "昼", "夕", "夜", "レイト", "公開日・時刻未定"]);
      assert.ok(await slots.evaluateAll(nodes => {
        const results = document.querySelector("#results").getBoundingClientRect();
        const date = document.querySelector(".day time").getBoundingClientRect();
        return nodes.every(slot => {
          const range = document.createRange();
          range.selectNodeContents(slot);
          const text = range.getBoundingClientRect();
          return text.left > results.left && text.left === date.left && text.right <= results.right;
        });
      }), "slot labels are inset with the date and fit inside the ticket column");
      return;
    }
    await listings.last().click();
    assert.equal(await page.locator("dialog h2").textContent(), titles.at(-1));
    assert.ok(await page.locator("dialog").evaluate(el => el.scrollWidth <= el.clientWidth));
    await page.keyboard.press("Escape");
    await page.locator(".bottom [data-view=timeline]").click();
    const labels = page.locator(".lane .venue button");
    assert.deepEqual(await labels.allTextContents(), names);
    await checkWrapping(labels, venuePatterns, 2);
    assert.ok(await page.locator("body, #results, .lane .venue, .lane .venue button").evaluateAll(nodes =>
      nodes.every(el => el.scrollWidth <= el.clientWidth)));
    await page.locator(".bottom [data-view=list]").click();
  }
  const sizes = [[320, 568], [360, 740], [390, 844], [1024, 768], [1280, 800], [1440, 900], [1920, 1080]];
  for (const size of sizes) await checkSize(...size);
  // Exercise full-width kana even on systems with proportional Japanese UI fonts.
  await page.addStyleTag({
    content: '.listing, article .venue-link, .venue button { font-family: "Yu Gothic", "Noto Sans CJK JP", monospace; }',
  });
  for (const size of sizes) await checkSize(...size);
  await page.close();
}

async function checkTicketPane(browser, serve, errors) {
  const { page, data } = await fixturePage(browser, serve, errors, {
    viewport: { width: 1024, height: 768 }, reducedMotion: "reduce",
  });
  const $ = selector => page.locator(selector);
  const show = data.events[2];
  const film = data.events[3];
  data.events = [
    { ...film, date: show.date },
    { ...show, title: "先の公演" },
    { ...show, time: "19:00", title: "長い演目".repeat(50), performers: ["出演者".repeat(100)] },
  ];
  await page.reload();
  const pane = $("#ticket-pane");
  assert.equal(await pane.locator("h2").innerText(), "先の公演");
  assert.ok(await pane.evaluate(el => el.scrollHeight <= el.clientHeight));
  const long = $(".listing").nth(1);
  await long.focus();
  assert.equal(await pane.locator("h2").textContent(), data.events[2].title);
  assert.ok(await pane.evaluate(el => {
    el.scrollTop = 100;
    return el.scrollTop > 0 && el.scrollWidth <= el.clientWidth && el.getBoundingClientRect().bottom <= innerHeight;
  }));
  await page.clock.setFixedTime(new Date("2032-01-02T09:01:00Z"));
  await page.evaluate(() => document.dispatchEvent(new Event("visibilitychange")));
  assert.equal(await $(".listing[aria-current]").textContent(), data.events[2].title);
  await $(".listing").last().click();
  assert.equal(await pane.evaluate(el => el.scrollTop), 0);
  assert.equal(await pane.locator("h2").innerText(), film.title);
  await page.setViewportSize({ width: 1023, height: 768 });
  await pane.waitFor({ state: "detached" });
  assert.equal(await $(".listing[aria-current]").count(), 0);
  await page.setViewportSize({ width: 1024, height: 768 });
  assert.equal(await pane.locator("h2").innerText(), film.title);
  await page.goto("http://localhost/preview/index.html?view=list&date=today&q=該当なし");
  await $(".empty .outline").waitFor();
  assert.equal(await $("article, #ticket-pane").count(), 0);
  await page.locator(".list-dates [data-day='2032-01-02']").click();
  assert.equal(new URL(page.url()).searchParams.get("date"), "2032-01-02");
  await page.close();
}

async function checkLongList(browser, serve, errors) {
  const { page, data } = await fixturePage(browser, serve, errors);
  data.events = Array.from({ length: 8 }, (_, i) => ({
    ...data.events[2], date: "2032-01-0" + (i + 2), title: "公演" + (i + 1),
  }));
  data.events.splice(7, 0, { ...data.events[6], title: "同日の追加公演", time: "19:00" });
  await page.reload();
  const more = page.getByRole("button", { name: "残りの日程を表示" });
  await more.waitFor();
  assert.equal(await page.locator("article").count(), 8);
  await more.click();
  assert.equal(await page.locator("article").count(), 9);
  assert.ok(await page.locator("#day-2032-01-09").evaluate(el => document.activeElement === el));
  await page.locator(".venue-link").last().click();
  await page.goBack();
  await page.locator("#day-2032-01-09").waitFor();
  assert.ok(await more.isHidden());
  // Filter out a whole day. Navigation must use the remaining dates, including
  // ones beyond the initial seven, without applying a timeline date filter.
  data.events[2].time = "17:59";
  data.events.push({ ...data.events[0], date: "2032-01-12" });
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.goto("http://localhost/preview/index.html?view=list&tod=night");
  const dates = page.locator(".list-dates");
  const previous = dates.getByRole("button", { name: "前日" });
  const next = dates.getByRole("button", { name: "翌日" });
  const chips = dates.locator("button[data-day]");
  await more.waitFor();
  assert.deepEqual(await chips.evaluateAll(nodes => nodes.map(n => n.dataset.day)),
    ["02", "03", "05", "06", "07", "08", "09", "12"].map(day => "2032-01-" + day));
  assert.equal(await dates.locator("[aria-current=true]").innerText(), "今日");
  assert.ok(await previous.isDisabled());
  async function atDay(day) {
    await page.waitForFunction(day => {
      const strip = document.querySelector(".list-dates");
      const chip = strip.querySelector("[aria-current=true]");
      const heading = document.querySelector("#day-" + day);
      const top = document.querySelector("#results").getBoundingClientRect().top;
      return chip.dataset.day === day && chip.offsetLeft >= chip.parentNode.scrollLeft &&
        chip.offsetLeft + chip.offsetWidth <= chip.parentNode.scrollLeft + chip.parentNode.clientWidth + 1 &&
        Math.abs(heading.parentNode.getBoundingClientRect().top - top) <= 1;
    }, day);
  }
  async function checkJumps() {
    await chips.nth(1).click();
    await atDay("2032-01-03");
    await next.click();
    await atDay("2032-01-05");
    await previous.click();
    await atDay("2032-01-03");
    await chips.last().click();
    await atDay("2032-01-12");
    assert.ok(await more.isHidden() && await next.isDisabled());
    assert.equal(new URL(page.url()).search, "?view=list&tod=night");
    await page.locator("#results").evaluate(el => { el.scrollTop = 0; });
    await atDay("2032-01-02");
    assert.ok(await previous.isDisabled());
  }
  await checkJumps();
  // In a tall panel layout even a one-ticket day before More must align
  // with the top of the list so the next arrow can advance past it.
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.reload();
  await more.waitFor();
  await chips.nth(6).click();
  await atDay("2032-01-09");
  await next.click();
  await atDay("2032-01-12");
  await page.locator(".listing").last().click();
  assert.match(await page.locator("#ticket-pane .show-date").innerText(), /1月12日/);
  assert.ok(await more.isHidden());
  await page.reload();
  await more.waitFor();

  // Crossing the breakpoint with the sheet open must return the same
  // controls to the bar, even in a short viewport.
  await page.setViewportSize({ width: 1023, height: 480 });
  const nav = await dates.elementHandle();
  await page.locator("#expand").click();
  const search = page.getByRole("searchbox");
  const input = await search.elementHandle();
  await page.setViewportSize({ width: 1024, height: 480 });
  const panel = page.locator("#list-panel");
  await panel.locator("input[type=search]").waitFor();
  assert.ok(await dates.evaluate((el, original) => el === original, nav));
  await checkJumps();
  assert.ok(await search.evaluate((el, original) => el === original, input));
  assert.equal(await page.locator("dialog[open], #expand:visible").count(), 0);
  const results = page.locator("#results");
  const panelBefore = await panel.boundingBox();
  const before = await dates.boundingBox();
  const scroll = el => { el.scrollTop = 0; el.scrollTop = 300; return el.scrollTop; };
  assert.ok(await results.evaluate(scroll) > 0);
  assert.deepEqual(await dates.boundingBox(), before);
  assert.equal(await panel.evaluate(scroll), 0);
  assert.ok(await page.locator("#ticket-pane").evaluate(el => {
    const box = el.getBoundingClientRect();
    return box.top === el.parentElement.getBoundingClientRect().top && box.bottom <= innerHeight;
  }));
  assert.deepEqual(await panel.boundingBox(), panelBefore);
  assert.deepEqual(await dates.boundingBox(), before);
  assert.ok(await results.evaluate(el => el.scrollTop > 0));
  assert.ok(await panel.evaluate(el => el.scrollWidth <= el.clientWidth && el.getBoundingClientRect().bottom <= innerHeight));

  await panel.locator("#active button").click();
  await panel.locator("[data-period=today]").click();
  await search.fill("公演1");
  await panel.locator("[data-tod=night]").click();
  await panel.locator("[data-category=yose]").click();
  assert.deepEqual(Object.fromEntries(new URL(page.url()).searchParams),
    { view: "list", date: "today", cat: "yose", tod: "night", q: "公演1" });
  await page.reload();
  await panel.waitFor();
  assert.equal(await search.inputValue(), "公演1");
  assert.equal(await page.locator("article").count(), 1);
  await panel.locator("#active button").click();
  assert.equal(new URL(page.url()).search, "?view=list");
  assert.ok(await panel.locator("[data-period=all]").evaluate(el => el === document.activeElement));
  await page.close();
}

async function checkTileInk(browser, serve, errors) {
  const { page } = await fixturePage(browser, serve, errors);
  await page.addInitScript(() => {
    // Paint a known asymmetric footprint independent of installed fonts.
    CanvasRenderingContext2D.prototype.fillText = function () {
      this.fillRect(20, 16, 28, 30); // Center (34, 31) on a 64px tile.
      this.globalAlpha = 0.01;
      this.fillRect(0, 0, 1, 1);
    };
  });
  await page.reload();
  const text = page.locator("article.yose .venue-tile text");
  assert.equal(await text.getAttribute("dx"), String(-2 * 100 / 64));
  assert.equal(await text.getAttribute("dy"), String(100 / 64));
  await page.evaluate(() => {
    CanvasRenderingContext2D.prototype.getImageData = () => {
      throw new DOMException("Blocked", "SecurityError");
    };
  });
  await page.locator("article.yose .listing").click();
  const detail = page.locator("dialog .venue-tile text");
  assert.equal(await detail.getAttribute("x"), "50");
  assert.equal(await detail.getAttribute("y"), "50");
  assert.equal(await detail.getAttribute("dx"), "0");
  assert.equal(await detail.getAttribute("dy"), "0");
  await page.close();
}

async function checkPosters(browser, serve, errors) {
  const { page, data } = await fixturePage(browser, serve, errors);
  const film = data.events.find(e => e.venue_id === "cinema");
  // Depending on the system fonts, the date and time can be wider than the notice.
  data.venues.find(v => v.id === film.venue_id).coverage = "partial";
  async function checkTextEdge() {
    assert.ok(await page.locator("dialog p.notice").isVisible());
    const gaps = await page.locator("dialog").evaluate(dialog => {
      const edge = dialog.getBoundingClientRect().right - parseFloat(getComputedStyle(dialog).paddingRight);
      // Measure text only. The stretched source button always reaches the edge.
      const range = document.createRange();
      let right = -Infinity;
      for (const root of dialog.querySelectorAll(":scope > h2, :scope > div")) {
        const text = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
        for (let node = text.nextNode(); node; node = text.nextNode()) {
          range.selectNodeContents(node);
          for (const rect of range.getClientRects()) right = Math.max(right, rect.right);
        }
      }
      return [edge - right, edge - dialog.querySelector(":scope > button").getBoundingClientRect().right];
    });
    assert.ok(gaps.every(gap => Math.abs(gap) <= 1), "detail text and close gaps: " + gaps);
  }
  const base = "https://image.tmdb.org/t/p/";
  const remote = base + "w185/film.jpg";
  const large = base + "w342/film.jpg";
  const missing = base + "w185/missing.jpg";
  let posterHeight = 513;
  const svg = () => `<svg xmlns="http://www.w3.org/2000/svg" width="342" height="${posterHeight}"/>`;
  const invalid = ["javascript:alert(1)", "data:image/svg+xml," + encodeURIComponent(svg()), "http://example.org/film.svg",
    "//example.org/film.svg", "https://user@example.org/film.svg", "https://[", "https:/film.svg",
    "https://example.org/%zz", "", "./poster.svg", "https://example.org/film.jpg",
    remote.replace("https:", "http:"), remote.replace(".org", ".org.example.org"),
    remote + "?x", remote + "#x", base + "w185/../film.jpg", base + "w185/%2ffilm.jpg", large];
  data.events = [remote, missing, ...invalid].map(poster_url => ({ ...film, time: "18:00", poster_url }));
  data.venues.push({ ...data.venues[0], id: "comedy", category: "comedy" });
  for (const venue_id of ["first", "comedy"]) data.events.push({ ...film, venue_id, poster_url: remote });
  const requests = [];
  for (const url of [remote, large, missing]) {
    await page.route(url, route => {
      requests.push({ url, referer: route.request().headers().referer });
      if (url === missing || !posterHeight) return route.fulfill({ status: 404 });
      return route.fulfill({ contentType: "image/svg+xml", body: svg() });
    });
  }
  await page.reload();
  await page.locator("article.cinema").nth(1).locator("svg.venue-tile .time-icon").waitFor();
  assert.equal(await page.locator("article.cinema svg.venue-tile").count(), invalid.length + 1);
  assert.equal(await page.locator("article.yose svg.venue-tile").count(), 1);
  assert.equal(await page.locator("article.comedy svg.venue-tile").count(), 1);
  const images = page.locator("article img");
  async function checkImage(image, src) {
    await image.evaluate(img => img.decode());
    assert.equal(await image.getAttribute("src"), src);
    assert.equal(await image.getAttribute("alt"), film.title + "のポスター");
    assert.equal(await image.getAttribute("loading"), "lazy");
    assert.equal(await image.getAttribute("referrerpolicy"), "no-referrer");
    assert.ok(await image.evaluate(img => img.naturalWidth === 342 &&
      getComputedStyle(img).objectFit === "contain"));
    return image.boundingBox();
  }
  const thumbnail = await checkImage(images, remote);
  assert.equal(Math.round(thumbnail.width), 52);
  assert.equal(Math.round(thumbnail.height), 69);
  const open = async () => {
    await page.locator("article.cinema .listing").first().click();
    if (page.viewportSize().width >= 1024) await page.locator("#ticket-pane .outline").click();
  };
  for (posterHeight of [513, 1100, 190]) {
    if (posterHeight !== 513) await page.reload();
    await open();
    const poster = page.locator("dialog img");
    await checkImage(poster, large);
    if (posterHeight === 513)
      assert.deepEqual(requests.map(r => r.url).sort(), [remote, large, missing].sort());
    assert.equal(await page.locator("dialog svg.venue-tile").count(), 0);
    for (const [width, height] of [[390, 844], [320, 568], [568, 320], [1024, 600], [1280, 800],
      [1440, 900], [1920, 1080]]) {
      await page.setViewportSize({ width, height });
      const box = await poster.boundingBox();
      if (width >= 1024) {
        const dialog = await page.locator("dialog").boundingBox();
        const text = await page.locator("dialog > div").boundingBox();
        assert.ok(text.width <= 18 * 16 && dialog.width <= box.width + 20 + text.width + 48 + 1);
        await checkTextEdge();
      }
      assert.ok(Math.abs(box.width * posterHeight / 342 - box.height) < 1, JSON.stringify(box));
      assert.ok(box.height > 0 && box.x >= 0 && box.y >= 0 &&
        box.x + box.width <= width && box.y + box.height <= height);
      assert.ok(await poster.evaluate(img => {
        const dialog = img.closest("dialog");
        const frame = dialog.getBoundingClientRect();
        const rect = img.getBoundingClientRect();
        return dialog.scrollWidth <= dialog.clientWidth && frame.top >= 0 && frame.bottom <= innerHeight &&
          rect.top >= frame.top && rect.bottom <= frame.bottom && rect.left >= frame.left && rect.right <= frame.right;
      }));
    }
    await page.keyboard.press("Escape");
  }
  posterHeight = 0;
  await page.reload();
  await open();
  const fallback = page.locator("dialog svg.venue-tile");
  await fallback.waitFor();
  await page.locator("#ticket-pane svg.venue-tile").waitFor();
  assert.equal(await page.locator("#ticket-pane img[alt=TMDB]").count(), 0);
  assert.equal((await fallback.boundingBox()).width, 160);
  await checkTextEdge();
  assert.ok(requests.every(r => r.referer === undefined));
  await page.close();
}

async function checkDarkMap(page) {
  const styleUrl = "https://tiles.openfreemap.org/styles/dark";
  const tileUrl = "https://example.org/dark/";
  const cors = { "access-control-allow-origin": "*" };
  const style = {
    version: 8,
    sources: { test: {
      type: "vector", tiles: [tileUrl + "{z}/{x}/{y}.pbf"],
      attribution: '<a href="https://example.org/">Test tiles</a>',
    } },
    layers: [{ id: "water", type: "fill", source: "test", "source-layer": "water" }],
  };
  let fetches = 0;
  let failTiles = false;
  let release;
  const pending = new Promise(resolve => { release = resolve; });
  await page.route(styleUrl, async route => {
    if (++fetches === 1) return route.abort();
    await pending;
    await route.fulfill({ json: style, headers: cors });
  });
  await page.route(tileUrl + "**", route => failTiles ? route.abort() :
    route.fulfill({ body: Buffer.alloc(0), headers: cors, contentType: "application/x-protobuf" }));
  const toggle = () => page.locator("#theme").click();
  const credit = page.getByText("地理院タイル（淡色地図）を加工して作成", { exact: true });
  const light = page.getByText("地理院タイル", { exact: true });
  const canvas = page.locator("#map canvas");
  const pin = page.locator(".pin[aria-pressed=true]");
  const original = await pin.elementHandle();
  const positions = () => page.locator(".pin").evaluateAll(nodes => nodes.map(node => {
    const { x, y } = node.getBoundingClientRect();
    return { title: node.title, x, y };
  }));
  const before = await positions();
  async function checkCamera() {
    const after = await positions();
    assert.equal(await pin.evaluate((el, first) => el === first, original), true);
    assert.equal(after.length, before.length);
    // MapLibre snaps fractional marker positions to CSS pixels after a redraw.
    for (const [i, { title, x, y }] of after.entries()) {
      assert.equal(title, before[i].title);
      assert.ok(Math.abs(x - before[i].x) < 1 && Math.abs(y - before[i].y) < 1);
    }
  }
  const filter = node => node.evaluate(el => getComputedStyle(el).filter);
  async function checkFallback() {
    await credit.waitFor();
    assert.equal(await credit.getAttribute("href"), "https://maps.gsi.go.jp/development/ichiran.html");
    assert.match(await filter(canvas), /invert\(1\).*hue-rotate\(180deg\)/);
    assert.equal(await filter(pin), "none");
    assert.equal(await filter(page.locator("#map")), "none");
    assert.ok(await page.locator("#map-error").isHidden());
  }
  await toggle();
  await checkFallback();
  await toggle();
  await light.waitFor();
  assert.equal(await filter(canvas), "none");
  const response = page.waitForResponse(styleUrl);
  await toggle();
  await toggle();
  release();
  await (await response).finished();
  await light.waitFor();
  assert.equal(await filter(canvas), "none");
  await toggle();
  await page.getByText("Test tiles").waitFor();
  assert.equal(await filter(canvas), "none");
  await checkCamera();
  await toggle();
  await light.waitFor();
  failTiles = true;
  await toggle();
  await checkFallback();
  assert.equal(fetches, 2, "reuse the successful style across theme switches");
  await toggle();
  await light.waitFor();
  await checkCamera();
}

async function checkThemes(browser, serve, errors) {
  const context = await browser.newContext({ colorScheme: "dark", viewport: { width: 320, height: 568 } });
  const page = await context.newPage();
  page.setDefaultTimeout(5000);
  page.on("pageerror", error => errors.push(error.message));
  await page.context().route("**/*", serve);
  const url = "http://localhost/preview/index.html";
  const toggle = page.locator("#theme");
  const radio = name => page.getByRole("radio", { name, exact: true });
  const saved = () => page.evaluate(() => localStorage.getItem("butai-theme"));
  async function check(theme) {
    const dark = theme === "dark";
    await page.locator(`html[data-theme="${theme}"] #theme`).waitFor();
    assert.equal(await toggle.getAttribute("aria-label"), (dark ? "ライト" : "ダーク") + "表示に切り替える");
    assert.equal(await page.locator("html").evaluate(el => getComputedStyle(el).colorScheme), theme);
    assert.equal(await page.locator('meta[name="theme-color"]').getAttribute("content"), dark ? "#111d33" : "#f4ce55");
  }
  // Observe the bootstrap separately from the module, even with a saved override.
  const early = [];
  await page.route("**/app.js", async route => {
    await page.waitForFunction(() => document.readyState !== "loading");
    early.push(await page.evaluate(() => document.documentElement.dataset.theme));
    await route.fallback();
  });
  await page.goto(url);
  await check("dark");
  await page.locator("#browse").waitFor();
  assert.equal(await saved(), null);
  assert.ok(await page.locator("header").evaluate(el => el.offsetHeight === 56 && el.scrollWidth <= innerWidth));
  await page.emulateMedia({ colorScheme: "light" });
  await check("light");
  await toggle.click();
  assert.equal(await saved(), "dark");
  await page.reload();
  await check("dark");
  assert.deepEqual(early, ["dark", "dark"]);
  await page.locator("#about").click();
  assert.ok(await radio("ダーク").isChecked());
  assert.ok(await page.locator("fieldset label").evaluateAll(rows =>
    rows.length === 3 && rows.every(row => row.offsetHeight >= 44)));
  await radio("ライト").check();
  await page.emulateMedia({ colorScheme: "dark" });
  await check("light");
  assert.equal(await saved(), "light");
  await radio("端末に合わせる").check();
  await check("dark");
  assert.equal(await saved(), null);
  const other = await page.context().newPage();
  await other.goto(url);
  await other.evaluate(() => localStorage.setItem("butai-theme", "light"));
  await check("light");
  assert.ok(await radio("ライト").isChecked());
  await other.evaluate(() => localStorage.setItem("butai-theme", "invalid"));
  await check("dark");
  assert.ok(await radio("端末に合わせる").isChecked());
  await other.close();
  await page.addInitScript(() => Object.defineProperty(window, "localStorage", {
    get() { throw new DOMException("Blocked", "SecurityError"); },
  }));
  await page.reload();
  await check("dark");
  await toggle.click();
  await check("light");
  await page.locator("#about").click();
  assert.ok(await radio("ライト").isChecked());
  await radio("端末に合わせる").check();
  await check("dark");
  await context.close();
}
