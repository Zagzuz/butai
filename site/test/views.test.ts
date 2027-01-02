import { expect, test } from "bun:test";
import {
  bucket, buckets, categories, filterSchedule, normalize, parseState, periods, range, slot, stateUrl,
  timeFilter, stopped, unsupported, views, type Period, type Show, type Venue,
} from "../src/schedule";
import { axis, layout, timelineDate } from "../src/layout";
import { badgePeriod, monograms } from "../src/tiles";
import catalog from "../../butai.toml";
import { fixture } from "./fixture";
import { directory } from "../directory";

const now = new Date(fixture.generated_at);
const today = "2032-01-02";
const show = (time: string | null, extra: Partial<Show> = {}): Show =>
  ({ ...fixture.events.find(e => e.time === "18:00")!, time, ...extra });

test("every catalog venue has a distinct single character from its Japanese name", () => {
  const sites: { id: string; name_ja: string }[] = catalog.sites;
  expect([...monograms.keys()].sort()).toEqual(sites.map(v => v.id).sort());
  expect(new Set(monograms.values()).size).toBe(sites.length);
  for (const venue of sites) {
    const letter = monograms.get(venue.id)!;
    expect(Array.from(letter)).toHaveLength(1);
    expect(venue.name_ja).toContain(letter);
  }
});

test("only the collected and manual venues can supply results", () => {
  const sites: { id: string; fetch_enabled: boolean }[] = catalog.sites;
  const venues = [
    ...sites.map<Venue>(v => ({
      ...fixture.venues[0]!, ...v,
      last_success_at: v.fetch_enabled || v.id === "waratei" ? fixture.generated_at : null,
      status: v.fetch_enabled ? "fresh" : v.id === "waratei" ? "manual" : "disabled",
    })),
    ...directory,
  ];
  const ids = new Set(venues.map(v => v.id));
  expect(ids.size).toBe(venues.length);
  expect(new Set(venues.map(v => v.name_ja)).size).toBe(venues.length);
  for (const v of venues.filter(v => v.status === "fresh"))
    expect(unsupported({ ...v, status: "blocked" })).toBe(false);
  const supported = sites.filter(v => v.fetch_enabled || v.id === "waratei").map(v => v.id);
  expect(venues.filter(v => !unsupported(v)).map(v => v.id)).toEqual(supported);
  for (const v of directory) {
    expect(v.city).toBeTruthy();
    expect(v.lat).toBeWithin(34, 36);
    expect(v.lon).toBeWithin(134, 137);
    expect(new URL(v.official_url).protocol).toBe("https:");
  }
  const events = venues.map(v => show("18:00", { venue_id: v.id, title: "公演" }));
  for (const view of ["list", "timeline", "map"]) {
    for (const filter of ["", "&q=公演", "&tod=night", "&date=today", ...Object.keys(categories).map(key => "&cat=" + key)]) {
      const state = parseState("?view=" + view + filter);
      const result = filterSchedule({ ...fixture, venues, events }, state, now);
      const expected = venues.filter(v => supported.includes(v.id) && (!state.cat || v.category === state.cat));
      expect(result.events.map(e => e.venue_id)).toEqual(expected.map(v => v.id));
      expect(result.scheduled).toEqual(expected);
      if (view === "map") expect(result.pins.filter(v => !unsupported(v))).toEqual(expected);
    }
  }
});

test("never-delivered sources keep grey pins until their first success", () => {
  const rooms: Venue[] = catalog.sites.filter((v: Venue) => v.id.startsWith("fany-"));
  expect(rooms).toHaveLength(34);
  for (const site of [...rooms, fixture.venues[0]!]) {
    const refused: Venue = { ...site, status: "blocked", last_success_at: null };
    expect(unsupported(refused)).toBe(true);
    expect(stopped(refused)).toBe(false);
    expect(unsupported({ ...refused, status: "stale" })).toBe(true);
    for (const status of ["blocked", "disabled"] as const) {
      const prior = { ...refused, status, previously_succeeded: true };
      expect(unsupported(prior)).toBe(false);
      expect(stopped(prior)).toBe(true);
    }
  }
  const venues = rooms.map(v => ({ ...v, status: "blocked" as const, last_success_at: null }));
  const result = filterSchedule({ ...fixture, venues }, parseState("?view=map"), now);
  expect(result.pins.filter(unsupported)).toEqual(venues);
  expect(result.scheduled).toEqual([]);
});

test("opening dates, missing and invalid starts never get badges", () => {
  for (const time of [null, "", "9:00", "17:60", "24:00", "12:30:00", "12:3", "xx:yy"])
    expect(badgePeriod({ time })).toBeNull();
  expect(badgePeriod({ time: "17:00", opening_date_only: true })).toBeNull();
});

test("all JST minutes belong to one quick filter and one programme section", () => {
  const counts = { morning: 0, noon: 0, evening: 0, night: 0 };
  const tonight = timeFilter("tonight", now);
  for (let i = 0; i < 1440; i++) {
    const time = new Date(i * 60000).toISOString().slice(11, 16);
    counts[bucket(time)]++;
    expect(badgePeriod({ time })).toBe(bucket(time));
    expect(bucket(time)).toBe(i < 720 ? "morning" : i < 1020 ? "noon" : i < 1080 ? "evening" : "night");
    expect(tonight({ date: today, time })).toBe(i >= 1080);
    expect(slot(time)).toBe(i < 720 ? "午前" : i < 1020 ? "昼" : i < 1080 ? "夕" : i < 1260 ? "夜" : "レイト");
  }
  expect(counts).toEqual({ morning: 720, noon: 300, evening: 60, night: 360 });
  expect(slot(null)).toBe("公開日・時刻未定");
  expect(buckets.map(b => range(b).hint)).toEqual(["12:00より前", "12:00〜16:59", "17:00〜17:59", "18:00〜"]);
  expect(range("night").description).toBe("18:00以降");
});

test("morning and noon split at midday in every view without matching unknown starts", () => {
  const events = ["00:00", "11:59", "12:00", "16:59", "17:00", null].map(time =>
    show(time, { date: "2032-01-03" }));
  for (const view of Object.keys(views)) {
    const run = (tod: string) => filterSchedule({ ...fixture, events }, parseState(`?view=${view}&tod=${tod}`), now);
    expect(run("morning").events).toEqual(events.slice(0, 2));
    expect(run("noon").events).toEqual(events.slice(2, 4));
    expect(run("noon,morning").events).toEqual(events.slice(0, 4));
  }
});

test("searches individual facts across venues and intersects date, category and OR times", () => {
  expect(normalize("　ＳｈＯＷ  ｶﾞ\t")).toBe("showガ");
  const events = [
    show("16:59", { title: "ＳＨＯＷ ガ" }), show("17:00", { performers: ["Show ガ"] }),
    show("17:59", { program: ["showガ"] }), show("18:00", { venue_id: "cinema", title: "SHOWガ" }),
    show(null, { title: "showガ" }), show("19:00", { title: "show", performers: ["ガ"] }),
    show("19:00", { title: "showガ", date: "2032-01-03" }),
  ];
  const run = (params: string) => filterSchedule({ ...fixture, events },
    parseState("?q=sHow%20ｶﾞ" + params), now);
  expect(run("").events).toHaveLength(6);
  expect(run("&date=today&tod=evening,night").events).toEqual(events.slice(1, 4));
  expect(run("&cat=yose&tod=night&date=today").pins).toEqual([]);
  expect(run("&date=tomorrow").events).toEqual(events.slice(-1));
  expect(run("&date=2032-01-02&tod=noon").events).toEqual(events.slice(0, 1));
  expect(run("&date=tonight").dates).toEqual([today, "2032-01-03"]);
  expect(run("&date=tonight").pins.map(v => v.id)).toEqual(["cinema"]);
  expect(filterSchedule(fixture, parseState(""), now).pins).toEqual(fixture.venues);
});

test("URL round trips date choices, Unicode, categories and every time combination under Pages", () => {
  for (const view of Object.keys(views)) {
    for (const date of [...Object.keys(periods), "2032-02-29"]) {
      for (const cat of [...Object.keys(categories), ""]) {
        for (let mask = 0; mask < 2 ** buckets.length; mask++) {
          const tod = buckets.filter((_, i) => mask & (1 << i));
          const state = parseState(`?view=${view}&date=${date}&cat=${cat}&tod=${tod}&q=落語%26%2B`);
          expect(state).toMatchObject({ view, date, cat: cat || undefined, tod, q: "落語&+" });
          const url = stateUrl("https://example.org/butai/?old=1", state);
          expect(url.pathname).toBe("/butai/");
          expect(parseState(url.search, "map")).toEqual(state);
        }
      }
    }
  }
});

test("invalid values are ignored and saved views never override explicit choices", () => {
  for (const value of ["__proto__", "constructor", "2032-02-30", "2032-00-01", "2032-1-1", "x"])
    expect(parseState(`?view=${value}&cat=${value}&date=${value}&tod=${value}`, value))
      .toEqual(parseState(""));
  expect(parseState("?tod=night,noon,night,x", "timeline")).toMatchObject({
    view: "timeline", tod: ["noon", "night"],
  });
  expect(parseState("?view=list", "map").view).toBe("list");
});

test("only the timeline retains earlier starts today and its empty day remains selectable", () => {
  const data = { ...fixture, events: [show("13:59"), show("14:00"), show(null, { date: "2032-01-01" })] };
  expect(filterSchedule(data, parseState(""), now).events).toHaveLength(1);
  expect(filterSchedule(data, parseState("?view=timeline"), now).events).toEqual(data.events.slice(0, 2));
  for (const date of Object.keys(periods) as Period[])
    expect(timelineDate(date, [], today)).toBe(["tomorrow", "weekend"].includes(date) ? "2032-01-03" : today);
  expect(timelineDate("2032-01-15", [], today)).toBe("2032-01-15");
});

test("timeline bounds include early and late starts, the full final block and now", () => {
  expect(axis([show(null)])).toEqual({ start: 9, end: 23 });
  expect(axis([show("08:30"), show("23:59")])).toEqual({ start: 8, end: 25 });
  expect(axis([show("22:00")], "00:00")).toEqual({ start: 0, end: 23 });
});

test("stable lanes stack ties and close starts, reuse after 60 minutes and exclude untimed entries", () => {
  const events = [show(null), show("11:00"), show("10:00"), show("10:59"), show("10:00"),
    show(null, { opening_date_only: true }), show("11:59")];
  const result = layout(events);
  expect(result.lanes).toBe(3);
  expect(result.blocks.map(b => [events.indexOf(b.show), b.lane])).toEqual([
    [2, 0], [4, 1], [3, 2], [1, 0], [6, 1],
  ]);
  expect(result.untimed).toEqual([events[0]!, events[5]!]);
  expect(layout([])).toEqual({ blocks: [], lanes: 0, untimed: [] });
});
