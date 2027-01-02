import { ja, ticketLabels } from "./ja";
export const categories = {
  yose: ja.yose,
  comedy: ja.comedy,
  cinema: ja.cinema,
  theater: ja.theater,
  music: ja.music,
};
export type Category = keyof typeof categories;


export interface Venue {
  closingDate?: string;
  fetch_enabled?: boolean;
  id: string;
  name_ja: string;
  name_en?: string;
  category: Category;
  city: string;
  address: string;
  lat: number;
  lon: number;
  official_url: string;
  schedule_url: string;
  source_url: string;
  coverage: "full" | "partial" | "link_only";
  status: "fresh" | "stale" | "manual" | "disabled" | "blocked";
  last_success_at: string | null;
}

export interface Show {
  venue_id: string;
  title: string;
  date: string;
  time: string | null;
  opening_date_only?: boolean;
  poster_url?: string;
  performers: string[];
  program: string[];
  source_url: string;
  origin: "scraped" | "manual" | "fany";
  fanyStale?: string | null;
  ticket?: { label: typeof ticketLabels[number], url: string };
}

export interface Schedule {
  generated_at: string;
  fany?: { state: "fresh" | "blocked" | "stale", last_success_at: string | null };
  venues: Venue[];
  events: Show[];
}

export function safeUrl(value: string): string | undefined {
  try {
    const url = new URL(value);
    if (["http:", "https:"].includes(url.protocol) && !url.username && !url.password)
      return url.href;
  } catch {
    // Leave the facts readable even when a source link is malformed.
  }
}

const tokyo = new Intl.DateTimeFormat("ja-JP", {
  timeZone: "Asia/Tokyo", year: "numeric", month: "2-digit", day: "2-digit",
  hour: "2-digit", minute: "2-digit", hourCycle: "h23",
});

export function timestamp(instant: Date): string {
  const parts = Object.fromEntries(tokyo.formatToParts(instant).map(p => [p.type, p.value]));
  return `${parts.year}-${parts.month}-${parts.day} ${parts.hour}:${parts.minute}`;
}

export function dateLabel(date: string): string {
  const day = new Date(date);
  return `${day.getUTCMonth() + 1}月${day.getUTCDate()}日（${ja.weekdays[day.getUTCDay()]}）`;
}

export function timeLabel(show: Pick<Show, "time" | "opening_date_only">): string {
  return show.time ?? (show.opening_date_only ? ja.opening : ja.unknown);
}

export const periods = {
  all: ja.all, today: ja.today, tomorrow: ja.tomorrow, tonight: ja.tonight, weekend: ja.weekend,
};
export type Period = keyof typeof periods | `${number}-${number}-${number}`;
export const views = { list: ja.list, timeline: ja.timeline, map: ja.map };
export type View = keyof typeof views;

// Ordered JST starts. The next boundary is exclusive, including for tooltips.
const starts = { morning: "00:00", noon: "12:00", evening: "17:00", night: "18:00" };
export type Bucket = keyof typeof starts;
export const buckets = Object.keys(starts) as Bucket[];
const latestFirst = [...buckets].reverse();
export const labels = { morning: ja.morning, noon: ja.noon, evening: ja.evening, night: ja.night } as const;

export function minutes(time: string) {
  return Number(time.slice(0, 2)) * 60 + Number(time.slice(3));
}

export function range(key: Bucket) {
  const start = starts[key];
  const next = buckets[buckets.indexOf(key) + 1];
  if (!next) return { hint: start + "〜", description: start + "以降" };
  if (key === buckets[0]) return { hint: starts[next] + "より前", description: starts[next] + "より前" };
  const last = minutes(starts[next]) - 1;
  const end = String(Math.floor(last / 60)).padStart(2, "0") + ":" + String(last % 60).padStart(2, "0");
  return { hint: start + "〜" + end, description: start + "から" + end + "まで" };
}

export function bucket(time: string): Bucket {
  return latestFirst.find(key => time >= starts[key]) ?? "morning";
}

// The printed programme subdivides 夜 and also includes untimed listings.
export const slots = [...buckets.map(key => labels[key]), ja.late, ja.untimed] as const;
export function slot(time: string | null) {
  if (time === null) return ja.untimed;
  return time < "21:00" ? labels[bucket(time)] : ja.late;
}

export function shiftDate(date: string, days: number) {
  const day = new Date(date);
  day.setUTCDate(day.getUTCDate() + days);
  return day.toISOString().slice(0, 10);
}

export function timeFilter(period: Period, now: Date, includePastToday = false) {
  const local = timestamp(now);
  const today = local.slice(0, 10);
  const minute = local.slice(11);
  const tomorrow = shiftDate(today, 1);
  const sunday = shiftDate(today, (7 - new Date(today).getUTCDay()) % 7);
  const saturday = shiftDate(sunday, -1);

  return ({ date, time }: Pick<Show, "date" | "time">) => {
    if (date < today || (!includePastToday && date === today && time !== null && time < minute))
      return false;
    switch (period) {
      case "all": return true;
      case "today": return date === today;
      case "tomorrow": return date === tomorrow;
      case "tonight": return date === today && time !== null && bucket(time) === "night";
      case "weekend": return date === saturday || date === sunday;
      default: return date === period;
    }
  };
}

export interface State {
  view: View;
  date: Period;
  cat?: Category;
  tod: Bucket[];
  q: string;
}

export function normalize(text: string) {
  return text.normalize("NFKC").toLowerCase().replace(/\s+/gu, "");
}

// A temporary refusal at a collected venue still needs its existing warning.
const collected = new Set(["ngk", "manzai-gekijyo", "morinomiya-manzai", "morinomiya-owarai", "dotonbori",
  "hanjotei", "kirakukan", "demachiza", "nanagei",
  "dorakutei", "kadoza", "mondo-yose", "shichifukuza", "yonenaritei", "namikiza", "rakugo-museum", "kyozome",
  "theater-seven", "kyoto-cinema", "uplink-kyoto", "waratei", "meta-valley", "holy-mountain",
  "zepp-namba", "zepp-osaka-bayside", "bigcat", "janus", "takutaku", "kyoto-muse", "chicken-george",
  "minamiza", "umegei", "hyogo-pac", "festival-hall", "nara100"]);

export function unsupported(v: Venue) {
  return v.coverage === "link_only" || v.status === "disabled" ||
    (v.status === "blocked" && !collected.has(v.id) && !(v.fetch_enabled && v.id.startsWith("fany-")));
}

export function filterSchedule(data: Schedule, state: State, now: Date) {
  const venues = data.venues.filter(v => !state.cat || state.cat === v.category);
  const scheduled = venues.filter(v => !unsupported(v));
  const ids = new Set(scheduled.map(v => v.id));
  const query = normalize(state.q);
  const timeline = state.view === "timeline";
  const upcoming = timeFilter("all", now, timeline);
  const matches = data.events.filter(e =>
    ids.has(e.venue_id) && upcoming(e) &&
    (!state.tod.length || (e.time !== null && state.tod.includes(bucket(e.time)))) &&
    (!query || [e.title, ...e.performers, ...e.program].some(s => normalize(s).includes(query))));
  const dates = [...new Set(matches.map(e => e.date))].sort();
  const events = matches.filter(timeFilter(state.date, now, timeline));
  const sites = new Set(events.map(e => e.venue_id));
  // The unfiltered map and directory must include halls without a collected schedule.
  const pins = query || state.tod.length || state.date !== "all"
    ? venues.filter(v => sites.has(v.id)) : venues;
  return { venues, scheduled, pins, events, dates, matches };
}

export function isDate(value: string): value is Exclude<Period, keyof typeof periods> {
  if (!/^\d{4}-\d\d-\d\d$/.test(value)) return false;
  const d = new Date(value);
  return Number.isFinite(+d) && d.toISOString().startsWith(value);
}

function isView(value: string | null): value is View {
  return value !== null && Object.hasOwn(views, value);
}

export function parseState(search: string, saved: string | null = null): State {
  const params = new URLSearchParams(search);
  const view = params.get("view");
  const date = params.get("date") ?? "";
  const cat = params.get("cat");
  const tod = params.get("tod")?.split(",");
  return {
    view: isView(view) ? view : isView(saved) ? saved : "list",
    date: isDate(date) || Object.hasOwn(periods, date) ? date as Period : "all",
    cat: cat && Object.hasOwn(categories, cat) ? cat as Category : undefined,
    tod: buckets.filter(key => tod?.includes(key)),
    q: params.get("q") ?? "",
  };
}

export function stateUrl(current: string, state: State) {
  const url = new URL(current);
  const params = new URLSearchParams({ view: state.view });
  if (state.date !== "all") params.set("date", state.date);
  if (state.cat) params.set("cat", state.cat);
  if (state.tod.length) params.set("tod", state.tod.join(","));
  if (state.q) params.set("q", state.q);
  url.search = params.toString();
  return url;
}
