import { expect, test } from "bun:test";
import type { ExpressionSpecification, StyleSpecification } from "maplibre-gl";
import { customizeDark } from "../src/basemap";

test("night styling keeps source credits, route numbers and unrelated layers intact", () => {
  const style: StyleSpecification = {
    version: 8, glyphs: "https://example.org/fonts/{fontstack}/{range}.pbf",
    sources: { tiles: { type: "vector", attribution: "Fixture", url: "https://example.org/tiles" } },
    layers: [
      { id: "paper", type: "background" },
      ...["water", "building", "landuse_park", "landcover_wood"].map(id =>
        ({ id, type: "fill" as const, source: "tiles", paint: { "fill-opacity": 0.8 } })),
      { id: "waterway", type: "line", source: "tiles" },
      ...["road_motorway", "major_bridge", "street"].map(id =>
        ({ id, type: "line" as const, source: "tiles", "source-layer": "transportation" })),
      ...["place", "water_name", "transportation_name"].map(id =>
        ({ id, type: "symbol" as const, source: "tiles", "source-layer": id, layout: { "text-field": "{ref}" } })),
      { id: "icon", type: "symbol", source: "tiles", layout: { "icon-image": "oneway" } },
    ],
  };
  const before = structuredClone(style);
  const result = customizeDark(style);
  expect(style).toEqual(before);
  expect(result.glyphs).toBeUndefined();
  expect(result.sources).toEqual(style.sources);
  const label = { "text-color": "#B8B0A3", "text-halo-color": "#201F1C", "text-halo-width": 1.2 };
  const japanese: ExpressionSpecification = ["coalesce", ["get", "name:ja"], ["get", "name"], ""];
  expect(result.layers.map(layer => layer.paint)).toEqual([
    { "background-color": "#201F1C" },
    { "fill-color": "#111820", "fill-opacity": 0.8 },
    { "fill-color": "#292723", "fill-outline-color": "#34312C", "fill-opacity": 0.8 },
    { "fill-color": "#242A23", "fill-opacity": 0.8 },
    { "fill-color": "#242A23", "fill-opacity": 0.8 },
    { "line-color": "#111820" },
    { "line-color": "#514B42" }, { "line-color": "#514B42" }, { "line-color": "#3B3731" },
    label, label, label, undefined,
  ]);
  expect(result.layers.filter(layer => layer.type === "symbol").map(layer => layer.layout)).toEqual([
    { "text-field": japanese }, { "text-field": japanese }, { "text-field": "{ref}" }, { "icon-image": "oneway" },
  ]);
  const changed = customizeDark({ ...style, layers: [{ id: "water", type: "line", source: "tiles" }] });
  expect(changed.layers[0]?.paint).not.toHaveProperty("fill-color");
});
