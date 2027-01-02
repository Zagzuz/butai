import { ja, ticketLabels } from "./ja";
import { categories, safeUrl, timestamp, type Category, type Show, type Venue } from "./schedule";

export const notice = ja.notice;

export function element<K extends keyof HTMLElementTagNameMap>(tag: K, text = "", css = "") {
  const node = document.createElement(tag);
  node.className = css;
  node.textContent = text;
  return node;
}

export function button(label: string, click: () => void, css = "") {
  const node = element("button", label, css);
  node.onclick = click;
  return node;
}

const paths = {
  yose: "M2 8Q12 -2 22 8L12 19Z M7 5L12 19 17 5 M12 3V19 M10 21L14 17 M10 17L14 21",
  comedy: "M3 4H16V13H9L5 16V13H3Z M18 9H21V18H19V21L15 18H10V15",
  cinema: "M2 4H22V20H2Z M6 4V20 M18 4V20 M6 12H18 M2 9H6 M2 15H6 M18 9H22 M18 15H22",
  music: "M9 18V5L20 3V16 M9 9L20 7 M9 18A3 3 0 1 1 3 18A3 3 0 1 1 9 18 M20 16A3 3 0 1 1 14 16A3 3 0 1 1 20 16",
  theater: "M2 5H22V10A2 2 0 0 0 22 14V19H2V14A2 2 0 0 0 2 10Z M15 5V8 M15 11V13 M15 16V19",
  list: "M3 5H5 M9 5H21 M3 12H5 M9 12H21 M3 19H5 M9 19H21",
  timeline: "M3 3V21H22 M7 5H14V9H7Z M12 13H21V17H12Z",
  map: "M3 5L9 3 15 5 21 3V19L15 21 9 19 3 21Z M9 3V19 M15 5V21",
  moon: "M21 14A9.5 9.5 0 0 1 10 3A9.2 9.2 0 1 0 21 14Z",
  sun: "M17 12A5 5 0 1 1 7 12A5 5 0 1 1 17 12 M12 1V3 M12 21V23 M1 12H3 M21 12H23 M4 4L6 6 M18 18L20 20 M4 20L6 18 M18 6L20 4",
  search: "M17 10A7 7 0 1 1 3 10A7 7 0 1 1 17 10 M15 15L21 21",
  clock: "M22 12A10 10 0 1 1 2 12A10 10 0 1 1 22 12 M12 6V12L16 14",
  external: "M5 19 19 5M7 5H19V17",
  previous: "M15 5 8 12 15 19",
  next: "M9 5 16 12 9 19",
};

export function svg<K extends keyof SVGElementTagNameMap>(name: K, attributes: Record<string, string | number>) {
  const node = document.createElementNS("http://www.w3.org/2000/svg", name);
  for (const [key, value] of Object.entries(attributes)) node.setAttribute(key, String(value));
  return node;
}

export function icon(key: keyof typeof paths) {
  const node = svg("svg", { viewBox: "0 0 24 24", "aria-hidden": "true", class: "icon" });
  node.append(svg("path", { d: paths[key] }));
  return node;
}

export function tag(category: Category) {
  const node = element("span", categories[category], "tag " + category);
  node.prepend(icon(category));
  return node;
}

export function source(label: string, title: string, ...urls: string[]) {
  const href = urls.map(safeUrl).find(Boolean);
  if (!href) return element("span", ja.noLink);
  const link = element("a", label, "external");
  link.href = href;
  link.target = "_blank";
  link.rel = "noopener noreferrer";
  link.setAttribute("aria-label", title + "の" + label + ja.newTab);
  link.append(icon("external"));
  return link;
}

export function sale(show: Show) {
  const ticket = show.ticket;
  if (!ticket || !ticketLabels.includes(ticket.label) ||
      !/^https:\/\/ticket\.fany\.lol\/reception\/\d{1,12}\/\d{1,12}$/.test(ticket.url)) return;
  return ticket;
}

export function ticketMark(show: Show, expanded = false, compact = false) {
  const ticket = sale(show);
  if (!ticket) return;
  const text = ja.fany + " " + ticket.label;
  const mark = element("small", expanded && !compact ? text : ticket.label, "ticket-mark");
  mark.title = text;
  if (ticket.label.endsWith(ja.saleEnd)) mark.classList.add("ended");
  if (expanded && ticket.url !== show.source_url) {
    const link = source(mark.textContent!, show.title, ticket.url);
    link.title = text;
    link.className = mark.className;
    return link;
  }
  return mark;
}

export function linkOnly(v: Venue) {
  return v.coverage === "link_only" || v.status === "disabled" || v.status === "blocked";
}

export function official(v: Venue) {
  return source(/^https:\/\/x\.com\//.test(v.schedule_url) ? ja.xSchedule : ja.officialSchedule,
    v.name_ja, v.schedule_url, v.official_url, v.source_url);
}

export function incomplete(only = false) {
  const badge = element("span", only ? ja.linkOnly : ja.partial, "badge partial");
  badge.append(element("span", "：" + notice, "sr notice"));
  return badge;
}

export function lastSuccess(v: Venue) {
  return v.last_success_at ? ja.lastFetch + timestamp(new Date(v.last_success_at)) + ja.jst : ja.noHistory;
}

export function stale(v: Venue) {
  const node = element("span", ja.stale, "badge warning");
  node.prepend(icon("clock"));
  node.append(element("span", lastSuccess(v), "sr"));
  return node;
}

export function openDialog(title: string, ...nodes: Element[]) {
  const dialog = element("dialog");
  dialog.setAttribute("aria-labelledby", "dialog-title");
  const heading = element("h2", title);
  heading.id = "dialog-title";
  const close = button(ja.close, () => dialog.close(), "outline");
  close.autofocus = true;
  dialog.append(heading, ...nodes, close);
  dialog.onclick = event => {
    const box = dialog.getBoundingClientRect();
    if (event.target === dialog && (event.clientX < box.left || event.clientX > box.right ||
        event.clientY < box.top || event.clientY > box.bottom)) dialog.close();
  };
  dialog.onclose = () => dialog.remove();
  document.body.append(dialog);
  dialog.showModal();
  // On short screens focusing Close can scroll the title out of view.
  if (dialog.scrollTop > 0) {
    dialog.focus({ preventScroll: true });
    dialog.scrollTop = 0;
  }
  return dialog;
}
