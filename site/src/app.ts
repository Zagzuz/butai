import { categories, dateLabel, safeUrl, timeFilter, timeLabel, timestamp } from "./schedule";
import type { Category, Period, Schedule, Show, Venue } from "./schedule";
import { createMap } from "./map";

const results = document.querySelector<HTMLElement>("#results")!;
const notice = "情報が不完全な場合があります";

function element<K extends keyof HTMLElementTagNameMap>(tag: K, text = "", css = "") {
  const node = document.createElement(tag);
  node.className = css;
  node.textContent = text;
  return node;
}

function button(label: string, click: () => void, css = "") {
  const node = element("button", label, css);
  node.onclick = click;
  return node;
}

function source(label: string, ...urls: string[]) {
  const href = urls.map(safeUrl).find(Boolean);
  if (!href) return element("span", "リンクなし");
  const link = element("a", label, "external");
  link.href = href;
  link.target = "_blank";
  link.rel = "noopener noreferrer";
  return link;
}

function addStatus(node: HTMLElement, venue: Venue) {
  if (venue.status === "stale") {
    const last = venue.last_success_at
      ? "最終取得 " + timestamp(new Date(venue.last_success_at)) + "（日本時間）"
      : "取得履歴なし";
    node.append(element("p", `更新失敗 ・ 情報が古い可能性があります。\n${last}`, "warning"));
  }
}

function venueInfo(venue: Venue) {
  const info = element("div", "", "info");
  const links = element("div", "", "links");
  links.append(source("出典", venue.source_url, venue.schedule_url, venue.official_url));
  if (venue.official_url !== venue.source_url)
    links.append(source("公式サイト", venue.official_url));
  if (venue.status === "manual") links.append(element("span", "手動掲載"));
  if (venue.status === "disabled" || venue.status === "blocked")
    links.append(element("span", venue.status === "blocked" ? "掲載停止中" : "リンクのみ"));
  info.append(element("p", venue.address), links);
  if (venue.coverage !== "full") info.append(element("p", notice, "notice"));
  addStatus(info, venue);
  return info;
}

function showRow(show: Show, venue: Venue, select: () => void, inDetail: boolean) {
  const row = element("article", "", venue.category);
  const when = element("div", "", "when");
  when.append(element("strong", timeLabel(show)), element("span", categories[venue.category], "tag"));
  const body = element("div");
  body.append(element("h3", show.title));
  const meta = element("div", "", "links");
  if (!inDetail) meta.append(button(venue.name_ja, select, "venue-link"));
  if (show.origin === "manual") meta.append(element("span", "手動掲載"));
  meta.append(source("出典", show.source_url, venue.source_url, venue.schedule_url, venue.official_url));
  body.append(meta);
  const program = show.program.filter(item => item !== show.title);
  if (show.performers.length || program.length) {
    const details = element("details");
    details.append(element("summary", venue.category === "cinema" ? "上映情報" : "出演・演目"));
    if (show.performers.length) details.append(element("p", "出演　" + show.performers.join("、")));
    if (program.length) details.append(element("p", program.join("、")));
    body.append(details);
  }
  if (!inDetail) addStatus(body, venue);
  row.append(when, body);
  return row;
}

function start(data: Schedule) {
  const byId = new Map(data.venues.map(v => [v.id, v]));
  const shows = document.querySelector<HTMLButtonElement>("#shows")!;
  const venues = document.querySelector<HTMLButtonElement>("#venues")!;
  const periods = document.querySelector<HTMLElement>("#period")!;
  const genres = document.querySelector<HTMLElement>("#category")!;
  document.querySelector("#updated")!.textContent =
    "最終更新 " + timestamp(new Date(data.generated_at)) + " JST";

  let category: Category | undefined;
  let period: Period = "all";
  let selected: Venue | undefined;
  let directory = false;
  let nearby: Venue[] | undefined;
  let map: ReturnType<typeof createMap> | undefined;
  let returnPosition = 0;

  function select(venue?: Venue) {
    if (venue && !selected) returnPosition = results.scrollTop;
    selected = venue;
    render();
    results.focus({ preventScroll: true });
  }

  function tab(list: boolean) {
    directory = list;
    selected = undefined;
    nearby = undefined;
    render();
  }
  shows.onclick = () => tab(false);
  venues.onclick = () => tab(true);
  for (const node of periods.querySelectorAll("button")) {
    node.onclick = () => {
      period = node.dataset.period as Period;
      render();
    };
  }

  function genre(label: string, key?: Category) {
    const node = button(label, () => {
      category = key;
      selected = undefined;
      nearby = undefined;
      render();
    }, key);
    node.dataset.category = key ?? "";
    genres.append(node);
  }
  genre("すべて");
  for (const key of Object.keys(categories) as Category[]) {
    if (data.venues.some(v => v.category === key)) genre(categories[key], key);
  }

  let visible: Show[] = [];
  let renderedDate = "";
  function render(tick = false) {
    const now = new Date();
    const today = timestamp(now).slice(0, 10);
    const filtered = data.venues.filter(v => !category || v.category === category);
    const ids = new Set(filtered.map(v => v.id));
    const events = data.events.filter(timeFilter(period, now))
      .filter(e => ids.has(e.venue_id) && (!selected || e.venue_id === selected.id));
    if (tick && today === renderedDate && visible.length === events.length &&
        visible.every((e, i) => events[i] === e)) return;
    visible = events;
    renderedDate = today;

    const listing = directory && !selected;
    venues.ariaPressed = String(listing);
    shows.ariaPressed = String(!listing);
    venues.querySelector("span")!.textContent = String(nearby?.length ?? filtered.length);
    shows.querySelector("span")!.textContent = String(events.length);
    periods.hidden = listing;
    for (const node of periods.querySelectorAll("button"))
      node.ariaPressed = String(node.dataset.period === period);
    for (const node of genres.querySelectorAll("button"))
      node.ariaPressed = String(node.dataset.category === (category ?? ""));

    map?.update(filtered, selected);
    results.replaceChildren();
    results.scrollTop = 0;
    if (listing) {
      if (nearby) results.append(button("← すべての会場", () => tab(true), "back"));
      for (const venue of nearby ?? filtered) {
        const item = element("div", "", "place " + venue.category);
        const name = button(venue.name_ja, () => select(venue), "name");
        name.prepend(element("span", categories[venue.category], "tag"));
        item.append(name, venueInfo(venue));
        results.append(item);
      }
      return;
    }

    if (selected) {
      const detail = element("div", "", "place");
      const back = button("← 戻る", () => {
        select();
        results.scrollTop = returnPosition;
      }, "back");
      detail.append(back, element("h2", selected.name_ja), venueInfo(selected));
      results.append(detail);
    } else if (filtered.some(v => v.coverage !== "full")) {
      results.append(element("p", notice, "notice"));
    }

    if (!events.length) {
      const empty = selected?.status === "fresh" && !data.events.some(e => e.venue_id === selected?.id)
        ? "取得した日程に公演・上映はありません。"
        : "条件に合う掲載情報はありません。";
      results.append(element("p", empty, "empty"));
      if (!selected) results.append(button("会場一覧で公式情報を確認", () => tab(true), "browse"));
    }
    let lastDate = "";
    for (const show of events) {
      if (lastDate !== show.date) {
        const label = element("h2", dateLabel(show.date), "day");
        if (today === show.date) label.prepend(element("span", "今日"));
        results.append(label);
        lastDate = show.date;
      }
      const venue = byId.get(show.venue_id)!;
      results.append(showRow(show, venue, () => select(venue), !!selected));
    }
  }

  if (data.venues.length) {
    try {
      map = createMap(data.venues, group => {
        if (group.length === 1) {
          nearby = undefined;
          select(group[0]);
        } else {
          nearby = group;
          directory = true;
          select();
          map?.fit(group);
        }
      }, () => tab(false));
    } catch {
      // The directory and listings also work on devices without WebGL.
      document.querySelector<HTMLElement>("#map-error")!.hidden = false;
    }
  }
  render();
  setInterval(() => render(true), 60_000);
  document.addEventListener("visibilitychange", () => { if (!document.hidden) render(true); });
}

async function load() {
  const response = await fetch("./schedule.json");
  if (!response.ok) throw new Error("Schedule unavailable");
  start(await response.json());
}

load().catch(() => {
  results.replaceChildren(element("p", "日程を読み込めませんでした。再読み込みしてください。", "empty"));
});
