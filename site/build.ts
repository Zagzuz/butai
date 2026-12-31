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
  minify: true,
  throw: false,
});
if (!result.success) {
  for (const message of result.logs) console.error(message);
  process.exit(1);
}
// A document served directly at /butai would resolve ./ against the host root.
const html = await Bun.file("src/index.html").text();
await Bun.write(`${outdir}/index.html`,
  pages ? html.replace('<base href="./">', '<base href="/butai/">') : html);
for (const file of ["style.css", "robots.txt"])
  await copyFile(`src/${file}`, `${outdir}/${file}`);
for (const file of ["maplibre-gl.js", "maplibre-gl.css", "LICENSE.txt"])
  await copyFile(`node_modules/maplibre-gl/dist/${file}`, `${outdir}/${file}`);
await Bun.write(`${outdir}/schedule.json`, snapshot);
console.log(`Built ${outdir}/ with ${fixture ? "synthetic data" : source}`);
