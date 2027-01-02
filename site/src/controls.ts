import { ja } from "./ja";
import {
  buckets, categories, isDate, labels, periods, range, views,
  type Bucket, type Category, type Schedule, type State, type View,
} from "./schedule";
import { button, element, icon, openDialog, tag } from "./ui";

export const get = <T extends HTMLElement = HTMLElement>(selector: string) =>
  document.querySelector<T>(selector)!;

function timeChips(toggle: (key: Bucket) => void) {
  const hint = get("#hint");
  let timer: number | undefined;
  let held: HTMLButtonElement | undefined;
  function hide() {
    clearTimeout(timer);
    hint.hidden = true;
  }
  document.addEventListener("pointerdown", () => { hide(); held = undefined; }, true);
  document.addEventListener("keydown", e => {
    if (e.key === "Escape" && !hint.hidden) {
      e.preventDefault();
      hide();
    }
  });
  for (const key of buckets) {
    const text = range(key);
    const desc = element("span", text.description, "sr");
    desc.id = "range-" + key;
    const chip = element("button", labels[key]);
    chip.dataset.tod = key;
    chip.setAttribute("aria-describedby", desc.id);
    get("#tod").append(chip, desc);
    function show() {
      hint.textContent = labels[key] + " " + text.hint;
      hint.hidden = false;
      const row = hint.parentElement!;
      const rect = chip.getBoundingClientRect();
      const left = rect.left - row.getBoundingClientRect().left + (rect.width - hint.offsetWidth) / 2;
      hint.style.left = Math.max(0, Math.min(left, row.clientWidth - hint.offsetWidth)) + "px";
    }
    chip.onpointerenter = e => { if (e.pointerType === "mouse") show(); };
    chip.onpointerleave = e => { if (e.pointerType === "mouse") hide(); };
    chip.onfocus = () => { if (chip.matches(":focus-visible") && !held) show(); };
    // Touch release can blur the previous chip after the new hint has opened.
    chip.onblur = () => { if (!held || held === chip) hide(); };
    chip.onpointerdown = e => {
      if (e.pointerType === "mouse") return;
      chip.setPointerCapture(e.pointerId);
      timer = window.setTimeout(() => { held = chip; show(); }, 500);
    };
    chip.oncontextmenu = e => e.preventDefault();
    chip.onpointercancel = hide;
    chip.onpointerup = () => {
      clearTimeout(timer);
      if (held === chip) timer = window.setTimeout(hide, 1500);
    };
    chip.onclick = e => {
      // A new pointerdown clears held. Keyboard activation has detail zero.
      if (held !== chip || !e.detail) toggle(key);
    };
  }
}

export function controls(data: Schedule, change: (patch: Partial<State>) => void,
    switchView: (view: View) => void, clear: () => void, desktop: MediaQueryList) {
  for (const group of document.querySelectorAll(".views")) {
    for (const key of Object.keys(views) as View[]) {
      const node = button(views[key], () => switchView(key));
      node.prepend(icon(key));
      node.dataset.view = key;
      group.append(node);
    }
  }

  const period = get("#period");
  for (const key of Object.keys(periods) as (keyof typeof periods)[]) {
    const node = button(periods[key], () => change({ date: key }));
    node.dataset.period = key;
    period.append(node);
  }
  const input = element("input");
  input.type = "date";
  input.setAttribute("aria-label", ja.pickDate);
  const dates = data.events.map(e => e.date).sort();
  input.min = dates[0] ?? "";
  input.max = dates.at(-1) ?? "";
  input.onchange = () => {
    if (isDate(input.value) && input.validity.valid) change({ date: input.value });
  };
  const picker = button(ja.pickDate, () => {
    if (input.showPicker) input.showPicker();
    else {
      input.classList.remove("sr");
      input.tabIndex = 0;
      input.focus();
    }
  });
  input.className = "sr";
  input.tabIndex = -1;
  period.append(picker, input);

  let state: State;
  timeChips(key => {
    const selected = new Set(state.tod);
    if (selected.has(key)) selected.delete(key);
    else selected.add(key);
    change({ tod: buckets.filter(b => selected.has(b)) });
  });
  const search = get<HTMLInputElement>("input[type=search]");
  get(".search").prepend(icon("search"));
  let timer: number | undefined;
  const erase = get("#erase");
  search.oninput = () => {
    erase.hidden = !search.value;
    clearTimeout(timer);
    timer = window.setTimeout(() => change({ q: search.value }), 150);
  };
  erase.onclick = () => { change({ q: "" }); search.focus(); };
  const category = get("#category");
  const all = button(ja.all, () => change({ cat: undefined }));
  all.dataset.category = "";
  category.append(all);
  for (const key of Object.keys(categories) as Category[]) {
    if (!data.venues.some(v => v.category === key)) continue;
    const node = button(categories[key], () => change({ cat: key }), key);
    node.prepend(icon(key));
    node.dataset.category = key;
    category.append(node);
    get("#legend").append(tag(key));
  }
  const clearFilters = get<HTMLButtonElement>("#active button");
  clearFilters.onclick = clear;
  const reset = get("#clear");
  reset.onclick = clear;
  const expand = get("#expand");
  expand.prepend(icon("search"));
  const filters = get("#filters");
  const panel = get("#list-panel");
  expand.onclick = () => {
    const sheet = openDialog(ja.filters, filters);
    const close = () => sheet.close();
    desktop.addEventListener("change", close);
    window.addEventListener("popstate", close);
    sheet.addEventListener("close", () => {
      desktop.removeEventListener("change", close);
      window.removeEventListener("popstate", close);
      panel.append(filters);
      get("#hint").hidden = true;
      if (search.value !== state.q) change({ q: search.value });
    });
  };

  return (next: State, directory: boolean) => {
    state = next;
    const date = state.date;
    const custom = isDate(date);
    picker.ariaPressed = String(custom);
    picker.textContent = custom ? date : ja.pickDate;
    input.value = custom ? date : "";
    clearTimeout(timer);
    if (search.value !== state.q) search.value = state.q;
    erase.hidden = !search.value;
    const applied = [
      date === "all" ? "" : custom ? date : periods[date],
      state.cat ? categories[state.cat] : "",
      ...state.tod.map(b => labels[b]), state.q,
    ].filter(Boolean);
    reset.hidden = clearFilters.disabled = !applied.length;
    get("#applied").textContent = applied.join("・");
    get("#browse").hidden = directory;
    // The desktop directory has its own tab. A cluster in the map rail
    // still belongs to 地図, and phones keep their three bottom tabs.
    const venueTab = directory && state.view === "list";
    get("#venues").ariaPressed = String(venueTab);
    for (const node of document.querySelectorAll<HTMLButtonElement>("button[data-view]")) {
      const current = node.dataset.view === state.view && !(venueTab && node.closest("#tools"));
      node.ariaPressed = String(current);
    }
    for (const node of period.querySelectorAll<HTMLButtonElement>("button[data-period]"))
      node.ariaPressed = String(node.dataset.period === date);
    for (const node of category.querySelectorAll("button"))
      node.ariaPressed = String(node.dataset.category === (state.cat ?? ""));
    for (const node of document.querySelectorAll<HTMLButtonElement>("#tod button"))
      node.ariaPressed = String(state.tod.includes(node.dataset.tod as Bucket));
  };
}
