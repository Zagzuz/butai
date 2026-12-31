import { minutes, shiftDate, type Period, type Show } from "./schedule";

export function timelineDate(date: Period, events: Show[], today: string) {
  switch (date) {
    case "today":
    case "tonight": return today;
    case "tomorrow": return shiftDate(today, 1);
    case "weekend":
      return events[0]?.date ?? shiftDate(today, Math.max(0, 6 - (new Date(today).getUTCDay() || 7)));
    case "all": return events[0]?.date ?? today;
    default: return date;
  }
}

// Width is a display convention only. Never infer an end time for the listing.
export const blockMinutes = 60;

export function axis(events: Show[], current?: string) {
  let start = 9 * 60;
  let end = 23 * 60;
  for (const event of events) {
    if (!event.time) continue;
    const minute = minutes(event.time);
    start = Math.min(start, minute);
    end = Math.max(end, minute + blockMinutes);
  }
  if (current) {
    start = Math.min(start, minutes(current));
    end = Math.max(end, minutes(current) + 1);
  }
  return { start: Math.floor(start / 60), end: Math.ceil(end / 60) };
}

export function layout(events: Show[]) {
  const untimed: Show[] = [];
  const timed: { show: Show; start: number }[] = [];
  for (const show of events) {
    if (show.time) timed.push({ show, start: minutes(show.time) });
    else untimed.push(show);
  }
  timed.sort((a, b) => a.start - b.start);
  const freeAt: number[] = [];
  const blocks = timed.map(({ show, start }) => {
    let lane = freeAt.findIndex(free => free <= start);
    if (lane < 0) lane = freeAt.length;
    freeAt[lane] = start + blockMinutes;
    return { show, start, lane };
  });
  return { blocks, lanes: freeAt.length, untimed };
}
