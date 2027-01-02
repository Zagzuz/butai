import type { Schedule, Venue, Show } from "../src/schedule";

const base: Venue = {
  id: "first", name_ja: "第一ホール", category: "yose", city: "見本市",
  address: "見本市1", lat: 34.7, lon: 135.5, coverage: "partial",
  official_url: "https://example.org/", schedule_url: "https://example.org/list",
  source_url: "https://example.org/list", status: "stale",
  last_success_at: "2031-12-31T14:59:00Z",
};
const show: Show = {
  venue_id: "first", date: "2032-01-02", time: "18:00", origin: "scraped",
  title: "<img src=x onerror=alert(1)>", performers: ["<script>"], program: ["演目"],
  source_url: "javascript:alert(1)",
};

export const fixture: Schedule = {
  generated_at: "2032-01-02T05:00:00Z",
  venues: [
    base,
    { ...base, id: "second", name_ja: "市民館第二ホール", category: "comedy",
      status: "disabled", coverage: "link_only", last_success_at: null,
      official_url: "data:text/html,test", source_url: "//invalid" },
    { ...base, id: "cinema", name_ja: "第三映画館", category: "cinema", lat: 35,
      status: "manual", coverage: "full" },
    { ...base, id: "theater", name_ja: "劇場", category: "theater", lon: 135.2,
      status: "fresh", coverage: "full" },
    { ...base, id: "blocked", name_ja: "休止中", lon: 135.8, status: "blocked", previously_succeeded: true, last_success_at: null },
    // Just above the east pin, within the overview label clearance at desktop size.
    { ...base, id: "failure", name_ja: "未取得", lat: 34.745, lon: 135.78, last_success_at: null },
  ],
  events: [
    { ...show, time: "13:30", title: "新春特別公演の昼席" },
    { ...show, time: "13:59", title: "終了" },
    show,
    { ...show, venue_id: "cinema", date: "2032-01-03", time: null, title: "映画の会",
      source_url: "https://example.org/post", origin: "manual" },
    { ...show, venue_id: "cinema", date: "2032-01-05", time: null, title: "新作",
      opening_date_only: true, source_url: "https://example.org/list" },
  ],
};
