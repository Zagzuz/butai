export const categories = {
  yose: "寄席",
  comedy: "お笑い",
  cinema: "映画",
  theater: "演劇",
};
export type Category = keyof typeof categories;
export type Period = "all" | "tonight" | "weekend";

export interface Venue {
  id: string;
  name_ja: string;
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
  performers: string[];
  program: string[];
  source_url: string;
  origin: "scraped" | "manual";
}

export interface Schedule {
  generated_at: string;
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
  return `${day.getUTCMonth() + 1}月${day.getUTCDate()}日（${"日月火水木金土"[day.getUTCDay()]}）`;
}

export function timeLabel(show: Pick<Show, "time" | "opening_date_only">): string {
  return show.time ?? (show.opening_date_only ? "公開日" : "未定");
}

export function timeFilter(period: Period, now: Date) {
  const local = timestamp(now);
  const today = local.slice(0, 10);
  const minute = local.slice(11);
  // Do calendar arithmetic on Tokyo date labels, independent of the browser zone.
  const end = new Date(today);
  end.setUTCDate(end.getUTCDate() + (7 - end.getUTCDay()) % 7);
  const sunday = end.toISOString().slice(0, 10);
  end.setUTCDate(end.getUTCDate() - 1);
  const saturday = end.toISOString().slice(0, 10);

  return ({ date, time }: Pick<Show, "date" | "time">) => {
    if (date < today || (date === today && time !== null && time < minute)) return false;
    if (period === "tonight") return date === today && time !== null && time >= "18:00";
    if (period === "weekend") return date === saturday || date === sunday;
    return true;
  };
}
