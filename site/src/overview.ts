import { ja } from "./ja";
import { showDetail } from "./programme";
import {
  bucket, dateLabel, minutes, shiftDate, timestamp, type Period, type Show, type Venue,
} from "./schedule";
import { button, element, incomplete, lastSuccess, stale } from "./ui";

// Measure complete rows in their actual typeface and width. Reserve one per
// section, then grow the shorter section first, lending unused space to the other.
function fit(panel: HTMLElement, height: number) {
  const sections = [...panel.children];
  const rows = sections.map(section => [...section.querySelectorAll("button")]);
  for (const group of rows) for (const row of group) row.hidden = false;
  const heights = rows.map(group => group.map(row => row.getBoundingClientRect().height));
  const total = sections.at(-1)!.getBoundingClientRect().bottom - sections[0]!.getBoundingClientRect().top;
  let remaining = height - total;
  if (remaining >= 0) return;
  const groups = heights.map((sizes, i) => {
    remaining += sizes.slice(1).reduce((sum, size) => sum + size, 0);
    return { rows: rows[i]!, sizes, count: 1, used: sizes[0] ?? 0 };
  });
  while (true) {
    const next = groups.sort((a, b) => a.used - b.used)
      .find(g => g.count < g.sizes.length && g.sizes[g.count]! <= remaining);
    if (!next) break;
    const size = next.sizes[next.count++]!;
    next.used += size;
    remaining -= size;
  }
  for (const group of groups) for (const row of group.rows.slice(group.count)) row.hidden = true;
}

interface Programme {
  events: Show[];
  matches: Show[];
  period: Period;
  day: string;
  today: string;
  clock: string;
  fullDay: () => Show[];
}

export function overview(results: HTMLElement, desktop: MediaQueryList, venues: Map<string, Venue>,
    select: (venue: Venue) => void, programme: Programme) {
  const { events, matches, period, today, fullDay } = programme;
  let { day, clock } = programme;
  const panel = element("aside");
  panel.id = "overview";
  const starts = element("section", "", "starts");
  const places = element("section", "", "places");
  panel.append(starts, places);
  const resize = new ResizeObserver(() => fit(panel, results.clientHeight));
  const countdowns = new Map<HTMLElement, number>();
  const tomorrow = shiftDate(today, 1);
  const label = (date: string) => date === today ? ja.today : date === tomorrow ? ja.tomorrow : dateLabel(date);

  function update(time: string) {
    clock = time;
    for (const [node, start] of countdowns) {
      const left = start - minutes(clock);
      node.textContent = left > 0 ? ja.until + left + ja.minutes : ja.startsNow;
    }
    if (panel.isConnected) fit(panel, results.clientHeight);
  }

  function render() {
    resize.disconnect();
    countdowns.clear();
    if (!desktop.matches) {
      panel.remove();
      return;
    }
    const shows = events.filter(show => show.date === day);
    let timed = shows.filter(show => show.time);
    // A late 今日 or 今夜 can have no remaining tickets. Keep the other
    // filters (including night hours), and label the next matching date.
    if (!timed.length && day === today) {
      const later = (period === "weekend" ? events : matches).filter(show => show.date > today && show.time &&
        (period !== "tonight" || bucket(show.time) === "night"));
      timed = later.filter(show => show.date === later[0]?.date);
    }
    const date = timed[0]?.date ?? day;
    starts.replaceChildren(element("h2", date === today ? ja.soon : label(date) + ja.firstStarts));
    for (const show of timed) {
      const venue = venues.get(show.venue_id)!;
      const row = button("", () => showDetail(show, venue, () => select(venue)));
      const title = element("span", show.title, "title");
      title.append(element("small", venue.name_ja));
      row.append(element("strong", show.time!, "time"), title);
      if (date === today) {
        const until = element("span", "", "relative");
        countdowns.set(until, minutes(show.time!));
        row.append(until);
      }
      starts.append(row);
    }
    if (!timed.length) starts.append(element("p", shows.length ? ja.untimed : ja.noMatch));

    // If today has ended, keep its venues accessible without putting past
    // tickets back in the list or the countdown.
    const listings = day === today && !shows.length ? fullDay().filter(show => show.date === day) : shows;
    const counts = new Map<string, number>();
    for (const { venue_id } of listings) counts.set(venue_id, (counts.get(venue_id) ?? 0) + 1);
    places.replaceChildren(element("h2", label(day) + ja.area));
    for (const [id, count] of counts) {
      const venue = venues.get(id)!;
      const row = button("", () => select(venue));
      const name = element("span", venue.name_ja);
      if (venue.coverage !== "full") name.append(incomplete());
      if (venue.status === "stale") name.append(stale(venue));
      const stamp = venue.last_success_at && timestamp(new Date(venue.last_success_at));
      const fresh = element("small", !stamp ? ja.noHistory :
        (stamp.startsWith(today) ? stamp.slice(11) : stamp.slice(5)) + ja.update);
      fresh.title = lastSuccess(venue);
      row.append(name, fresh, element("strong", count + ja.count));
      places.append(row);
    }
    if (!counts.size) places.append(element("p", ja.noMatch));
    if (!panel.isConnected) results.append(panel);
    panel.scrollTop = 0;
    update(clock);
    resize.observe(results);
  }

  render();
  desktop.addEventListener("change", render);
  return {
    update,
    follow(date: string) {
      if (date === day) return;
      day = date;
      render();
    },
    remove() {
      desktop.removeEventListener("change", render);
      resize.disconnect();
      panel.remove();
    },
  };
}
