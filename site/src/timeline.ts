import { ja } from "./ja";
import { axis, blockMinutes, layout } from "./layout";
import { dayChip, dayStep } from "./dates";
import { showDetail, venueButton } from "./programme";
import { categories, minutes, shiftDate, timeLabel, type Category, type Show, type Venue } from "./schedule";
import { button, element, incomplete, linkOnly, official, stale, tag, ticketMark } from "./ui";

export type Landing = "start" | "end";
type SelectDay = (day: string, landing?: Landing) => void;

interface Days {
  dates: string[];
  day: string;
  today: string;
  clock: string;
  matches: Show[];
  desktop: MediaQueryList;
  change: SelectDay;
}

export function timeline(venues: Venue[], events: Show[], select: (v: Venue) => void, days: Days) {
  const { dates, day, today, clock, matches } = days;
  const adjacent = {
    previous: dates.filter(d => d < day).at(-1),
    next: dates.find(d => d > day),
  };
  const board = dayGrid(venues, events, day === today ? clock : undefined, select);
  const viewport = element("div", "", "day-viewport");
  const track = element("div", "", "day-track");
  viewport.append(track);
  track.append(board.grid);
  // The strip and previews use the same matches, before the date filter.
  daySwipes(board, track, days, adjacent, date =>
    dayGrid(venues, matches.filter(e => e.date === date), date === today ? clock : undefined, select));
  return { ...board, viewport, strip: dateStrip(days, adjacent) };
}

interface Adjacent { previous?: string; next?: string }

function dateStrip({ dates, day: date, today, change }: Days, { previous, next }: Adjacent) {
  if (!dates.length) return;

  const nav = element("div", "", "dates");
  const strip = element("div", "", "strip");
  function step(direction: "previous" | "next", text: string, target?: string) {
    const node = dayStep(direction, text, () => { if (target) change(target); });
    node.disabled = !target;
    return node;
  }
  const tomorrow = shiftDate(today, 1);
  for (const day of dates) {
    const chip = dayChip(day, () => change(day));
    if (day === today || day === tomorrow) chip.append(day === today ? " " + ja.today : " " + ja.tomorrow);
    chip.ariaPressed = String(day === date);
    strip.append(chip);
  }
  nav.append(step("previous", ja.previousEvent, previous), strip, step("next", ja.nextEvent, next));
  return nav;
}

type Grid = ReturnType<typeof dayGrid>;

function daySwipes({ grid, header }: Grid, track: HTMLElement, { dates, day, change, desktop }: Days,
    { previous, next }: Adjacent, preview: (date: string) => Grid) {
  const threshold = 60;
  const listed = dates.includes(day);
  const reduced = matchMedia("(prefers-reduced-motion: reduce)");
  const hint = element("span", "", "day-pull");
  hint.hidden = true;
  header.append(hint);

  // Only touchstart can arm a pull. Native scrolling and momentum may reach
  // an edge later, but neither can turn that same drag into a day change.
  let pull: { x: number; y: number; direction: 1 | -1; target?: string; active: boolean } | undefined;
  let neighbor: Grid | undefined;
  let settling = false;

  function disarm() {
    pull = undefined;
    grid.removeEventListener("touchmove", move);
  }
  function reset() {
    disarm();
    hint.hidden = true;
    track.style.transform = "";
    neighbor?.grid.remove();
    neighbor = undefined;
  }
  grid.addEventListener("touchstart", event => {
    if (desktop.matches || settling) return;
    reset();
    if (event.touches.length !== 1) return;
    const { clientX: x, clientY: y } = event.touches[0]!;
    if (x <= 24 || x >= innerWidth - 24) return;
    const max = grid.scrollWidth - grid.clientWidth;
    if (max <= 1 || (grid.scrollLeft > 1 && grid.scrollLeft < max - 1)) return;
    const forward = grid.scrollLeft >= max - 1;
    pull = { x, y, direction: forward ? -1 : 1, target: forward ? next : previous, active: false };
    // Only a candidate at a grid edge needs a cancelable move listener.
    grid.addEventListener("touchmove", move, { passive: false });
    hint.classList.toggle("next", forward);
    if (forward) hint.textContent = next ? ja.next : listed ? ja.lastDay : ja.noEvents;
    else hint.textContent = previous ? ja.previous : listed ? ja.firstDay : ja.noEvents;
  }, { passive: true });

  function move(event: TouchEvent) {
    if (!pull) return;
    if (event.touches.length !== 1) return reset();
    const { x, y, target, direction } = pull;
    const touch = event.touches[0]!;
    const dx = (touch.clientX - x) * direction;
    if (!pull.active) {
      const dy = Math.abs(touch.clientY - y);
      if (Math.max(Math.abs(dx), dy) < 10) return;
      if (dx < 1.5 * dy) return reset();
      pull.active = true;
      hint.hidden = false;
    }
    if (event.cancelable) event.preventDefault();
    if (reduced.matches) return;

    if (target && !neighbor) {
      neighbor = preview(target);
      neighbor.grid.inert = true;
      neighbor.grid.style.transform = `translateX(${-direction * 100}%)`;
      track.append(neighbor.grid);
      neighbor.initialScroll(direction < 0 ? "start" : "end");
    }
    // Move the pair as one. At a limit the pull meets increasing resistance.
    const distance = Math.max(0, dx);
    const offset = target ? distance : 32 * distance / (distance + 80);
    track.style.transform = `translateX(${direction * offset}px)`;
  }

  function release(touch?: Touch) {
    if (!pull) return;
    if (!pull.active) return disarm();
    const { x, direction, target } = pull;
    const destination = touch && (touch.clientX - x) * direction >= threshold ? target : undefined;
    disarm();
    function finish() {
      settling = false;
      reset();
      if (destination && grid.isConnected) change(destination, direction < 0 ? "start" : "end");
    }
    if (reduced.matches || !track.style.transform) return finish();
    settling = true;
    const end = destination ? direction * 100 : 0;
    const animation = track.animate([
      { transform: track.style.transform }, { transform: `translateX(${end}%)` },
    ], { duration: destination ? 240 : 180, easing: "cubic-bezier(0.16, 1, 0.3, 1)", fill: "forwards" });
    animation.onfinish = () => {
      animation.cancel();
      finish();
    };
  }
  grid.addEventListener("touchcancel", () => release(), { passive: true });
  grid.addEventListener("touchend", event => release(event.touches.length ? undefined : event.changedTouches[0]),
    { passive: true });
}

function dayGrid(venues: Venue[], events: Show[], current: string | undefined,
    select: (v: Venue) => void) {
  const grid = element("div", "", "timeline");
  grid.tabIndex = 0;
  grid.setAttribute("role", "region");
  grid.setAttribute("aria-label", ja.timelineLabel);
  const sheet = element("div", "", "sheet");
  grid.append(sheet);
  const { start, end } = axis(events, current);
  sheet.style.setProperty("--hours", String(end - start));
  const position = (minute: number) => `calc(var(--hour) * ${minute / 60 - start})`;
  const header = element("div", "", "axis");
  const corner = element("span", ja.japanTime, "venue");
  header.append(corner);
  for (let hour = start; hour < end; hour++) {
    const label = element("span", String(hour).padStart(2, "0") + ":00", "tick");
    header.append(label);
  }
  sheet.append(header);

  for (const key of Object.keys(categories) as Category[]) {
    const rows = venues.filter(v => v.category === key &&
      (linkOnly(v) || events.some(e => e.venue_id === v.id)));
    if (!rows.length) continue;
    const heading = element("h2", "", "group");
    heading.append(tag(key));
    sheet.append(heading);
    // Keep official schedules available after the rows with known showtimes.
    rows.sort((a, b) => Number(linkOnly(a)) - Number(linkOnly(b)));
    for (const v of rows) {
      const row = element("div", "", "lane " + key);
      const name = element("div", "", "venue");
      name.append(venueButton(v.name_ja, () => select(v)));
      if (v.coverage !== "full" || linkOnly(v)) name.append(incomplete());
      if (v.status === "stale") name.append(stale(v));
      const track = element("div", "", "starts");
      row.append(name, track);
      const { blocks, lanes, untimed } = layout(events.filter(e => e.venue_id === v.id));
      function showButton(show: Show) {
        const node = button("", () => showDetail(show, v, () => select(v)));
        node.setAttribute("aria-label", timeLabel(show) + " " + show.title + " " + v.name_ja);
        return node;
      }
      if (blocks.length) {
        const layers = element("div", "", "layers");
        layers.style.height = `calc(${lanes} * var(--lane))`;
        for (const block of blocks) {
          const node = showButton(block.show);
          node.className = "block";
          if (v.status === "stale" || block.show.fanyStale !== undefined) node.classList.add("old");
          node.dataset.start = String(block.start);
          node.style.left = position(block.start);
          node.style.width = `calc(var(--hour) * ${blockMinutes / 60})`;
          node.style.top = `calc(${block.lane} * var(--lane))`;
          node.append(element("strong", block.show.time!), element("span", block.show.title));
          const mark = ticketMark(block.show);
          if (mark) {
            node.append(mark);
            node.ariaLabel += " " + mark.title;
          }
          layers.append(node);
        }
        track.append(layers);
      }
      if (untimed.length) {
        const chips = element("div", "", "untimed");
        for (const show of untimed) {
          const chip = showButton(show);
          chip.textContent = timeLabel(show) + "　" + show.title;
          chips.append(chip);
        }
        track.append(chips);
      }
      if (linkOnly(v) && !blocks.length && !untimed.length) track.append(official(v));
      sheet.append(row);
    }
  }

  // The sticky column covers only the overlapping pixels. Reveal the
  // entire start when keyboard navigation reaches a partly covered tile.
  const timed = [...sheet.querySelectorAll<HTMLButtonElement>(".block")];
  grid.addEventListener("focusin", event => {
    const node = event.target;
    if (node instanceof HTMLButtonElement && node.matches(".block") &&
        node.getBoundingClientRect().left < corner.getBoundingClientRect().right)
      node.scrollIntoView({ block: "nearest", inline: "start" });
  });

  const line = element("div", "", "now");
  const clock = element("span");
  line.append(clock);
  function update(time: string) {
    const minute = minutes(time);
    line.style.left = `calc(var(--venue) + ${position(minute)})`;
    clock.textContent = time;
    for (const node of timed)
      node.classList.toggle("past", Number(node.dataset.start) < minute);
  }
  if (current) {
    sheet.append(line);
    update(current);
  }

  function initialScroll(landing?: Landing) {
    if (landing) {
      grid.scrollLeft = landing === "start" ? 0 : grid.scrollWidth;
      return;
    }
    const first = events.find(e => e.time)?.time;
    const hour = sheet.querySelector(".tick")!.getBoundingClientRect().width;
    const available = grid.clientWidth - corner.clientWidth;
    if (current || first) {
      const offset = (minutes(current ?? first!) / 60 - start) * hour;
      // Start on a whole tick, with room to read the current time on either side.
      grid.scrollLeft = Math.floor((offset - (current ? available / 3 : 0)) / hour) * hour;
    }
  }
  return { grid, header, initialScroll, update };
}
