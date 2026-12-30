import type { Venue } from "./schedule";

declare const maplibregl: typeof import("maplibre-gl");

// A few dozen pins. Merge overlapping footprints during zoom, including
// exact coordinate ties at maximum zoom. Keep catalog order in the chooser.
function groups(map: maplibregl.Map, venues: Venue[], labels: boolean) {
  // Allow for the bottom tip, focus ring, shadow and pixel rounding.
  // At overview scale reserve room for a city label and a two-digit count.
  const spacing = labels ? { x: 112, y: 72 } : { x: 54, y: 60 };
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

export function createMap(all: Venue[], choose: (venues: Venue[]) => void, reset: () => void) {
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
    return { top: 70, bottom: 34, left: side, right: side };
  }
  const map = new Map({
    container, bounds: bounds(all), fitBoundsOptions: { padding: padding(), maxZoom: 15 },
    minZoom: 8, maxZoom: 17, maxPitch: 0, dragRotate: false, touchPitch: false,
    renderWorldCopies: false,
    locale: {
      "Map.Title": "会場地図", "NavigationControl.ZoomIn": "拡大", "NavigationControl.ZoomOut": "縮小",
    },
    attributionControl: { compact: false },
    style: {
      version: 8,
      sources: {
        gsi: {
          type: "raster", tileSize: 256, minzoom: 9, maxzoom: 18,
          tiles: ["https://cyberjapandata.gsi.go.jp/xyz/pale/{z}/{x}/{y}.png"],
          attribution: '<a href="https://maps.gsi.go.jp/development/ichiran.html" target="_blank" rel="noopener noreferrer">地理院タイル</a>',
        },
      },
      layers: [{ id: "base", type: "raster", source: "gsi", paint: { "raster-opacity": 0.82 } }],
    },
  });
  map.touchZoomRotate.disableRotation();
  map.addControl(new NavigationControl({ showCompass: false }), "bottom-right");
  map.on("error", () => { error.hidden = false; });
  map.on("sourcedata", e => { if (e.sourceDataType === "content" && e.tile) error.hidden = true; });

  let visible = all;
  let selected: Venue | undefined;
  const markers: maplibregl.Marker[] = [];

  let previous: ReturnType<typeof groups> = [];
  let labelled = false;

  function draw(zooming = false) {
    const labels = map.getZoom() < 10;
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
      if (pin.venues.length > 1) {
        node.classList.add("cluster");
        if (labels && pin.venues.every(v => v.city === first.city)) {
          node.classList.add("labelled");
          node.textContent = first.city;
        }
        const count = document.createElement("span");
        count.textContent = String(pin.venues.length);
        node.append(count);
      } else {
        node.classList.add(first.category);
      }
      if (selected && pin.venues.includes(selected)) node.classList.add("selected");
      node.title = names;
      node.setAttribute("aria-label", names);
      node.onclick = () => choose(visible.filter(v => pin.venues.includes(v)));
      markers.push(new Marker({ element: node, anchor: "bottom" })
        .setLngLat(map.unproject([pin.x, pin.y])).addTo(map));
    }
  }

  function fit(venues: Venue[]) {
    map.fitBounds(bounds(venues), { padding: padding(), maxZoom: 15, duration: 0 });
  }
  overview.hidden = false;
  overview.onclick = () => { reset(); fit(visible); };
  map.on("zoom", () => draw(true));
  map.on("resize", () => fit(visible));
  draw();
  return {
    update(venues: Venue[], venue?: Venue) {
      const changed = visible.length !== venues.length || venues.some((v, i) => v !== visible[i]);
      if (!changed && selected === venue) return;
      visible = venues;
      selected = venue;
      if (selected) fit([selected]);
      else if (changed) fit(visible);
      draw();
    },
    fit,
  };
}
