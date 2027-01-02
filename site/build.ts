import { ja } from "./src/ja";
import { directory } from "./directory";
import { copyFile, mkdir } from "node:fs/promises";

const fixture = process.argv.includes("--fixture");
const pages = process.argv.includes("--pages");
const outdir = fixture ? "dist-test" : "dist";
const source = "../data/schedule.json";
const snapshot = fixture
  ? JSON.stringify((await import("./test/fixture")).fixture)
  : await Bun.file(source).text();
JSON.parse(snapshot);

await mkdir(outdir, { recursive: true });
const result = await Bun.build({
  entrypoints: ["src/app.ts"],
  outdir,
  target: "browser",
  define: { DIRECTORY: JSON.stringify(fixture ? [] : directory) },
  minify: true,
  throw: false,
});
if (!result.success) {
  for (const message of result.logs) console.error(message);
  process.exit(1);
}
// A document served directly at /butai would resolve ./ against the host root.
const template = await Bun.file("src/index.html").text();
const html = template.replace(/\{\{(\w+)\}\}/g, (_, key: keyof typeof ja) => {
  if (!Object.hasOwn(ja, key) || !ja[key].trim()) throw new Error("Missing Japanese label: " + key);
  return ja[key];
});
await Bun.write(`${outdir}/index.html`,
  pages ? html.replace('<base href="./">', '<base href="/butai/">') : html);
// Reuse the dark tokens if the early theme script is blocked.
const css = await Bun.file("src/style.css").text();
const dark = css.match(/:root\[data-theme="dark"\]\s*(\{[^}]+\})/)?.[1];
if (!dark) throw new Error("Missing dark theme tokens");
await Bun.write(`${outdir}/style.css`, css +
  `\n@media (prefers-color-scheme: dark) { :root:not([data-theme]) ${dark} }\n`);
await mkdir(`${outdir}/fonts`, { recursive: true });
for (const file of ["robots.txt", "favicon.svg", "tmdb.svg",
  "fonts/barlowcondensed.woff2", "fonts/barlowcondensed-OFL.txt"])
  await copyFile(`src/${file}`, `${outdir}/${file}`);
for (const file of ["maplibre-gl.js", "maplibre-gl.css", "LICENSE.txt"])
  await copyFile(`node_modules/maplibre-gl/dist/${file}`, `${outdir}/${file}`);
await Bun.write(`${outdir}/schedule.json`, snapshot);
console.log(`Built ${outdir}/ with ${fixture ? "synthetic data" : source}`);
