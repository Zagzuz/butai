import { ja } from "./ja";
import { bucket, categories, labels, type Bucket, type Show, type Venue } from "./schedule";
import { element, svg } from "./ui";
import { posterSource } from "./poster";

export const monograms = new Map([
  ["kadoza", "角"], ["mondo-yose", "門"], ["shichifukuza", "福"], ["yonenaritei", "よ"],
  ["namikiza", "並"], ["rakugo-museum", "落"], ["kyozome", "染"],
  ["hanjotei", "繁"], ["dorakutei", "動"], ["kirakukan", "喜"], ["waratei", "笑"],
  ["ngk", "花"], ["manzai-gekijyo", "漫"], ["morinomiya-manzai", "森"], ["morinomiya-owarai", "宮"], ["dotonbori", "道"],
  ["cine-nouveau", "ヴ"], ["nanagei", "七"], ["theater-seven", "セ"], ["planet-plus-one", "プ"],
  ["demachiza", "出"], ["kyoto-cinema", "京"], ["uplink-kyoto", "ア"], ["cine-libre-kobe", "リ"],
  ["minamiza", "南"], ["umegei", "梅"], ["hyogo-pac", "兵"], ["festival-hall", "フ"], ["nara100", "な"],
  ["meta-valley", "M"], ["holy-mountain", "H"],
  ["zepp-namba", "N"], ["zepp-osaka-bayside", "B"], ["bigcat", "C"], ["janus", "J"],
  ["takutaku", "磔"], ["kyoto-muse", "U"], ["chicken-george", "チ"],
  ["cinema-kobe", "神"], ["palcinema", "パ"],
  ["fany-ustone", "S"], ["fany-moriyama", "守"], ["fany-rohm", "ロ"], ["fany-kokusai", "国"],
  ["fany-ebisu", "亭"], ["fany-amity", "西"], ["fany-akashi", "明"], ["fany-akatombo", "赤"],
  ["fany-takemaru", "た"], ["fany-sazanka", "高"], ["fany-nara-park", "奈"], ["fany-wakayama", "城"],
  ["fany-ww", "W"], ["fany-yes", "Y"], ["fany-pollux", "本"], ["fany-ups", "橋"],
  ["fany-zaza", "新"], ["fany-nishinari", "成"], ["fany-parco", "心"], ["fany-namikiri", "浪"],
  ["fany-chuo", "央"], ["fany-ytv", "y"], ["fany-purple", "藤"], ["fany-lpag", "L"],
  ["fany-abc", "A"], ["fany-independent", "イ"], ["fany-cube", "グ"], ["fany-lovely", "ラ"],
  ["fany-may", "吹"], ["fany-gakuya", "楽"], ["fany-tsurumi", "鶴"], ["fany-muse", "O"],
  ["fany-sky", "k"], ["fany-gabu", "G"],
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
  if (period === "morning") {
    icon.append(svg("path", { d: "M2 19h20M5 16a7 7 0 0 1 14 0M12 12V2M8 6l4-4 4 4" }));
  } else if (period === "noon") {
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

function paintedOffset(letter: string, size: number, fontSize: number) {
  // Sample at double resolution so edges can land between CSS pixels.
  const canvas = document.createElement("canvas");
  const width = size * 2;
  canvas.width = canvas.height = width;
  const ctx = canvas.getContext("2d");
  if (!ctx) return;
  const family = getComputedStyle(document.documentElement).getPropertyValue("--font-serif");
  ctx.scale(2, 2);
  ctx.font = `700 ${fontSize * size / 100}px ${family}`;
  ctx.textAlign = "center";
  ctx.textBaseline = "alphabetic";
  // Use the font box only to reproduce SVG's central baseline.
  const m = ctx.measureText(letter);
  const baseline = size / 2 + (m.fontBoundingBoxAscent - m.fontBoundingBoxDescent) / 2;
  if (!Number.isFinite(baseline)) return;
  ctx.fillText(letter, size / 2, baseline);
  const { data } = ctx.getImageData(0, 0, width, width);
  let left = width, top = width, right = 0, bottom = 0;
  for (let y = 0; y < width; y++) {
    for (let x = 0; x < width; x++) {
      if (data[(y * width + x) * 4 + 3]! < 16) continue;
      left = Math.min(left, x);
      top = Math.min(top, y);
      right = Math.max(right, x + 1);
      bottom = Math.max(bottom, y + 1);
    }
  }
  if (!right) return;
  // Convert the displacement from pixel edges to the 100-unit viewBox.
  return {
    dx: (width - left - right) * 50 / width,
    dy: (width - top - bottom) * 50 / width,
  };
}

const offsets = new Map<string, { dx: number; dy: number }>();
function inkOffset(letter: string, size: number, fontSize: number) {
  const key = size + letter;
  const cached = offsets.get(key);
  if (cached) return cached;
  let offset;
  try {
    offset = paintedOffset(letter, size, fontSize);
  } catch {
    // Browsers can block canvas pixel access. Keep the SVG anchors centered.
  }
  offset ??= { dx: 0, dy: 0 };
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

// Only a confirmed cinema match may supply a poster. The site does no lookup.
export function eventTile(venue: Venue, show: Show, size: 64 | 160) {
  const fallback = () => venueTile(venue, show, size, true);
  if (venue.category !== "cinema" || typeof show.poster_url !== "string") return fallback();
  const src = posterSource(show.poster_url, size === 160);
  if (!src) return fallback();
  const image = element("img", "", "venue-tile");
  image.width = image.height = size;
  image.alt = show.title + ja.poster;
  image.loading = "lazy";
  image.referrerPolicy = "no-referrer";
  image.onerror = () => image.replaceWith(fallback());
  image.src = src;
  return image;
}
