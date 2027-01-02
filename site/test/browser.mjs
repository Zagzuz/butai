import { chromium } from "playwright-core";

export function launch() {
  return chromium.launch({ channel: "chrome", args: ["--enable-unsafe-swiftshader"] });
}

// Serve only built assets through interception. No requests leave the page.
export const tilePattern = "https://cyberjapandata.gsi.go.jp/xyz/pale/";

export function fixtureServer(errors) {
  const assets = ["index.html", "app.js", "style.css", "schedule.json", "maplibre-gl.js", "maplibre-gl.css",
    "robots.txt", "favicon.svg", "tmdb.svg", "fonts/barlowcondensed.woff2", "fonts/barlowcondensed-OFL.txt"];
  function serve(route) {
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
  }
  return serve;
}

export async function fixturePage(browser, serve, errors, options = {}) {
  const page = await browser.newPage({ viewport: { width: 390, height: 844 }, ...options });
  page.on("pageerror", error => errors.push(error.message));
  await page.route("**/*", serve);
  await page.clock.setFixedTime(new Date("2032-01-02T05:00:00Z"));
  await page.goto("http://localhost/preview/index.html");
  const data = await page.evaluate(async () => (await fetch("./schedule.json")).json());
  await page.route("**/schedule.json", route => route.fulfill({ json: data }));
  return { page, data };
}
