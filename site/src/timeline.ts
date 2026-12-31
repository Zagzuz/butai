import { axis, blockMinutes, layout } from "./layout";
import { showDetail, weekday } from "./programme";
import { categories, minutes, shiftDate, timeLabel, type Category, type Show, type Venue } from "./schedule";
import { button, element, incomplete, linkOnly, official, stale, tag } from "./ui";

export function dateStrip(dates: string[], date: string, today: string, change: (day: string) => void) {
  const nav = element("div", "", "dates");
  const strip = element("div", "", "strip");
  function step(label: string, text: string, target?: string) {
    const node = button(label, () => { if (target) change(target); }, "outline");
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
  nav.append(step("‹", "前の開催日", dates.filter(d => d < date).at(-1)), strip,
    step("›", "次の開催日", dates.find(d => d > date)));
  return nav;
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
      name.append(button(v.name_ja, () => select(v)));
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
        chips.append(element("strong", "時刻未定・公開日"));
        for (const show of untimed) {
          const chip = showButton(show);
          chip.textContent = timeLabel(show) + "　" + show.title;
          chips.append(chip);
        }
        track.append(chips);
      }
      if (linkOnly(v) && !blocks.length && !untimed.length) track.append(official(v, true));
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

  function initialScroll() {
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
  return { grid, initialScroll, update };
}
