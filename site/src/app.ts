import { ja } from "./ja";
import { controls, get } from "./controls";
import { listDates } from "./dates";
import { timelineDate } from "./layout";
import { createMap } from "./map";
import { about, disclosure, empty, footer, place, programme, staleBanner, ticketPane } from "./programme";
import {
  filterSchedule, isDate, parseState, range, stateUrl, timestamp, unsupported,
  type Schedule, type Show, type State, type Venue, type View,
} from "./schedule";
import { timeline, type Landing } from "./timeline";
import { themeControls } from "./theme";
import { button, element, official } from "./ui";

// The build supplies the link-only directory separately from the daily snapshot.
declare const DIRECTORY: Venue[];

const results = get("#results");
const tools = get("#tools");
const content = get("#content");
const atlas = get(".atlas");
const desktop = matchMedia("(min-width: 1024px)");
let updated = "";
let map: ReturnType<typeof createMap> | undefined;
const themes = themeControls(get("#theme"), dark => map?.setDark(dark));
get("#about").onclick = () => about(updated, themes);
get<HTMLAnchorElement>(".skip").onclick = e => {
  e.preventDefault();
  (results.hidden ? get("#expand") : results).focus();
};

interface Panel {
  venue?: string;
  directory?: boolean;
  nearby?: string[];
  fromMap?: boolean;
  expanded?: boolean;
}

function position() {
  const grid = content.querySelector(".timeline");
  const scope = ["header", "#tools", ".list-dates", "#list-panel", "#ticket-pane", "#results", ".atlas", ".bottom"]
    .find(s => document.activeElement?.closest(s));
  return {
    top: results.scrollTop, x: grid?.scrollLeft, y: grid?.scrollTop,
    scope: scope ?? ".bottom",
    focus: scope && [...get(scope).querySelectorAll("button, input, a, summary")].indexOf(document.activeElement!),
  };
}

function start(data: Schedule) {
  const stamp = timestamp(new Date(data.generated_at));
  updated = ja.updated + stamp + ja.jst;
  get("#updated").textContent = updated;
  const compact = get<HTMLTimeElement>(".summary time");
  compact.dateTime = stamp.replace(" ", "T") + "+09:00";
  compact.ariaLabel = updated;
  const notice = disclosure();
  get(".summary").append(notice);
  const failed = data.venues.filter(v => v.status === "stale");
  // Shared rooms can have a fresh venue calendar and stale FANY additions.
  if (data.fany?.state === "stale") {
    for (const show of data.events) {
      if (show.origin === "fany") show.fanyStale = data.fany.last_success_at;
    }
  }
  if (failed.length) tools.append(staleBanner(failed));
  let saved: string | null = null;
  try { saved = localStorage.getItem("butai-view"); } catch { /* Storage is optional. */ }
  let state = parseState(location.search, saved);
  if (!data.venues.some(v => v.category === state.cat)) state.cat = undefined;
  let panel: Panel = {};
  let listTop = 0;
  let listExpanded = false;
  let mapFailed = false;
  let mapCategory: State["cat"];
  let highlight: Venue | undefined;
  const includeUnsupported = element("input");
  includeUnsupported.type = "checkbox";
  includeUnsupported.checked = true;
  if (data.venues.some(unsupported)) {
    const label = element("label", ja.showUnsupported, "tag unsupported");
    label.prepend(includeUnsupported);
    get("#legend").append(label);
    includeUnsupported.onchange = () => {
      highlight = undefined;
      if (panel.directory || panel.venue) navigate("map");
      displayMap(filterSchedule(data, state, new Date()).pins, undefined, true);
    };
  }
  let board: ReturnType<typeof timeline> | undefined;
  let removeListDates: (() => void) | undefined;
  let pane: ReturnType<typeof ticketPane> | undefined;
  let rendered = "";
  let previous: Show[] = [];
  const ui = controls(data, change, view => navigate(view), clear, desktop);
  // The schedule's genres also drive the shared search and filter controls.
  data.venues.push(...DIRECTORY);
  const byId = new Map(data.venues.map(v => [v.id, v]));
  const search = get<HTMLInputElement>("input[type=search]");
  tools.hidden = false;
  results.ariaBusy = "false";
  get("#browse").onclick = browse;
  get("#venues").onclick = browse;
  get("#map-error button").onclick = browse;

  function remember() {
    try { localStorage.setItem("butai-view", state.view); } catch { /* Keep in memory. */ }
  }
  function replace() {
    history.replaceState({ panel }, "", stateUrl(location.href, state));
  }
  function navigate(view: View, next: Panel = {}) {
    // A switch within the debounce window should carry the latest search along.
    if (search.value !== state.q) change({ q: search.value });
    if (state.view === view && !next.directory && !next.venue && !panel.directory && !panel.venue) {
      results.scrollTop = 0;
      return;
    }
    if (state.view === "list" && !panel.directory && !panel.venue) {
      listTop = results.scrollTop;
      listExpanded = !!panel.expanded;
    }
    if (view === "list" && !next.directory && !next.venue) next.expanded = listExpanded;
    history.replaceState({ panel, position: position() }, "");
    state = { ...state, view };
    panel = next;
    if (view !== "map") highlight = undefined;
    history.pushState({ panel }, "", stateUrl(location.href, state));
    remember();
    render();
    if (panel.directory || panel.venue) {
      content.querySelector<HTMLElement>("h2")?.focus({ preventScroll: true });
    } else if (view === "list") results.scrollTop = listTop;
  }
  window.onpopstate = e => {
    state = parseState(location.search);
    panel = e.state?.panel ?? {};
    highlight = undefined;
    remember();
    render();
    const pos = e.state?.position;
    if (!pos) return;
    results.scrollTop = pos.top;
    if (board && pos.x !== undefined) {
      board.grid.scrollLeft = pos.x;
      board.grid.scrollTop = pos.y;
    }
    const target = get(pos.scope)?.querySelectorAll<HTMLElement>("button, input, a, summary")[pos.focus];
    target?.focus({ preventScroll: true });
  };
  function change(patch: Partial<State>, landing?: Landing) {
    state = { ...state, q: search.value, ...patch };
    if ("cat" in patch) panel = { directory: panel.directory };
    highlight = undefined;
    listTop = 0;
    listExpanded = false;
    panel.expanded = false;
    replace();
    const count = render(false, landing);
    get("#status").textContent = ja.shows + count + ja.count;
  }
  function clear() {
    change({ date: "all", cat: undefined, tod: [], q: "" });
    const all = get("[data-period=all]");
    (all.offsetWidth ? all : get("#expand")).focus();
  }
  function browse() { navigate("list", { directory: true }); }
  function select(v: Venue) { navigate(state.view === "map" ? "map" : "list", { venue: v.id }); }
  function choose(group: Venue[]) {
    const one = group.length === 1;
    navigate(desktop.matches ? "map" : "list", one ? { venue: group[0]!.id, fromMap: true }
      : { directory: true, nearby: group.map(v => v.id), fromMap: true });
    if (!one && desktop.matches) map?.fit(group);
  }

  const nextShows = new Map<string, Show>();
  function displayMap(pins: Venue[], selected?: Venue, refit = false) {
    // A pin opens in the desktop rail. On a phone its details take the
    // map's place until Back, including when the viewport changes size.
    const mapView = state.view === "map";
    atlas.hidden = !mapView || (!desktop.matches && (!!panel.directory || !!selected));
    results.hidden = !desktop.matches && !atlas.hidden;
    if (atlas.hidden || mapFailed) return;
    try {
      const first = !map;
      if (!map && data.venues.length) map = createMap(data.venues, nextShows, choose, () => {
        highlight = undefined;
        if (panel.directory || panel.venue) navigate("map");
      });
      map?.resize();
      const active = selected ?? highlight;
      if (active && unsupported(active)) includeUnsupported.checked = true;
      if (!includeUnsupported.checked) pins = pins.filter(v => !unsupported(v));
      // An explicit 地図で見る still works for a hall with no matching starts.
      const shown = active && !pins.includes(active) ? [...pins, active] : pins;
      map?.update(shown, active, refit || first || mapCategory !== state.cat);
      mapCategory = state.cat;
    } catch {
      mapFailed = true;
      get("#map-error").hidden = false;
    }
  }

  function render(tick = false, landing?: Landing) {
    const now = new Date();
    const local = timestamp(now);
    const today = local.slice(0, 10);
    const clock = local.slice(11);
    const { venues, scheduled, pins, events, dates, matches } = filterSchedule(data, state, now);
    const selected = panel.venue ? byId.get(panel.venue) : undefined;
    const group = panel.nearby;
    const nearby = group ? venues.filter(v => group.includes(v.id)) : venues;
    const day = timelineDate(state.date, events, today);
    const isTimeline = state.view === "timeline";
    const visible = isTimeline ? events.filter(e => e.date === day)
      : selected ? events.filter(e => e.venue_id === selected.id) : events;

    if (tick && rendered === today && previous.length === visible.length &&
        previous.every((show, i) => visible[i] === show)) {
      if (day === today) board?.update(clock);
      return visible.length;
    }
    const top = tick ? results.scrollTop : 0;
    previous = visible;
    rendered = today;
    board = undefined;
    removeListDates?.();
    removeListDates = undefined;
    const current = tick ? pane?.selected() : undefined;
    pane?.remove();
    pane = undefined;
    document.body.dataset.view = state.view;
    document.body.classList.toggle("schedule-list", state.view === "list" && !panel.directory && !selected);
    ui(state, !!panel.directory);
    compact.textContent = (stamp.startsWith(today) ? "" : stamp.slice(5, 10).replace("-", "/") + " ") +
      stamp.slice(11) + ja.update;
    notice.hidden = !!panel.directory || !!selected || isTimeline;
    notice.open = false;
    tools.querySelector(".dates")?.remove();
    nextShows.clear();
    for (const show of events) {
      if (show.time && !nextShows.has(show.venue_id)) nextShows.set(show.venue_id, show);
    }
    displayMap(pins, selected);
    content.replaceChildren();
    if (panel.directory || selected) {
      const actions = element("div", "", "actions");
      actions.append(button(panel.fromMap && !desktop.matches ? ja.backMap : ja.back,
        () => history.back(), "back"));
      if (selected) actions.append(button(ja.showMap, () => {
        highlight = selected;
        navigate("map");
      }, "outline show-map"));
      content.append(actions);
    }

    if (state.date === "tonight")
      content.append(element("p", ja.tonightPrefix + range("night").description + ja.jst, "helper"));
    if (panel.directory) {
      const city = nearby[0]?.city;
      const area = panel.nearby && city && nearby.every(v => v.city === city) ? city + ja.area : ja.venues;
      const heading = element("h2", area, "directory");
      heading.tabIndex = -1;
      content.append(heading);
      if (panel.nearby) content.append(button(ja.allVenues, browse, "back"));
      const unlisted = nearby.filter(unsupported);
      for (const v of nearby) {
        if (!unsupported(v)) content.append(place(v, () => select(v), nextShows.get(v.id)));
      }
      if (unlisted.length) {
        const section = element("section", "", "unsupported-section");
        section.append(element("h3", ja.unsupported, "directory-heading"));
        for (const v of unlisted) section.append(place(v, () => select(v)));
        content.append(section);
      }
    } else if (selected && unsupported(selected)) {
      content.append(place(selected));
    } else {
      if (selected) content.append(place(selected));
      if (isTimeline) {
        board = timeline(scheduled, visible, select, {
          dates, day, today, clock, matches, desktop,
          change(date, edge) {
            if (!isDate(date)) return;
            change({ date }, edge);
            if (!edge) tools.querySelector<HTMLElement>(".dates [aria-pressed=true]")?.focus({ preventScroll: true });
          },
        });
        if (board.strip) tools.append(board.strip);
      }
      if (!visible.length) {
        if (selected && !data.events.some(e => e.venue_id === selected.id)) {
          content.append(empty(ja.noListings,
            ja.checkAgain, official(selected)));
        } else {
          const next = dates.find(d => d > day);
          const actions = [button(ja.allShows, clear, "outline")];
          if (isTimeline && next && isDate(next))
            actions.unshift(button(ja.nextDate, () => change({ date: next }), "outline"));
          content.append(empty(ja.noMatch, ja.tryAgain, ...actions));
        }
      }
      if (board) {
        content.append(board.viewport);
        board.initialScroll(landing);
        const chip = tools.querySelector<HTMLElement>(".dates [aria-pressed=true]");
        if (chip) chip.parentElement!.scrollLeft = chip.offsetLeft - chip.parentElement!.clientWidth / 3;
      } else {
        const list = state.view === "list" && !selected;
        if (list && visible.length) {
          // List filtering already excludes elapsed starts. Untimed notices
          // may precede the first timed show in the export.
          const initial = current && visible.includes(current) ? current :
            visible.find(show => show.time) ?? visible[0]!;
          pane = ticketPane(results, desktop, byId, select, initial);
        }
        const bill = programme(visible, byId, today, selected ? undefined : select,
          panel.expanded ? undefined : () => { panel.expanded = true; replace(); }, pane);
        content.append(bill.list);
        if (list) {
          removeListDates = listDates(results, get("#list-panel"), bill.dates, today, bill.reveal,
            { day, dates, change: date => { if (isDate(date)) change({ date }); } });
        }
      }
    }
    if (!isTimeline) content.append(footer());
    results.scrollTop = top;
    return visible.length;
  }

  replace();
  remember();
  render();
  desktop.onchange = () => {
    pane?.sync();
    const { pins } = filterSchedule(data, state, new Date());
    displayMap(pins, panel.venue ? byId.get(panel.venue) : undefined);
  };
  setInterval(() => render(true), 60_000);
  document.addEventListener("visibilitychange", () => { if (!document.hidden) render(true); });
}

async function load() {
  results.ariaBusy = "true";
  try {
    const response = await fetch("./schedule.json");
    if (!response.ok) throw new Error("Schedule unavailable");
    start(await response.json());
  } catch {
    results.ariaBusy = "false";
    const error = empty(ja.loadError, ja.retryHint,
      button(ja.retry, load, "outline"));
    error.classList.add("danger");
    content.replaceChildren(error);
  }
}

void load();
