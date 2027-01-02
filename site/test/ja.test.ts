import { expect, test } from "bun:test";
import { readdirSync, readFileSync } from "node:fs";
import { ja } from "../src/ja";

test("every Japanese label is defined, nonblank and used", () => {
  const src = new URL("../src/", import.meta.url);
  const used = new Set<string>();
  for (const file of readdirSync(src)) {
    if (!file.endsWith(".ts") && file !== "index.html") continue;
    const text = readFileSync(new URL(file, src), "utf8");
    const references = file === "index.html" ? /\{\{(\w+)\}\}/g : /\bja\.(\w+)/g;
    for (const match of text.matchAll(references)) used.add(match[1]!);
  }
  for (const key of used) {
    expect(Object.hasOwn(ja, key), "Missing Japanese label: " + key).toBe(true);
    expect(ja[key as keyof typeof ja].trim(), "Empty Japanese label: " + key).not.toBe("");
  }
  expect(Object.keys(ja).filter(key => !used.has(key))).toEqual([]);
});
