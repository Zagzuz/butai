import { ja } from "./ja";
import { weekday } from "./dates";
import {
  dateLabel, safeUrl, sellerLinks, shiftDate, slot, slots, stopped, timeLabel, unsupported, type Show, type Venue,
} from "./schedule";
import { eventTile } from "./tiles";
import {
  button, element, icon, incomplete, lastSuccess, linkOnly, notice, official, openDialog, source, stale, tag, ticketMark,
} from "./ui";

const explanation = ja.explanation;

function correction() {
  const link = element("a", ja.correction, "correction");
  link.href = "https://github.com/Zagzuz/butai/issues";
  return link;
}

function posterCredit() {
  const credit = element("div", "", "notice");
  const logo = element("img");
  logo.src = "tmdb.svg";
  logo.alt = "TMDB";
  logo.width = 92;
  logo.height = 12;
  const english = element("p", "This product uses the TMDB API but is not endorsed or certified by TMDB.");
  english.lang = "en";
  credit.append(logo, element("p", ja.tmdb), english);
  return credit;
}

export function about(updated: string, themes: HTMLFieldSetElement) {
  openDialog(ja.aboutTitle,
    element("p", ja.aboutText),
    element("p", updated), element("p", explanation), themes, correction(), posterCredit());
}

export function footer() {
  const node = element("footer");
  node.append(correction());
  return node;
}

function summary(label: string) {
  const node = element("summary", label);
  node.prepend(icon("next"));
  return node;
}

export function disclosure() {
  const details = element("details");
  details.append(summary(notice), element("p", explanation));
  return details;
}

export function staleBanner(venues: Venue[]) {
  const banner = element("details", "", "banner warning");
  banner.append(summary(venues.length + ja.failed));
  for (const v of venues) banner.append(element("p", v.name_ja + "　" + lastSuccess(v)));
  return banner;
}

export function empty(title: string, text: string, ...actions: HTMLElement[]) {
  const node = element("div", "", "empty");
  node.append(element("h2", title));
  if (text) node.append(element("p", text));
  node.append(...actions);
  return node;
}

function coverage() {
  return element("p", notice, "notice");
}

export function place(v: Venue, select?: () => void, next?: Show) {
  const row = element("div", "", "place " + v.category);
  if (unsupported(v)) {
    row.classList.add("unsupported");
    const type = {
      cinema: ja.cinemaVenue, yose: ja.yose, comedy: ja.theaterVenue, theater: ja.theaterVenue, music: ja.musicVenue,
    }[v.category];
    row.append(element("p", type + "　" + v.city));
    if (select) {
      const name = button(v.name_ja, select, "name");
      name.append(icon("next"));
      row.append(name);
    } else {
      const heading = element("h2", v.name_ja);
      heading.tabIndex = -1;
      row.append(heading, element("p", ja.unsupportedShows));
      if (v.closingDate) row.append(element("p", v.closingDate + " " + ja.closing));
    }
    if (v.status === "stale") row.append(stale(v), element("span", lastSuccess(v)));
    row.append(source(ja.official, v.name_ja, v.official_url, v.schedule_url));
    return row;
  }
  row.append(tag(v.category));
  if (!select) {
    const heading = element("h2", v.name_ja);
    heading.tabIndex = -1;
    row.append(heading);
    if (v.name_en && v.name_en !== v.name_ja) {
      const english = element("p", v.name_en);
      english.lang = "en";
      row.append(english);
    }
  } else {
    const name = button(v.name_ja, select, "name");
    name.append(icon("next"));
    row.append(name);
  }
  row.append(element("p", v.address));
  const mark = next && ticketMark(next);
  if (next && mark) {
    const preview = element("p", dateLabel(next.date) + " " + timeLabel(next) + " ");
    preview.append(mark, "　", next.title);
    row.append(preview);
  }
  const links = element("div", "", "links");
  const only = linkOnly(v);
  if (v.coverage !== "full" || only) links.append(select ? incomplete(only) : coverage());
  if (v.status === "manual") links.append(element("span", ja.manual));
  if (stopped(v)) links.append(element("span", ja.blocked, "badge"));
  if (v.status === "stale") links.append(stale(v), element("span", lastSuccess(v)));
  if (only) {
    if (select) links.append(official(v));
    else links.append(element("span", ja.linkOnly, "badge"));
  } else {
    const href = [v.source_url, v.schedule_url, v.official_url].map(safeUrl).find(Boolean);
    links.append(source(ja.source, v.name_ja, href ?? ""));
    if (safeUrl(v.official_url) && safeUrl(v.official_url) !== href)
      links.append(source(ja.official, v.name_ja, v.official_url));
  }
  row.append(links);
  return row;
}

function when(show: Show) {
  if (!show.time) return element("strong", show.opening_date_only ? timeLabel(show) : ja.unknownTime);
  const node = element("time", show.time, "time");
  node.dateTime = show.date + "T" + show.time + "+09:00";
  return node;
}

function wrappingButton(parts: string[], click: () => void, css: string) {
  const link = button("", click, css);
  for (const part of parts) {
    if (!part) continue;
    if (link.hasChildNodes()) link.append(element("wbr"));
    link.append(part);
  }
  return link;
}

export function venueButton(name: string, select: () => void, css = "") {
  // Break around katakana runs (including ー) and known compounds.
  // プラネット + プラスワン may need two lines with enlarged text.
  const parts = name.split(/(プラネット(?=プラスワン)|[\p{Script=Katakana}ー]{2,}・?|森ノ宮|お笑い|繁昌亭|藝術劇場|漫才劇場)/u);
  return wrappingButton(parts, select, css);
}

const japaneseWords = typeof Intl.Segmenter === "function" ? new Intl.Segmenter("ja", { granularity: "word" }) : null;
const katakana = /[\p{Script=Katakana}ー]/u;

function titleParts(title: string) {
  // Even the narrow ticket fits nine full-width characters. Respect spaces
  // and brackets first, then offer extra breaks inside longer runs.
  const parts: string[] = [];
  let start = 0;
  for (const match of title.matchAll(/[\p{L}\p{M}\p{N}]{10,}/gu)) {
    const run = match[0];
    // Older browsers can still break at transitions into kanji or katakana.
    const boundaries = japaneseWords?.segment(run) ?? run.matchAll(/\p{Script=Han}+|[\p{Script=Katakana}ー]+/gu);
    for (const { index } of boundaries) {
      if (!index) continue;
      // Japanese word segmentation can separate particles, okurigana and
      // parts of transliterations. Keep them attached to the preceding word.
      if (/\p{Script=Hiragana}/u.test(run[index]!)) continue;
      if (katakana.test(run[index - 1]!) && katakana.test(run[index]!)) continue;
      const end = match.index + index;
      parts.push(title.slice(start, end));
      start = end;
    }
  }
  parts.push(title.slice(start));
  return parts;
}

function showSource(show: Show, venue: Venue, expanded: boolean) {
  return source(expanded ? ja.sourceDetail : ja.source, show.title,
    show.source_url, venue.source_url, venue.schedule_url, venue.official_url);
}

function programmeNotes(show: Show, venue: Venue) {
  const notes = document.createDocumentFragment();
  if (show.performers.length)
    notes.append(element("p", (venue.category === "music" ? "" : ja.performers) + show.performers.join("、")));
  const program = show.program.filter(item => item !== show.title);
  if (program.length) notes.append(element("p", program.join("、")));
  return notes;
}

function eventVenue(show: Show, venue: Venue): Venue {
  return show.fanyStale === undefined ? venue :
    { ...venue, status: "stale", last_success_at: show.fanyStale };
}

function eventInfo(body: HTMLElement, show: Show, venue: Venue, select?: () => void, expanded = false) {
  venue = eventVenue(show, venue);
  const links = element("div", "", "links");
  if (select || expanded) links.append(tag(venue.category));
  if (select) links.append((expanded ? button : venueButton)(venue.name_ja, select, "venue-link"));
  else if (expanded) links.append(element("span", venue.name_ja));
  if (show.origin === "manual" && (select || expanded || venue.status !== "manual"))
    links.append(element("span", ja.manual));
  const credit = showSource(show, venue, expanded);
  const mark = ticketMark(show, expanded);
  if (mark && !expanded) links.append(mark);
  links.append(credit);
  body.append(links);
  if (mark && expanded) body.append(mark);
  const notes = programmeNotes(show, venue);
  if (notes.hasChildNodes()) {
    const details = element("details");
    details.open = expanded;
    const label = venue.category === "cinema" ? ja.screening : venue.category === "music" ? ja.musicCast : ja.cast;
    details.append(summary(label), notes);
    body.append(details);
  }
  if (venue.status === "stale") body.append(stale(venue));
  return credit;
}

function ticketSellers(show: Show) {
  const group = element("div", "", "sellers");
  for (const { label, href, direct } of sellerLinks(show)) {
    const link = source(label, show.title, href);
    link.className = direct ? "seller-button" : "seller-search";
    group.append(link);
  }
  return group;
}

export function showDetail(show: Show, v: Venue, select?: () => void) {
  const body = element("div");
  body.append(show.date + "　", when(show));
  const credit = eventInfo(body, show, v, select && (() => {
    body.closest("dialog")?.close();
    select();
  }), true);
  if (v.coverage !== "full") body.append(coverage());
  const current = eventVenue(show, v);
  if (current.status === "stale") body.append(element("p", lastSuccess(current)));
  const schedule = official(v);
  if (schedule.getAttribute("href") !== credit.getAttribute("href")) body.append(schedule);
  body.append(ticketSellers(show));
  openDialog(show.title, eventTile(v, show, 160), body);
}

function ticketDetails(show: Show, venue: Venue, select: () => void) {
  const body = element("div");
  venue = eventVenue(show, venue);
  const tile = eventTile(venue, show, 160);
  const date = element("p", dateLabel(show.date), "show-date");
  date.append(when(show));
  const mark = ticketMark(show, true, true);
  if (mark) date.append(mark);
  const where = element("div", "", "links");
  where.append(tag(venue.category), venueButton(venue.name_ja, select, "venue-link"));
  if (venue.coverage !== "full") where.append(incomplete());
  if (venue.status === "stale") where.append(stale(venue));
  if (show.origin === "manual") where.append(element("span", ja.manual));
  const actions = element("div", "", "links");
  actions.append(showSource(show, venue, true),
    button(ja.details, () => showDetail(show, venue, select), "outline"));
  body.append(tile, date, element("h2", show.title), where, programmeNotes(show, venue),
    actions, ticketSellers(show), correction());
  if (tile instanceof HTMLImageElement) {
    const credit = posterCredit();
    body.append(credit);
    tile.addEventListener("error", () => credit.remove(), { once: true });
  }
  return body;
}

export function ticketPane(results: HTMLElement, desktop: MediaQueryList, byId: Map<string, Venue>,
    select: (venue: Venue) => void, initial: Show) {
  const pane = element("aside");
  pane.id = "ticket-pane";
  pane.ariaLive = "polite";
  let selected = initial;
  let active: HTMLButtonElement | undefined;

  function sync() {
    if (!desktop.matches) {
      active?.removeAttribute("aria-current");
      pane.remove();
      return;
    }
    const venue = byId.get(selected.venue_id)!;
    pane.replaceChildren(ticketDetails(selected, venue, () => select(venue)));
    if (!pane.isConnected) results.append(pane);
    pane.scrollTop = 0;
    if (active) active.ariaCurrent = "true";
  }

  sync();
  return {
    sync,
    selected: () => selected,
    remove: () => pane.remove(),
    bind(row: HTMLElement, listing: HTMLButtonElement, show: Show) {
      if (selected === show) {
        active = listing;
        if (desktop.matches) listing.ariaCurrent = "true";
      }
      function choose() {
        if (!desktop.matches || selected === show) return;
        active?.removeAttribute("aria-current");
        active = listing;
        selected = show;
        sync();
      }
      row.addEventListener("focusin", choose);
      // Keyboard activation can still open the dialog directly after focus
      // selects the ticket. Pointer users have the pane's 詳細を見る button.
      const open = listing.onclick!;
      listing.onclick = event => {
        if (desktop.matches && event.detail) choose();
        else open.call(listing, event);
      };
    },
  };
}

function dayHeading(date: string, today: string) {
  const heading = element("h2", "", "day");
  heading.id = "day-" + date;
  const d = new Date(date);
  const year = date.slice(0, 4) !== today.slice(0, 4) || date.endsWith("-01-01")
    ? d.getUTCFullYear() + "年" : "";
  const time = element("time", year + (d.getUTCMonth() + 1) + "月" + d.getUTCDate() + "日 ");
  time.dateTime = date;
  time.append(weekday(date, true));
  heading.append(time);
  if (date === today || date === shiftDate(today, 1))
    heading.append(element("span", date === today ? ja.today : ja.tomorrow, "today"));
  return heading;
}

export function programme(events: Show[], byId: Map<string, Venue>, today: string,
    select?: (v: Venue) => void, expand?: () => void, pane?: ReturnType<typeof ticketPane>) {
  const list = document.createDocumentFragment();
  // Export order is chronological except that null starts may precede timed starts.
  const days = new Map<string, Show[]>();
  for (const show of events) {
    if (!days.has(show.date)) days.set(show.date, []);
    days.get(show.date)!.push(show);
  }
  function renderDay([date, shows]: [string, Show[]]) {
    const section = element("section", "", "day-group");
    const heading = dayHeading(date, today);
    section.setAttribute("aria-labelledby", heading.id);
    section.append(heading);
    for (const label of slots) {
      const group = shows.filter(s => slot(s.time) === label);
      if (!group.length) continue;
      section.append(element("h3", label, "slot"));
      for (const show of group) {
        const venue = byId.get(show.venue_id)!;
        const row = element("article", "", venue.category);
        const time = element("div", "", "when");
        time.append(when(show));
        const body = element("div");
        const title = element("h4");
        const openVenue = select && (() => select(venue));
        const listing = wrappingButton(titleParts(show.title), () => showDetail(show, venue, openVenue), "listing");
        pane?.bind(row, listing, show);
        title.append(listing);
        body.append(title);
        eventInfo(body, show, venue, openVenue);
        row.append(time, body, eventTile(venue, show, 64));
        section.append(row);
      }
    }
    return section;
  }
  // Keep complete days together, even when one venue has many starts.
  const groups = [...days];
  const initial = expand ? 7 : groups.length;
  list.append(...groups.slice(0, initial).map(renderDay));
  let more: HTMLButtonElement | undefined;
  function reveal() {
    if (!more) return;
    const rest = groups.slice(initial).map(renderDay);
    more.replaceWith(...rest);
    more = undefined;
    expand?.();
    return rest[0]!.querySelector("h2")!;
  }
  if (groups.length > initial) {
    more = button(ja.more, () => {
      const heading = reveal()!;
      heading.tabIndex = -1;
      heading.focus();
    }, "more outline");
    list.append(more);
  }
  return { list, dates: [...days.keys()], reveal };
}
