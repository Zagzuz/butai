import { ja } from "./ja";
import { basemap } from "./basemap";
import { categories, unsupported, type Show, type Venue } from "./schedule";
import { element, icon, sale } from "./ui";

declare const maplibregl: typeof import("maplibre-gl");

// A few dozen pins. Merge overlapping footprints during zoom, including
// exact coordinate ties at maximum zoom. Keep catalog order in the chooser.
function groups(map: maplibregl.Map, venues: Venue[], labels: boolean) {
  // Allow for the 44px hit area, focus ring, shadow and pixel rounding.
  // At overview scale reserve room for a city label and a two-digit count.
  const spacing = labels ? { x: 112, y: 72 } : { x: 56, y: 64 };
  const pins = venues.map(venue => {
    const { x, y } = map.project([venue.lon, venue.lat]);
    return { x, y, venues: [venue] };
  });
  for (let i = 0; i < pins.length; i++) {
    const a = pins[i]!;
    for (let j = i + 1; j < pins.length; j++) {
      const b = pins[j]!;
      if (Math.abs(a.x - b.x) >= spacing.x || Math.abs(a.y - b.y) >= spacing.y) continue;
      const weight = b.venues.length / (a.venues.length + b.venues.length);
      a.x += (b.x - a.x) * weight;
      a.y += (b.y - a.y) * weight;
      a.venues.push(...b.venues);
      pins.splice(j, 1);
      // Moving the centre can introduce a new collision with an earlier pin.
      i = -1;
      break;
    }
  }
  return pins;
}

export function createMap(all: Venue[], next: ReadonlyMap<string, Show>, choose: (venues: Venue[]) => void, reset: () => void) {
  const container = document.querySelector<HTMLElement>("#map")!;
  const error = document.querySelector<HTMLElement>("#map-error")!;
  const overview = document.querySelector<HTMLButtonElement>("#reset")!;
  const { Map, Marker, NavigationControl, LngLatBounds } = maplibregl;
  const bounds = (venues: Venue[]) => {
    const box = new LngLatBounds();
    for (const venue of venues) box.extend([venue.lon, venue.lat]);
    return box;
  };
  function padding() {
    const side = container.clientWidth >= 680 ? 90 : 58;
    return { top: 88, bottom: 128, left: side, right: side };
  }
  const map = new Map({
    container, bounds: bounds(all), fitBoundsOptions: { padding: padding(), maxZoom: 15 },
    minZoom: 6.5, maxZoom: 17, maxPitch: 0, dragRotate: false, touchPitch: false,
    renderWorldCopies: false,
    locale: {
      "Map.Title": ja.mapTitle, "NavigationControl.ZoomIn": ja.zoomIn, "NavigationControl.ZoomOut": ja.zoomOut,
    },
    attributionControl: { compact: false },
  });
  map.touchZoomRotate.disableRotation();
  map.addControl(new NavigationControl({ showCompass: false }), "bottom-right");
  const setDark = basemap(map, error);
  setDark(document.documentElement.dataset.theme === "dark");

  let visible = all;
  let lastShows = [...next.values()];
  let selected: Venue | undefined;
  const markers: maplibregl.Marker[] = [];

  let previous: ReturnType<typeof groups> = [];
  let labelled = false;

  function draw(zooming = false) {
    const labels = map.getZoom() < 10 && container.clientWidth >= 680;
    const pins = groups(map, visible, labels);
    // MapLibre moves existing markers. Only rebuild during zoom when a group changes.
    if (zooming && labels === labelled && pins.length === previous.length &&
        pins.every(({ venues }, i) => venues.length === previous[i]!.venues.length &&
          venues.every((v, j) => v === previous[i]!.venues[j]))) return;
    previous = pins;
    labelled = labels;
    for (const marker of markers) marker.remove();
    markers.length = 0;
    for (const pin of pins) {
      const first = pin.venues[0]!;
      const node = document.createElement("button");
      const names = pin.venues.map(v => v.name_ja).join("、");
      node.className = "pin";
      const grey = pin.venues.filter(unsupported).length;
      if (grey === pin.venues.length) node.classList.add("unsupported");
      else if (grey) node.classList.add("mixed");
      const face = element("span", "", "face");
      node.append(face);
      if (pin.venues.length > 1) {
        node.classList.add("cluster");
        const city = pin.venues.every(v => v.city === first.city) ? first.city : "";
        // The two music rooms share an address, even at maximum zoom.
        if (!grey && pin.venues.every(v => v.category === "music")) {
          node.classList.add("music");
          face.append(icon("music"));
        } else if (labels && city) {
          node.classList.add("labelled");
          face.textContent = city.replace(/市$/, "");
        }
        face.append(element("span", String(pin.venues.length)));
        node.ariaLabel = (city ? city + "、" : "") + pin.venues.length + "会場、" + names;
      } else {
        node.classList.add(first.category);
        face.append(icon(first.category));
        node.ariaLabel = categories[first.category] + "、" + names;
      }
      if (grey) node.ariaLabel += "、" + ja.unsupportedVenues + " " + grey;
      node.ariaPressed = String(!!selected && pin.venues.includes(selected));
      node.title = names;
      const shows = pin.venues.flatMap(v => next.get(v.id) ?? []);
      const marked = shows.find(sale);
      if (marked) {
        const hint = pin.venues.length === 1
          ? [marked.date, marked.time, marked.title, ja.fany, marked.ticket!.label].join(" ")
          : ja.ticketInfo;
        node.append(element("small", ja.ticketPin, "ticket-pin"));
        node.ariaLabel += "、" + hint;
        node.title += "　" + hint;
      }
      node.onclick = () => choose(visible.filter(v => pin.venues.includes(v)));
      markers.push(new Marker({ element: node, anchor: "center" })
        .setLngLat(map.unproject([pin.x, pin.y])).addTo(map));
    }
  }

  function fit(venues: Venue[]) {
    if (venues.length) map.fitBounds(bounds(venues), { padding: padding(), maxZoom: 15, duration: 0 });
  }
  overview.hidden = false;
  overview.onclick = () => {
    reset();
    selected = undefined;
    fit(visible);
    draw();
  };
  map.on("zoom", () => draw(true));
  draw();
  return {
    setDark,
    resize() { map.resize(); },
    update(venues: Venue[], venue?: Venue, refit = false) {
      const changed = visible.length !== venues.length || venues.some((v, i) => v !== visible[i]);
      const shows = [...next.values()];
      if (!changed && selected === venue && !refit && shows.length === lastShows.length &&
          shows.every((show, i) => show === lastShows[i])) return;
      lastShows = shows;
      visible = venues;
      selected = venue;
      if (selected) fit([selected]);
      else if (refit) fit(visible);
      draw();
    },
    fit,
  };
}
