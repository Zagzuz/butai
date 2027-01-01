import { axis, blockMinutes, layout } from "./layout";
import { showDetail, venueButton, weekday } from "./programme";
import { categories, minutes, shiftDate, timeLabel, type Category, type Show, type Venue } from "./schedule";
import { button, element, icon, incomplete, linkOnly, official, stale, tag } from "./ui";

export type Landing = "start" | "end";
type SelectDay = (day: string, landing?: Landing) => void;

export function dateStrip(board: ReturnType<typeof timeline>, dates: string[], date: string, today: string,
    change: SelectDay) {
  const previous = dates.filter(d => d < date).at(-1);
  const next = dates.find(d => d > date);
  daySwipes(board, change, { previous, next, listed: dates.includes(date) });
  if (!dates.length) return;

  const nav = element("div", "", "dates");
  const strip = element("div", "", "strip");
  function step(direction: "previous" | "next", text: string, target?: string) {
    const node = button("", () => { if (target) change(target); }, "outline");
    node.append(icon(direction));
    node.setAttribute("aria-label", text);
    node.disabled = !target;
    return node;
  }
  const tomorrow = shiftDate(today, 1);
  for (const day of dates) {
    const d = new Date(day);
    const chip = button((d.getUTCMonth() + 1) + "/" + d.getUTCDate() + " ", () => change(day));
    chip.append(weekday(day));
    if (day === today || day === tomorrow) chip.append(day === today ? " 今日" : " 明日");
    chip.ariaPressed = String(day === date);
    chip.dataset.day = day;
    strip.append(chip);
  }
  nav.append(step("previous", "前の開催日", previous), strip, step("next", "次の開催日", next));
  return nav;
}

function daySwipes({ grid, header }: ReturnType<typeof timeline>, change: SelectDay,
    { previous, next, listed }: { previous?: string; next?: string; listed: boolean }) {
  const threshold = 60;
  const hint = element("span", "", "day-pull");
  hint.hidden = true;
  header.append(hint);

  // Only touchstart can arm a pull. Native scrolling and momentum may reach
  // an edge later, but neither can turn that same drag into a day change.
  let pull: { x: number; y: number; forward: boolean } | undefined;
  function cancel() {
    pull = undefined;
    hint.hidden = true;
  }
  grid.addEventListener("touchstart", event => {
    cancel();
    if (event.touches.length !== 1) return;
    const { clientX: x, clientY: y } = event.touches[0]!;
    if (x <= 24 || x >= innerWidth - 24) return;
    const max = grid.scrollWidth - grid.clientWidth;
    if (max <= 1 || (grid.scrollLeft > 1 && grid.scrollLeft < max - 1)) return;
    const forward = grid.scrollLeft >= max - 1;
    pull = { x, y, forward };
    hint.classList.toggle("next", forward);
    if (forward) hint.textContent = next ? "翌日" : listed ? "最終日" : "予定なし";
    else hint.textContent = previous ? "前日" : listed ? "初日" : "予定なし";
  }, { passive: true });

  function distance(touch: Touch) {
    if (!pull) return 0;
    const dx = (touch.clientX - pull.x) * (pull.forward ? -1 : 1);
    const dy = Math.abs(touch.clientY - pull.y);
    if (Math.max(Math.abs(dx), dy) < 10) return 0;
    if (dx < 1.5 * dy) {
      cancel();
      return 0;
    }
    return dx;
  }
  grid.addEventListener("touchmove", event => {
    if (!pull) return;
    if (event.touches.length !== 1) return cancel();
    hint.hidden = !distance(event.touches[0]!);
  }, { passive: true });
  grid.addEventListener("touchcancel", cancel, { passive: true });
  grid.addEventListener("touchend", event => {
    if (!pull || event.touches.length || distance(event.changedTouches[0]!) < threshold) return cancel();
    const { forward } = pull;
    cancel();
    const day = forward ? next : previous;
    if (day) change(day, forward ? "start" : "end");
  }, { passive: true });
}

export function timeline(venues: Venue[], events: Show[], current: string | undefined,
    select: (v: Venue) => void) {
  const grid = element("div", "", "timeline");
  grid.tabIndex = 0;
  grid.setAttribute("role", "region");
  grid.setAttribute("aria-label", "タイムライン（横にスクロールできます）");
  const sheet = element("div", "", "sheet");
  grid.append(sheet);
  const { start, end } = axis(events, current);
  sheet.style.setProperty("--hours", String(end - start));
  const position = (minute: number) => `calc(var(--hour) * ${minute / 60 - start})`;
  const header = element("div", "", "axis");
  const corner = element("span", "日本時間", "venue");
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
          if (v.status === "stale") node.classList.add("old");
          node.dataset.start = String(block.start);
          node.style.left = position(block.start);
          node.style.width = `calc(var(--hour) * ${blockMinutes / 60})`;
          node.style.top = `calc(${block.lane} * var(--lane))`;
          node.append(element("strong", block.show.time!), element("span", block.show.title));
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

  // Hide fragments whose start time is under the sticky column. Measure
  // before writing and keep clipped buttons in the keyboard tab order.
  const timed = [...sheet.querySelectorAll<HTMLButtonElement>(".block")];
  function clipStarts() {
    const edge = corner.getBoundingClientRect().right;
    const clipped = timed.map(node => node.getBoundingClientRect().left < edge);
    timed.forEach((node, i) => node.classList.toggle("clipped", clipped[i]));
  }
  grid.addEventListener("scroll", clipStarts);
  new ResizeObserver(clipStarts).observe(grid);
  grid.addEventListener("focusin", event => {
    const node = event.target;
    if (node instanceof HTMLButtonElement && node.matches(".block.clipped"))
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
      clipStarts();
      return;
    }
    const first = events.find(e => e.time)?.time;
    const hour = sheet.querySelector(".tick")!.getBoundingClientRect().width;
    const available = grid.clientWidth - corner.clientWidth;
    if (current || first) {
      const offset = (minutes(current ?? first!) / 60 - start) * hour;
      // Start on a whole tick, with room to read the current time on either side.
      grid.scrollLeft = Math.floor((offset - (current ? available / 3 : 0)) / hour) * hour;
      clipStarts();
    }
  }
  return { grid, header, initialScroll, update };
}
