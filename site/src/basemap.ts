import { ja } from "./ja";
import type { Map, StyleSpecification } from "maplibre-gl";

function pale(filtered: boolean): StyleSpecification {
  const credit = filtered ? ja.processedTiles : ja.tiles;
  return {
    version: 8,
    sources: {
      gsi: {
        type: "raster", tileSize: 256, minzoom: 9, maxzoom: 18,
        tiles: ["https://cyberjapandata.gsi.go.jp/xyz/pale/{z}/{x}/{y}.png"],
        attribution: `<a href="https://maps.gsi.go.jp/development/ichiran.html" target="_blank" rel="noopener noreferrer">${credit}</a>` +
          (filtered ? "" : ja.processed),
      },
    },
    layers: [
      { id: "paper", type: "background", paint: { "background-color": "#F5F0E6" } },
      { id: "base", type: "raster", source: "gsi",
        paint: { "raster-opacity": 1, "raster-saturation": -0.65 } },
    ],
  };
}

export function customizeDark(original: StyleSpecification) {
  const style = structuredClone(original);
  // Without a glyph URL MapLibre draws labels using local fonts.
  delete style.glyphs;
  for (const layer of style.layers) {
    const { id } = layer;
    if (layer.type === "background") {
      layer.paint = { ...layer.paint, "background-color": "#201F1C" };
    } else if (layer.type === "fill") {
      layer.paint ??= {};
      if (id === "water") layer.paint["fill-color"] = "#111820";
      if (id === "building") {
        layer.paint["fill-color"] = "#292723";
        layer.paint["fill-outline-color"] = "#34312C";
      }
      if (id === "landuse_park" || id === "landcover_wood") {
        delete layer.paint["fill-pattern"];
        layer.paint["fill-color"] = "#242A23";
      }
    } else if (layer.type === "line") {
      layer.paint ??= {};
      if (id === "waterway") layer.paint["line-color"] = "#111820";
      if (layer["source-layer"] === "transportation")
        layer.paint["line-color"] = /motorway|major/.test(id) ? "#514B42" : "#3B3731";
    } else if (layer.type === "symbol" && layer.layout?.["text-field"]) {
      layer.paint = { ...layer.paint, "text-color": "#B8B0A3",
        "text-halo-color": "#201F1C", "text-halo-width": 1.2 };
      // The public sprite names the small town dot with an underscore.
      const image = layer.layout["icon-image"];
      if (Array.isArray(image) && image[0] === "step" && image[2] === "circle-11") image[2] = "circle_11";
      if (layer["source-layer"] === "place" || layer["source-layer"] === "water_name")
        layer.layout["text-field"] = ["coalesce", ["get", "name:ja"], ["get", "name"], ""];
    }
  }
  return style;
}

async function fetchDark(): Promise<StyleSpecification> {
  const response = await fetch("https://tiles.openfreemap.org/styles/dark", {
    signal: AbortSignal.timeout(12000),
  });
  if (!response.ok) throw new Error("Dark map unavailable");
  const style: StyleSpecification = await response.json();
  if (style.version !== 8 || !Array.isArray(style.layers) ||
      !style.layers.some(layer => "source" in layer && style.sources[layer.source]?.type === "vector"))
    throw new Error("Missing dark vector layers");
  // Keep the provider's TileJSON source, including its linked attribution.
  return style;
}

export function basemap(map: Map, error: HTMLElement) {
  let cached: Promise<StyleSpecification> | undefined;
  let request = 0;
  let mode: "light" | "loading" | "dark" | "fallback";
  const canvas = map.getCanvas();

  function showPale(filtered: boolean) {
    mode = filtered ? "fallback" : "light";
    canvas.classList.toggle("filtered", filtered);
    error.hidden = true;
    map.setStyle(pale(filtered), { diff: false });
  }

  map.on("error", () => {
    if (mode === "dark") {
      // Detach the failed style once, even if several tile errors arrive together.
      showPale(true);
    } else if (mode !== "loading") error.hidden = false;
  });
  map.on("sourcedata", e => {
    if (e.sourceDataType === "content" && e.tile) error.hidden = true;
  });

  return async function setDark(dark: boolean) {
    const ticket = ++request;
    if (!dark) return showPale(false);
    mode = "loading";
    // Keep an already visible pale map subdued during the first fetch.
    canvas.classList.add("filtered");
    try {
      cached ??= fetchDark();
      const style = await cached;
      if (ticket !== request) return;
      mode = "dark";
      error.hidden = true;
      canvas.classList.remove("filtered");
      map.setStyle(customizeDark(style), { diff: false });
    } catch {
      cached = undefined;
      if (ticket === request) showPale(true);
    }
  };
}
