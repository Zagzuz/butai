import { expect, test } from "bun:test";
import { dateLabel, safeUrl, sellerLinks, timeFilter, timeLabel, timestamp } from "../src/schedule";

test("only confirmed opening dates get the opening label", () => {
  expect(timeLabel({ time: null, opening_date_only: true })).toBe("公開日");
  expect(timeLabel({ time: null })).toBe("未定");
  expect(timeLabel({ time: "14:30" })).toBe("14:30");
});

test("Tokyo midnight, minute boundary and unknown times", () => {
  const now = new Date("2026-12-31T15:01:59Z");
  expect(timestamp(now)).toBe("2027-01-01 00:01");
  expect(dateLabel("2027-01-01")).toBe("1月1日（金）");
  const upcoming = timeFilter("all", now);
  expect(upcoming({ date: "2026-12-31", time: null })).toBe(false);
  expect(upcoming({ date: "2027-01-01", time: "00:00" })).toBe(false);
  expect(upcoming({ date: "2027-01-01", time: "00:01" })).toBe(true);
  expect(upcoming({ date: "2027-01-01", time: null })).toBe(true);
  expect(upcoming({ date: "2027-01-02", time: "00:00" })).toBe(true);
});

test("tonight requires a known time at or after 18:00 and still upcoming", () => {
  const tonight = timeFilter("tonight", new Date("2026-12-31T23:00:00Z"));
  const date = "2027-01-01";
  for (const time of [null, "17:59"]) expect(tonight({ date, time })).toBe(false);
  for (const time of ["18:00", "23:59"]) expect(tonight({ date, time })).toBe(true);
  expect(tonight({ date: "2027-01-02", time: "18:00" })).toBe(false);
  const late = timeFilter("tonight", new Date("2027-01-01T10:00:00Z"));
  expect(late({ date, time: "18:59" })).toBe(false);
});

test("every weekday through Sunday picks only the remaining weekend across New Year", () => {
  const week = Array.from({ length: 14 }, (_, i) =>
    new Date(Date.UTC(2026, 11, 28 + i)).toISOString().slice(0, 10));
  for (const [i, today] of week.entries()) {
    const weekend = timeFilter("weekend", new Date(today));
    const sunday = i < 7 ? 6 : 13;
    expect(week.filter(date => weekend({ date, time: null })))
      .toEqual(week.slice(Math.max(i, sunday - 1), sunday + 1));
    expect(weekend({ date: today, time: "08:59" })).toBe(false);
  }
});

test("only absolute public HTTP(S) links pass", () => {
  for (const url of ["javascript:alert(1)", "java\nscript:alert(2)", "//bad", "data:text/html,x",
    "file:///a", "/", "", "https://name:secret@example.org", "blob:https://example.org/1"])
    expect(safeUrl(url)).toBeUndefined();
  expect(safeUrl("HTTP://example.org")).toBe("http://example.org/");
  expect(safeUrl("https://example.org/a?b=1&c=2")).toBe("https://example.org/a?b=1&c=2");
});

test("use only seller event hosts, otherwise encode the exact title locally even with codes", () => {
  const title = "見本 + 演奏 & #1/?";
  const bad = ["javascript:alert(1)", "https://t.pia.jp.invalid/show", "https://noteplus.jp/event",
    "https://pia.jp@else.invalid/t", "https://user@l-tike.com/t", "https://eplus.jp/", "https://pia.jp:8080/t"];
  for (const sellers of [undefined, { links: bad }, { p_codes: ["012345"], l_codes: ["01234"] }]) {
    const results = sellerLinks({ title, sellers });
    expect(results.map(link => link.label)).toEqual(["ぴあで探す", "ローチケで探す"]);
    expect(new URL(results[0]!.href).searchParams.get("kw")).toBe(title);
    expect(new URL(results[1]!.href).searchParams.get("keyword")).toBe(title);
    expect(results.every(link => !link.direct)).toBe(true);
  }
  const href = "https://eplus.jp/show/123";
  expect(sellerLinks({ title, sellers: { links: [...bad, href, href] } }))
    .toEqual([{ label: "イープラス", href, direct: true }]);
});
