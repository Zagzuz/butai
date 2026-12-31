import { bucket, categories, labels, type Bucket, type Show, type Venue } from "./schedule";
import { element, svg } from "./ui";

export const monograms = new Map([
  ["hanjotei", "繁"], ["dorakutei", "動"], ["kirakukan", "喜"], ["waratei", "笑"],
  ["ngk", "花"], ["manzai-gekijyo", "漫"], ["morinomiya-manzai", "森"], ["morinomiya-owarai", "宮"],
  ["cine-nouveau", "ヴ"], ["nanagei", "七"], ["theater-seven", "セ"], ["planet-plus-one", "プ"],
  ["demachiza", "出"], ["kyoto-cinema", "京"], ["uplink-kyoto", "ア"], ["cine-libre-kobe", "リ"],
  ["cinema-kobe", "神"], ["palcinema", "パ"],
]);

export function badgePeriod({ time, opening_date_only }: Pick<Show, "time" | "opening_date_only">) {
  return !opening_date_only && typeof time === "string" && /^([01]\d|2[0-3]):[0-5]\d$/.test(time)
    ? bucket(time) : null;
}

function badge(period: Bucket, large: boolean) {
  const center = large ? 83 : 81.5;
  const width = large ? 23 : 26;
  const start = center - width / 2;
  const group = svg("g", { "aria-hidden": "true" });
  const icon = svg("svg", {
    class: "time-icon", x: start, y: start, width, height: width, viewBox: "0 0 24 24", "aria-hidden": "true",
    fill: "none", stroke: "currentColor", "stroke-width": 2.2, "stroke-linecap": "round",
    "stroke-linejoin": "round", focusable: "false",
  });
  const solid = { fill: "currentColor", stroke: "none" };
  if (period === "noon") {
    icon.append(svg("circle", { cx: 12, cy: 12, r: 4.2, ...solid }),
      svg("path", { d: "M12 2v2.5M12 19.5V22M2 12h2.5M19.5 12H22M4.9 4.9l1.8 1.8M17.3 17.3l1.8 1.8M4.9 19.1l1.8-1.8M17.3 6.7l1.8-1.8" }));
  } else if (period === "evening") {
    icon.append(svg("path", { d: "M6 15a6 6 0 0 1 12 0Z", ...solid }),
      svg("path", { d: "M2 15h20M6 19.5h12M12 3v2.5M4.5 6.5l1.8 1.8M19.5 6.5l-1.8 1.8" }));
  } else {
    icon.append(svg("path", { d: "M20.2 14.8A8.7 8.7 0 0 1 9.2 3.8a8.7 8.7 0 1 0 11 11Z", ...solid }));
  }
  group.append(svg("circle", { cx: center, cy: center, r: large ? 15 : 17 }), icon);
  return group;
}

// SVG central aligns the font box. Measure the ink inside it once per glyph
// and size, since even the vertical bearing differs between system Minchos.
const offsets = new Map<string, { dx: number; dy: number }>();
let canvas: CanvasRenderingContext2D | null;
function inkOffset(letter: string, size: number, fontSize: number) {
  const key = size + letter;
  const cached = offsets.get(key);
  if (cached) return cached;
  canvas ??= document.createElement("canvas").getContext("2d");
  if (!canvas) return {};
  const family = getComputedStyle(document.documentElement).getPropertyValue("--font-serif");
  const scale = size / 100;
  canvas.font = `700 ${fontSize * scale}px ${family}`;
  canvas.textAlign = "center";
  const m = canvas.measureText(letter);
  if (!Number.isFinite(m.fontBoundingBoxAscent)) return {};
  const offset = {
    dx: (m.actualBoundingBoxLeft - m.actualBoundingBoxRight) / (2 * scale),
    dy: (m.actualBoundingBoxAscent - m.actualBoundingBoxDescent
      - m.fontBoundingBoxAscent + m.fontBoundingBoxDescent) / (2 * scale),
  };
  offsets.set(key, offset);
  return offset;
}

export function venueTile(venue: Venue, show: Pick<Show, "time" | "opening_date_only">,
    size: 64 | 160, decorative = false) {
  const category = Object.hasOwn(categories, venue.category) ? venue.category : "theater";
  const letter = monograms.get(venue.id) ?? Array.from(venue.name_ja)[0] ?? "？";
  const period = badgePeriod(show);
  const large = size >= 120;
  const fontSize = large ? 52 : 49;
  const tile = svg("svg", {
    class: "venue-tile " + category, width: size, height: size, viewBox: "0 0 100 100", focusable: "false",
  });
  if (decorative) tile.setAttribute("aria-hidden", "true");
  else {
    tile.setAttribute("role", "img");
    tile.setAttribute("aria-label", (venue.name_ja || letter) + (period ? "・" + labels[period] : ""));
  }
  const frame = category === "yose" || category === "comedy"
    ? svg("circle", { cx: 50, cy: 50, r: 48.5 })
    : svg("path", { d: "M1.5 1.5H98.5V98.5H1.5Z" });
  frame.classList.add("tile-body");
  const text = svg("text", {
    x: 50, y: 50, "font-size": fontSize, "text-anchor": "middle", "dominant-baseline": "central",
    ...inkOffset(letter, size, fontSize),
  });
  text.textContent = letter;
  tile.append(frame, text);
  if (period) tile.append(badge(period, large));
  return tile;
}

// Only a confirmed cinema match may supply a local poster. No image lookup
// or third-party requests are needed to display the schedule.
export function eventTile(venue: Venue, show: Show, size: 64 | 160) {
  const fallback = () => venueTile(venue, show, size, true);
  if (venue.category !== "cinema" || typeof show.poster_url !== "string" || !show.poster_url.trim())
    return fallback();
  let url: URL;
  try {
    url = new URL(show.poster_url, document.baseURI);
  } catch {
    return fallback();
  }
  if (url.origin !== location.origin || url.protocol !== location.protocol || url.username || url.password)
    return fallback();
  const image = element("img", "", "venue-tile");
  image.width = image.height = size;
  image.alt = "";
  image.ariaHidden = "true";
  image.setAttribute("focusable", "false");
  image.onerror = () => image.replaceWith(fallback());
  image.src = url.href;
  return image;
}
