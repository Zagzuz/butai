import assert from "node:assert/strict";
import { performance } from "node:perf_hooks";
import { fixturePage, fixtureServer, launch } from "./browser.mjs";

const widths = [1920, 1440, 1280, 1024, 390, 320];
const themes = ["light", "dark"];
const started = performance.now();
const browser = await launch();
try {
  for (const width of widths) {
    for (const theme of themes) {
      await checkVersion(width, theme);
    }
  }
  const versions = widths.length * themes.length * 6;
  console.log(`Parity passed for ${versions} versions in ${((performance.now() - started) / 1000).toFixed(1)}s`);
} finally {
  await browser.close();
}

async function checkVersion(width, theme) {
  const errors = [];
  const desktop = width >= 1024;
  const { page, data } = await fixturePage(browser, fixtureServer(errors), errors, {
    viewport: { width, height: ({ 1920: 1080, 1280: 800, 1024: 768 })[width] ?? 900 },
    colorScheme: theme, reducedMotion: "reduce",
  });
  const sellerRequests = [];
  page.on("request", request => {
    if (/(^|\.)(pia\.jp|l-tike\.com|eplus\.jp)\.?$/.test(new URL(request.url()).hostname))
      sellerRequests.push(request.url());
  });
  page.setDefaultTimeout(5000);
  const $ = selector => page.locator(selector);
  const button = name => page.getByRole("button", { name, exact: true });
  let view = "一覧";
  async function visible(node, text) {
    await node.waitFor();
    if (text) assert.match(await node.innerText(), text, node.toString());
    await node.scrollIntoViewIfNeeded();
    assert.ok(await node.evaluate(el => {
      const box = el.getBoundingClientRect();
      return el.checkVisibility({ opacityProperty: true, visibilityProperty: true }) &&
        box.right > 0 && box.bottom > 0 &&
        box.left < innerWidth && box.top < innerHeight;
    }), node.toString());
  }
  async function link(node, href, text) {
    await visible(node, text);
    assert.equal(await node.getAttribute("href"), href);
  }
  async function correction(scope) {
    await link($(scope + " .correction"), "https://github.com/Zagzuz/butai/issues", /修正・削除/);
  }
  async function chrome() {
    assert.equal(await $("html").getAttribute("data-theme"), theme);
    await visible($("header .badge"), /^非公式$/);
    await visible(desktop ? $("#updated") : $(".summary time"),
      desktop ? /最終更新 2032-01-02 14:00/ : /14:00更新/);
    await visible($(".banner summary"), /更新に失敗.*前回取得/);
    for (const label of ["一覧", "タイムライン", "地図"]) await visible(button(label));
    await visible(button("情報"));
  }
  async function filters() {
    const sheet = !desktop || view !== "一覧";
    if (sheet) {
      assert.equal(await $("#ticket-pane, #list-panel #period:visible").count(), 0);
      await button("検索・絞り込み").click();
      await visible($("dialog #filters input[type=search]"));
    }
    await visible($("[data-category=theater]"), /^演劇$/);
    await visible($("[data-category=music]"), /^音楽$/);
    for (const name of ["午前", "昼", "夕", "夜"]) await visible(button(name));
    if (sheet) {
      await button("閉じる").click();
      await $("dialog").waitFor({ state: "detached" });
    }
  }
  async function listLayout() {
    if (!desktop) {
      await visible($(".bottom"));
      await visible($(".summary #expand"));
      assert.equal((await $(".list-dates").boundingBox()).height, 40);
      return;
    }
    assert.equal(await $("#expand").isVisible(), false);
    await visible($("#list-panel input[type=search]"));
    assert.deepEqual(await $("#list-panel #period button").allTextContents(),
      ["すべて", "今日", "明日", "今夜", "今週末", "日付を選ぶ"]);
    const bar = await $("#list-panel").boundingBox();
    const panel = await $("#ticket-pane").boundingBox();
    const ticket = await $("article").first().boundingBox();
    assert.equal(bar.x, width / 32);
    assert.equal(bar.x, ticket.x);
    assert.ok(bar.y + bar.height <= panel.y && ticket.x + ticket.width < panel.x);
    assert.ok(Math.abs(panel.x + panel.width - bar.x - bar.width) < 1);
    assert.ok(await $("#list-panel, #period, #tod, #category, #ticket-pane").evaluateAll(groups =>
      groups.every(el => el.scrollWidth <= el.clientWidth && el.scrollHeight <= el.clientHeight)));
    assert.ok(await $("#ticket-pane").evaluate(el => {
      const box = el.getBoundingClientRect();
      return box.bottom <= innerHeight && box.bottom === el.lastElementChild.getBoundingClientRect().bottom;
    }));
    const pane = $("#ticket-pane");
    await link(pane.locator(".ticket-mark"), "https://ticket.fany.lol/reception/12/34", /先着発売中/);
    assert.equal(await pane.locator(".ticket-mark").getAttribute("title"), "FANYチケット 先着発売中");
    await visible(pane.locator(".show-date"), /1月2日.*18:00/s);
    await visible(pane.locator("svg.venue-tile"));
    await visible(pane.locator(".tag"), /^寄席$/);
    await visible(pane.locator(".venue-link"), /^第一ホール$/);
    await venueMarks(pane);
    await correction("#ticket-pane");
    await link(pane.locator(".external"), "https://example.org/list", /出典を見る/);
    await visible(pane.locator(".outline"), /^詳細を見る$/);
    await sellers("#ticket-pane", false);
    assert.equal(await $(".listing[aria-current=true]").textContent(), await pane.locator("h2").textContent());
    const music = $("article.music .listing");
    const before = await music.boundingBox();
    await music.focus();
    await visible(pane.locator("h2"), /^演奏会$/);
    await sellers("#ticket-pane", true);
    assert.deepEqual(await music.boundingBox(), before);
    assert.equal(await $(".listing[aria-current=true]").innerText(), "演奏会");
    await $("article.cinema .listing").first().click();
    assert.equal(await $("dialog").count(), 0);
    await pane.locator("img.venue-tile").evaluate(img => img.decode());
    await visible(pane.locator("img[alt=TMDB]"));
    await visible(pane.locator(".notice p").first(), /TMDB API.*推薦・認定/);
    await visible(pane.locator(".notice p[lang=en]"), /not endorsed or certified by TMDB/);
    await $("[data-category=music]").click();
    await visible(pane.locator("h2"), /^演奏会$/);
    await sellers("#ticket-pane", true);
    await visible(pane.locator(".venue-link"), /音の家/);
    assert.equal(await pane.locator("img").count(), 0);
    await $("#active button").click();
  }
  async function listings() {
    await noUnsupported();
    await visible($("article.yose .ticket-mark"), /^先着発売中$/);
    assert.equal(await $("article.music .ticket-mark").count(), 0);
    await visible($("article.yose .warning").first(), /更新されていません/);
    await correction("footer");
    await visible($("article.music .tag"), /^音楽$/);
    const sources = ["list", "concert", "post", "list"];
    assert.equal(await $("article").count(), sources.length);
    for (const [index, path] of sources.entries()) {
      const source = $("article").nth(index).locator("a.external");
      await link(source, "https://example.org/" + path, /出典/);
    }
  }
  async function noUnsupported() {
    assert.doesNotMatch(await $("#content").innerText(), /市民館第二ホール|休止中/);
  }
  async function venueMarks(venue) {
    await visible(venue.locator(".partial"), /一部情報/);
    await visible(venue.locator(".warning"), /更新されていません/);
  }
  async function directory() {
    if (view === "会場一覧") await visible($(".place.music .tag"), /^音楽$/);
    const venue = $(".place.yose").filter({ hasText: "第一ホール" });
    await visible(venue.locator(".ticket-mark"), /^先着発売中$/);
    await venueMarks(venue);
    await link(venue.locator("a.external").filter({ hasText: "出典" }), "https://example.org/list", /出典/);
    await correction("footer");
  }
  async function sellers(scope, direct) {
    const links = $(scope + " .sellers a");
    const expected = direct ? [
      ["チケットぴあ", "https://t.pia.jp/show/1"], ["ローチケ", "https://l-tike.com/play/2"],
      ["イープラス", "https://eplus.jp/event/3"],
    ] : [
      ["ぴあで探す", "https://t.pia.jp/pia/search_all.do?kw=" + encodeURIComponent(data.events[2].title)],
      ["ローチケで探す", "https://l-tike.com/search/?keyword=" + encodeURIComponent(data.events[2].title)],
    ];
    assert.equal(await links.count(), expected.length);
    for (const [i, [label, href]] of expected.entries()) {
      await link(links.nth(i), href, new RegExp("^" + label + "$"));
      assert.equal(await links.nth(i).getAttribute("target"), "_blank");
      assert.equal(await links.nth(i).getAttribute("rel"), "noopener noreferrer");
    }
  }
  async function detail() {
    view = "listing detail";
    await link($("dialog .ticket-mark"), "https://ticket.fany.lol/reception/12/34", /FANYチケット 先着発売中/);
    await sellers("dialog", false);
    await visible($("dialog .warning"), /更新されていません/);
    await visible($("dialog p.notice"), /情報が不完全/);
    await link($("dialog .links a"), "https://example.org/list", /出典を見る/);
    await page.keyboard.press("Escape");
    await $("dialog").waitFor({ state: "detached" });
  }
  try {
    // Exercise the poster and both warnings in the same synthetic schedule.
    const ticket = { label: "先着発売中", url: "https://ticket.fany.lol/reception/12/34" };
    data.events.find(e => e.venue_id === "first" && e.time === "18:00").ticket = ticket;
    const film = data.events.find(event => event.venue_id === "cinema");
    const grey = data.venues.find(v => v.id === "blocked");
    data.venues.find(v => v.id === "failure").last_success_at = data.generated_at;
    Object.assign(grey, { previously_succeeded: false, fetch_enabled: true, lat: 34.45, lon: 135.3, official_url: "https://example.org/official" });
    data.events.push({ ...data.events[0], venue_id: grey.id, title: grey.name_ja });
    data.venues.push({ ...data.venues[0], id: "music", name_ja: "音の家", category: "music",
      lat: 34.98, lon: 135.25, status: "fresh" });
    data.events.push({ ...film, date: "2032-01-02", time: "19:00", title: "演奏会", venue_id: "music",
      sellers: { links: ["https://t.pia.jp/show/1", "https://l-tike.com/play/2", "https://eplus.jp/event/3"] },
      origin: "scraped", performers: ["見本楽団"], source_url: "https://example.org/concert" });
    film.poster_url = "https://image.tmdb.org/t/p/w185/film.jpg";
    await page.route("https://image.tmdb.org/t/p/*/film.jpg", route => route.fulfill({
      contentType: "image/svg+xml",
      body: '<svg xmlns="http://www.w3.org/2000/svg" width="342" height="513"/>',
    }));
    // The dark vector style is unavailable offline. Exercise the pale fallback.
    await page.route("https://tiles.openfreemap.org/styles/dark", route => route.abort());
    await page.reload();
    await $("article").first().waitFor();
    await chrome();
    await visible($(".summary summary"), /情報が不完全/);
    await visible($(".list-dates [data-day]").first(), /今日/);
    for (const name of ["前日", "翌日"]) {
      const arrow = $(".list-dates").getByRole("button", { name });
      await visible(arrow);
      await visible(arrow.locator("svg path"));
    }
    await filters();
    await listLayout();
    await listings();
    const poster = $("article.cinema img.venue-tile");
    await visible(poster);
    await poster.evaluate(img => img.decode());
    await $("article.yose .listing").click();
    if (desktop) await $("#ticket-pane .outline").click();
    await detail();

    view = "listing detail";
    await $("article.music .listing").click();
    if (desktop) await $("#ticket-pane .outline").click();
    await sellers("dialog", true);
    await visible($("dialog .tag.music"), /^音楽$/);
    await visible($("dialog details"), /出演者.*見本楽団/s);
    await link($("dialog .links a"), "https://example.org/concert", /出典を見る/);
    await page.keyboard.press("Escape");

    view = "情報";
    await button("情報").click();
    await visible($("dialog p").first(), /非公式/);
    await visible($("dialog p").first(), /音楽/);
    await visible($("dialog p").nth(1), /最終更新 2032-01-02 14:00/);
    await visible($("dialog p").nth(2), /情報が不完全/);
    await correction("dialog");
    const logo = $("dialog img[alt=TMDB]");
    await visible(logo);
    await logo.evaluate(img => img.decode());
    await visible($("dialog .notice p").first(), /TMDB API.*推薦・認定/);
    await visible($("dialog .notice p[lang=en]"), /not endorsed or certified by TMDB/);
    await page.keyboard.press("Escape");

    view = "タイムライン";
    await button(view).click();
    await venueMarks($(".lane.yose").filter({ hasText: "第一ホール" }));
    await noUnsupported();
    await chrome();
    await filters();
    await visible($(".group .tag.music"), /^音楽$/);
    await visible($(".lane.music .block"), /演奏会/);
    await visible($(".lane.yose .block .ticket-mark"), /^先着発売中$/);
    const marked = $(".lane.yose .block:not(.past)");
    assert.ok(await marked.evaluate(block => {
      const title = block.querySelector("span");
      const mark = block.querySelector(".ticket-mark");
      const style = getComputedStyle(title);
      const text = title.getBoundingClientRect();
      const label = mark.getBoundingClientRect();
      const box = block.getBoundingClientRect();
      return style.webkitLineClamp === "2" &&
        Math.abs(text.height - 2 * parseFloat(style.lineHeight)) < 1 &&
        text.top >= block.querySelector("strong").getBoundingClientRect().bottom &&
        text.bottom <= label.top && label.bottom <= box.bottom &&
        label.left >= box.left && label.right <= box.right;
    }), "Two title lines and the sale label must fit inside the timeline block");
    // A marked show must not stretch other starts in its row.
    const plain = await $(".lane.music .block").boundingBox();
    assert.equal((await $(".lane.yose .block.past").first().boundingBox()).height, plain.height);
    assert.ok((await marked.boundingBox()).height > plain.height);
    await $(".lane.yose .block:not(.past)").click();
    await detail();

    view = "地図";
    await button(view).click();
    await visible($(".pin[title*=第一ホール]"));
    await visible($(".pin[title*=第一ホール] .ticket-pin"), /券/);
    await visible($(".maplibregl-canvas"));
    await visible($(".pin.music[aria-label*=音楽] .icon path"));
    assert.equal(await $("#legend .tag.music").textContent(), "音楽");
    if (desktop) await visible($("#legend .tag.music"));
    const toggle = $("#legend .unsupported");
    await visible(toggle, /^未対応の会場も表示$/);
    assert.ok(await toggle.locator("input").isChecked());
    const pin = $(".pin.unsupported[title*=休止中]");
    await visible(pin);
    await pin.click();
    const card = $(".place.unsupported");
    await visible(card, /寄席　見本市.*休止中.*上演情報は未対応/s);
    assert.doesNotMatch(await card.innerText(), /掲載停止中/);
    await link(card.locator("a"), grey.official_url, /公式サイト/);
    await page.goBack();
    await toggle.click();
    assert.equal(await $(".pin.unsupported, .pin.mixed").count(), 0);
    await toggle.click();
    await visible(pin);
    await chrome();
    await filters();
    if (desktop) {
      await visible($(".summary summary"), /情報が不完全/);
      await listings();
    } else {
      await $(".pin[title*=第一ホール]").click();
      await directory();
      await button("一覧").click();
    }

    view = "会場一覧";
    await button(view).click();
    await visible($(".directory"), /会場一覧/);
    await chrome();
    await filters();
    await directory();
    await visible($(".unsupported-section h3"), /^未対応$/);
    const rows = $(".unsupported-section .place");
    assert.equal(await rows.count(), 2);
    await link(rows.last().locator("a"), grey.official_url, /公式サイト/);
    await visible(rows.last(), /休止中/);
    assert.doesNotMatch(await rows.last().innerText(), /掲載停止中/);
    assert.deepEqual(sellerRequests, []);
    assert.deepEqual(errors, []);
  } catch (error) {
    throw new Error(`${width}px ${theme} ${view}: ${error.message}`, { cause: error });
  } finally {
    await page.close();
  }
}
