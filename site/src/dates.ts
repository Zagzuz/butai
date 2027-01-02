import { ja } from "./ja";
import { button, element, icon } from "./ui";

export function weekday(date: string, full = false) {
  const day = new Date(date).getUTCDay();
  return element("span", ja.weekdays[day] + (full ? ja.weekday : ""),
    day === 0 ? "sun" : day === 6 ? "sat" : "");
}

export function dayChip(date: string, jump: () => void, today = false) {
  const d = new Date(date);
  const chip = button(today ? ja.today : (d.getUTCMonth() + 1) + "/" + d.getUTCDate() + " ", jump);
  if (!today) chip.append(weekday(date));
  chip.dataset.day = date;
  return chip;
}

export function dayStep(direction: "previous" | "next", label: string, jump: () => void) {
  const node = button("", jump, "outline");
  node.append(icon(direction));
  node.setAttribute("aria-label", label);
  return node;
}

export function listDates(results: HTMLElement, panel: HTMLElement, dates: string[], today: string,
    reveal: () => void, onDay: (date: string) => void,
    fallback: { day: string; dates: string[]; change: (date: string) => void }) {
  const nav = element("nav", "", "dates list-dates");
  // An empty date has no headings to scroll to. Offer the other matching
  // dates in the desktop bar, leaving the phone's empty state unchanged.
  const empty = !dates.length;
  if (empty) {
    dates = [...new Set([fallback.day, ...fallback.dates])].sort();
    nav.classList.add("empty-dates");
  }
  nav.setAttribute("aria-label", ja.listDates);
  const strip = element("div", "", "strip");
  const groups = results.getElementsByClassName("day-group");
  let current = -1;
  const previous = dayStep("previous", ja.previous, () => jump(current - 1));
  const next = dayStep("next", ja.next, () => jump(current + 1));
  const chips = dates.map((date, i) => dayChip(date, () => jump(i), date === today));
  strip.append(...chips);
  nav.append(previous, strip, next);
  panel.prepend(nav);

  function jump(index: number) {
    if (empty) return fallback.change(dates[index]!);
    if (index >= groups.length) reveal();
    // Align the day with the results viewport regardless of the strip's position.
    const offset = groups[index]!.getBoundingClientRect().top - results.getBoundingClientRect().top;
    results.scrollTo({
      top: results.scrollTop + offset,
      behavior: matchMedia("(prefers-reduced-motion: reduce)").matches ? "instant" : "smooth",
    });
  }

  function sync(recenter = false) {
    // Section tops move with the list even while the headings stick.
    const top = results.getBoundingClientRect().top + 1;
    let index = empty ? dates.indexOf(fallback.day) : 0, end = groups.length;
    while (index + 1 < end) {
      const mid = Math.floor((index + end) / 2);
      if (groups[mid]!.getBoundingClientRect().top <= top) index = mid;
      else end = mid;
    }
    if (index === current && !recenter) return;
    chips[current]?.removeAttribute("aria-current");
    current = index;
    const chip = chips[current]!;
    chip.ariaCurrent = "true";
    previous.disabled = current === 0;
    next.disabled = current === chips.length - 1;
    strip.scrollLeft = chip.offsetLeft + (chip.offsetWidth - strip.clientWidth) / 2;
    onDay(dates[current]!);
  }
  const resize = new ResizeObserver(() => {
    // Fit whole date chips between the arrows on desktop. The phone strip
    // retains its intrinsic widths and free scrolling.
    const width = parseFloat(getComputedStyle(strip).fontSize) * 5.5;
    strip.style.setProperty("--days", String(Math.max(1, Math.floor(strip.clientWidth / width))));
    sync(true);
  });
  resize.observe(strip);
  resize.observe(results);
  resize.observe(results.firstElementChild!);
  results.onscroll = () => sync();
  sync();
  return () => {
    resize.disconnect();
    results.onscroll = null;
    nav.remove();
  };
}
