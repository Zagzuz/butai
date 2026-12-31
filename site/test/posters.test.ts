import { afterEach, expect, spyOn, test } from "bun:test";
import { mkdtemp, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { filmFor, matchPoster } from "../scripts/film";
import { addPosters } from "../scripts/posters";
import { posterPath } from "../src/poster";
import type { Schedule, Show } from "../src/schedule";
import { fixture } from "./fixture";

const movie = {
  title: "見本の映画", original_title: "A Test", release_date: "1999-05-01", poster_path: "/test-1_A.jpg",
};
const url = "https://image.tmdb.org/t/p/w185/test-1_A.jpg";
const show = (title = movie.title, venue_id = "cinema"): Show =>
  ({ ...fixture.events[3]!, title, program: [title], venue_id });
const page = (...results: unknown[]) => ({
  page: 1, total_pages: results.length ? 1 : 0, total_results: results.length, results,
});
const film = filmFor(show())!;

test("strip format suffixes, preserve prefixes, normalize width, case, punctuation and spacing", () => {
  for (const suffix of ["〈デジタル版〉", "【先行上映】", "＜再上映＞", "4K", "４Ｋリマスター",
    "4Kデジタルリマスター版", "4Kレストア版", "デジタルリマスター", "字幕版", "吹替版",
    "日本語吹替版", "劇場版", "４Ｋ 字幕版 ＜アンコール上映＞", "（字幕版）", "（4K リマスター版）"]) {
    const item = show("【公開記念】Ａ　Te・st！ " + suffix);
    const original = item.title;
    const found = filmFor(item)!;
    expect(found.query).toBe("A Te・st!");
    expect(found.key).toBe("atest");
    expect(matchPoster(found, page(movie))).toBe(movie.poster_path);
    expect(item.title).toBe(original);
  }
  expect(filmFor(show("劇場版 見本の映画"))?.key).toBe("劇場版見本の映画");
  expect(filmFor(show("1984"))).toEqual({ query: "1984", key: "1984", year: undefined });
  expect(filmFor(show("【予告】"))).toBeUndefined();
  expect(filmFor(show("あ".repeat(257)))).toBeUndefined();
});

test("reject programmes before stripping their labels", () => {
  for (const text of ["特集", "短編作品集", "日替わり", "談義", "大学", "映画祭", "講演", "講義", "講座",
    "トークショー", "対談", "２本立て", "同時上映", "フェスティバル", "舞台挨拶", "プログラム",
    "『甲』『乙』", "甲＋乙", "甲／乙", "Double Feature", "Lecture", "Festival", "Talk"]) {
    expect(filmFor(show("見本の映画【" + text + "】"))).toBeUndefined();
  }
  expect(filmFor({ ...show(), program: [movie.title, "別の映画"] })).toBeUndefined();
  expect(filmFor({ ...show(), program: ["1999年", "2005年"] })).toBeUndefined();
});

test("require one exact normalized title on a complete page even if only one film has art", () => {
  const namesake = { ...movie, release_date: "2010-01-01", poster_path: null };
  expect(matchPoster(film, page(movie))).toBe(movie.poster_path);
  expect(matchPoster(film, page(movie, namesake))).toBeNull();
  expect(matchPoster(film, page(namesake))).toBeNull();
  expect(matchPoster(film, page({ ...movie, title: "見本の映画2" }))).toBeNull();
  expect(matchPoster(film, { ...page(movie), total_pages: 2, total_results: 21 })).toBeNull();
  const hinted = filmFor(show("見本の映画（１９９９年製作）"))!;
  expect(hinted.year).toBe(1999);
  expect(hinted.query).toBe(movie.title);
  expect(filmFor({ ...show(), program: [movie.title, "1999年"] })).toEqual(hinted);
  expect(matchPoster(hinted, page(movie, namesake))).toBe(movie.poster_path);
  expect(matchPoster(hinted, page(movie, { ...namesake, release_date: "" }))).toBeNull();
  for (const release_date of ["1998-01-01", "2000-01-01"])
    expect(matchPoster(hinted, page({ ...movie, release_date }))).toBe(movie.poster_path);
  for (const release_date of ["", "2001-01-01", "1997-01-01"])
    expect(matchPoster(hinted, page({ ...movie, release_date }))).toBeNull();
  expect(() => matchPoster(hinted, page({ ...movie, release_date: "1999-02-30" }))).toThrow();
});

test("only allow simple TMDB JPG paths", () => {
  expect(posterPath("/" + "x".repeat(128) + ".jpg")).toBeTrue();
  for (const bad of [null, 1, "/.jpg", "/x.png", "/x.jpg?q", "/x.jpg#x", "/%2f.jpg",
    "/x.jpg\n", "/../x.jpg", "//other/x.jpg", "/" + "x".repeat(129) + ".jpg"])
    expect(posterPath(bad)).toBeFalse();
});

const token = "synthetic.bearer.value";
const apiKey = "aB09".repeat(8);
const start = Date.parse(fixture.generated_at);
const noDelay = async () => {};
let dir: string;
afterEach(async () => {
  if (dir) await rm(dir, { recursive: true, force: true });
});

async function files() {
  dir = await mkdtemp(join(tmpdir(), "butai-posters-"));
  const schedule = join(dir, "schedule.json"), cache = join(dir, "poster-cache.json");
  const write = (events: Show[], day = 0) => Bun.write(schedule, JSON.stringify({
    ...fixture, generated_at: new Date(start + day * 86_400_000).toISOString(), events,
  }));
  const read = async (): Promise<Schedule> => Bun.file(schedule).json();
  return { schedule, cache, write, read };
}

test("deduplicate screenings, separate years, exclude all other categories and keep JWTs in the header", async () => {
  const { schedule, cache, write, read } = await files();
  const events = [show(), show("見本の映画 ４Ｋ"), show("見本の映画（1999）"),
    ...["first", "second", "theater", "missing"].map(id => show(movie.title, id)), show("見本の映画【特集】")];
  await write(events);
  const calls: [URL, RequestInit][] = [];
  let pauses = 0;
  const stats = await addPosters(schedule, cache, token, async (url, options) => {
    calls.push([url, options]);
    return Response.json(page({ ...movie, overview: "ignored" }));
  }, async () => { pauses++; });
  expect(stats).toEqual({ requests: 2, matched: 3 });
  expect(pauses).toBe(1);
  expect(calls.map(([url]) => url.searchParams.get("year"))).toEqual([null, "1999"]);
  for (const [url, options] of calls) {
    expect(url.origin + url.pathname).toBe("https://api.themoviedb.org/3/search/movie");
    expect(url.searchParams.get("language")).toBe("ja-JP");
    expect(url.searchParams.get("region")).toBe("JP");
    expect(url.searchParams.get("query")).toBe(movie.title);
    expect(url.href).not.toContain(token);
    expect(options.redirect).toBe("manual");
    expect(options.signal).toBeInstanceOf(AbortSignal);
    expect(new Headers(options.headers).get("Authorization")).toBe("Bearer " + token);
    expect(new Headers(options.headers).get("User-Agent")).toBe("butai/0.1 (+https://github.com/Zagzuz/butai)");
  }
  expect((await read()).events).toEqual(events.map((e, i) => i < 3 ? { ...e, poster_url: url } : e));
  expect(await Bun.file(schedule).text()).not.toContain(token);
  const publicCache = await Bun.file(cache).text();
  for (const excluded of [token, movie.title, "overview", "ignored"]) expect(publicCache).not.toContain(excluded);
});

test("normalize quoted and prefixed credentials and report only format flags", async () => {
  const { schedule, cache, write } = await files();
  const logs = spyOn(console, "log").mockImplementation(() => {});
  try {
    for (const [raw, value, flags] of [
      [token, token, []],
      [` \t${token}\r\n`, token, ["whitespace"]],
      [`"Bearer ${token}"\n`, token, ["whitespace", "quotes", "prefix"]],
      [`bEaReR  ' ${token} '`, token, ["quotes", "prefix"]],
      [`'${apiKey}'`, apiKey, ["quotes"]],
      [` Bearer "${apiKey}" `, apiKey, ["whitespace", "quotes", "prefix"]],
      ...[apiKey.slice(1), apiKey + "a", apiKey.slice(1) + "z", "part..part"].map(value => [value, value, []] as const),
    ] as const) {
      const expected = new Set<string>(flags);
      const hex = value === apiKey;
      await write([show()]);
      await Bun.write(cache, "{}");
      logs.mockClear();
      const calls: [URL, RequestInit][] = [];
      const result = await addPosters(schedule, cache, raw, async (url, options) => {
        calls.push([url, options]);
        return Response.json(page(movie));
      }, noDelay);
      expect(result).toEqual({ requests: 1, matched: 1 });
      const [request, options] = calls[0]!;
      expect(options.redirect).toBe("manual");
      expect(request.searchParams.getAll("api_key")).toEqual(hex ? [value] : []);
      expect(new Headers(options.headers).get("Authorization")).toBe(hex ? null : "Bearer " + value);
      expect(logs.mock.calls).toEqual([[
        `TMDB credential format: surrounding whitespace=${expected.has("whitespace")}, quotes=${expected.has("quotes")}, ` +
        `Bearer prefix=${expected.has("prefix")}, JWT-like=${value === token}, 32-hex key=${hex}`,
      ]]);
      for (const file of [schedule, cache]) expect(await Bun.file(file).text()).not.toContain(value);
    }
    await write([show()]);
    for (const empty of [" \n", "''", "Bearer ", ' "Bearer  " ', "Bearer ''"]) {
      expect(await addPosters(schedule, cache, empty, async () => Response.json(page(movie)), noDelay))
        .toEqual({ requests: 0, matched: 0 });
    }
  } finally {
    logs.mockRestore();
  }
});

test("diagnose HTTP and network failures without leaking a key, URL, headers or response", async () => {
  const { schedule, cache, write } = await files();
  await write([show(), show("別の新作")]);
  const warnings = spyOn(console, "warn").mockImplementation(() => {});
  const errors = spyOn(console, "error").mockImplementation(() => {});
  const logs = spyOn(console, "log").mockImplementation(() => {});
  try {
    for (const [reason, fail] of [
      ...[302, 401, 403, 429, 500].map(status => [`HTTP ${status}`, (url: URL) =>
        new Response(url.href, { status, statusText: apiKey, headers: { Location: url.href } })] as const),
      ["HTTP 200 without a body", () => new Response(null)],
      ["HTTP 200 oversized response", () => new Response(" ".repeat(512 * 1024 + 1))],
      ["TimeoutError", (url: URL) => { throw new DOMException(url.href, "TimeoutError"); }],
      ["Error ConnectionRefused", (url: URL) => {
        throw Object.assign(new Error(url.href), { code: "ConnectionRefused" });
      }],
      ["TypeError ECONNRESET", (url: URL) => { throw new TypeError(url.href, { cause: { code: "ECONNRESET" } }); }],
      ["Error", (url: URL) => { throw Object.assign(new Error(url.href), { name: apiKey, code: url.href }); }],
    ] as const) {
      warnings.mockClear();
      const result = await addPosters(schedule, cache, apiKey, async url => fail(url), noDelay);
      expect(result).toEqual({ requests: 1, matched: 0 });
      expect(warnings.mock.calls).toEqual([[`TMDB search unavailable (${reason}). Using cached posters only.`]]);
      expect(await Bun.file(cache).text()).toBe("{}");
    }
    await write([show()]);
    const reflected = { ...movie, poster_path: "/" + apiKey + ".jpg" };
    expect(await addPosters(schedule, cache, apiKey, async () => Response.json(page(reflected)), noDelay))
      .toEqual({ requests: 1, matched: 0 });
    expect(await Bun.file(cache).text()).toBe("{}");
    expect(await Bun.file(schedule).text()).not.toContain(apiKey);
    expect(errors).not.toHaveBeenCalled();
    for (const spy of [logs, warnings]) expect(spy.mock.calls.flat().join(" ")).not.toContain(apiKey);
  } finally {
    for (const spy of [warnings, errors, logs]) spy.mockRestore();
  }
});

test("daily cache hits, miss expiry at 14 days, hit expiry at 180 days, empty secret", async () => {
  const { schedule, cache, write, read } = await files();
  const events = [show(), show("別の映画")];
  const request = async (url: URL) => Response.json(url.searchParams.get("query") === movie.title ? page(movie) : page());
  for (const [day, requests] of [[0, 2], [1, 0], [13, 0], [14, 1], [179, 1], [180, 1]] as const) {
    await write(events, day);
    expect(await addPosters(schedule, cache, token, request, noDelay)).toEqual({ requests, matched: 1 });
    expect((await read()).events[0]?.poster_url).toBe(url);
  }
  await write(events, 181);
  expect(await addPosters(schedule, cache, "", request, noDelay)).toEqual({ requests: 0, matched: 0 });
  expect((await read()).events).toEqual(events);
});

test("the daily cap defers unknown titles without losing earlier hits or caching unattempted misses", async () => {
  const { schedule, cache, write } = await files();
  const events = [show(), ...Array.from({ length: 200 }, (_, i) => show("映画番号" + i)), show()];
  const request = async (url: URL) => Response.json(url.searchParams.get("query") === movie.title ? page(movie) : page());
  await write(events);
  expect(await addPosters(schedule, cache, token, request, noDelay)).toEqual({ requests: 200, matched: 2 });
  await write(events, 1);
  expect(await addPosters(schedule, cache, token, request, noDelay)).toEqual({ requests: 1, matched: 2 });
});

test("ignore corrupt, oversized, future and tampered cache data", async () => {
  const { schedule, cache, write } = await files();
  const run = () => addPosters(schedule, cache, token, async () => Response.json(page(movie)), noDelay);
  await write([show()]);
  for (const damaged of ["{", " ".repeat(2 * 1024 * 1024 + 1)]) {
    await Bun.write(cache, damaged);
    expect((await run()).requests).toBe(1);
  }
  const key = Object.keys(await Bun.file(cache).json())[0]!;
  for (const entry of [{ checked: start, path: "//other/film.jpg" }, { checked: start + 1, path: "/ok.jpg" }]) {
    await Bun.write(cache, JSON.stringify({ [key]: entry }));
    expect((await run()).requests).toBe(1);
  }
});

test("search failures preserve later hits, never log the token or cache an outage as a miss", async () => {
  const { schedule, cache, write, read } = await files();
  await write([show()]);
  await addPosters(schedule, cache, token, async () => Response.json(page(movie)), noDelay);
  const before = await Bun.file(cache).text();
  const warnings = spyOn(console, "warn").mockImplementation(() => {});
  const errors = spyOn(console, "error").mockImplementation(() => {});
  const logs = spyOn(console, "log").mockImplementation(() => {});
  try {
    for (const fail of [
      () => { throw new DOMException(token, "TimeoutError"); },
      () => { throw new Error("Authorization: Bearer " + token); },
      () => new Response(token, { status: 429 }), () => new Response(token, { status: 500 }),
      () => new Response("{"), () => new Response(" ".repeat(512 * 1024 + 1)),
      () => Response.json({}), () => Response.json({ ...page(movie), total_results: 2 }),
      () => Response.json(page(movie, {})), () => Response.json(page({ ...movie, poster_path: "/../bad.jpg" })),
    ]) {
      await write([show("新作"), show("新作"), show()], 1);
      const result = await addPosters(schedule, cache, token, async () => fail(), noDelay);
      expect(result).toEqual({ requests: 1, matched: 1 });
      expect((await read()).events.map(e => e.poster_url)).toEqual([undefined, undefined, url]);
      expect(await Bun.file(cache).text()).toBe(before);
      expect(await Bun.file(schedule).text()).not.toContain(token);
    }
    await write([show("新作"), show("別の新作"), show("三つ目"), show("四つ目"), show()]);
    for (const [response, requests] of [[new Response("", { status: 401 }), 1], [Response.json({}), 3]] as const) {
      expect(await addPosters(schedule, cache, token, async () => response.clone(), noDelay))
        .toEqual({ requests, matched: 1 });
    }
    await write([show("壊れた応答"), show("新作")]);
    const partial = await addPosters(schedule, cache, token, async url =>
      Response.json(url.searchParams.get("query") === "新作" ? page({ ...movie, title: "新作" }) : {}), noDelay);
    expect(partial).toEqual({ requests: 2, matched: 1 });
    expect(warnings).toHaveBeenCalled();
    for (const spy of [warnings, errors, logs]) expect(spy.mock.calls.flat().join(" ")).not.toContain(token);
  } finally {
    for (const spy of [warnings, errors, logs]) spy.mockRestore();
  }
});
