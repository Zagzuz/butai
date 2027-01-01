import { button, element, icon } from "./ui";

export function weekday(date: string, full = false) {
  const day = new Date(date).getUTCDay();
  return element("span", "日月火水木金土"[day] + (full ? "曜日" : ""),
    day === 0 ? "sun" : day === 6 ? "sat" : "");
}

export function dayChip(date: string, jump: () => void, today = false) {
  const d = new Date(date);
  const chip = button(today ? "今日" : (d.getUTCMonth() + 1) + "/" + d.getUTCDate() + " ", jump);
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

export function listDates(results: HTMLElement, panel: HTMLElement, dates: string[], today: string, reveal: () => void) {
  const nav = element("nav", "", "dates list-dates");
  nav.setAttribute("aria-label", "一覧の日付");
  const strip = element("div", "", "strip");
  const groups = results.getElementsByClassName("day-group");
  let current = -1;
  const previous = dayStep("previous", "前日", () => jump(current - 1));
  const next = dayStep("next", "翌日", () => jump(current + 1));
  const chips = dates.map((date, i) => dayChip(date, () => jump(i), date === today));
  strip.append(...chips);
  nav.append(previous, strip, next);
  panel.prepend(nav);

  function jump(index: number) {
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
    let index = 0, end = groups.length;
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
  }
  const resize = new ResizeObserver(() => sync(true));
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
