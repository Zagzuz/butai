// Pages-only postprocessor. Nothing in the browser imports this module.
import { createHash } from "node:crypto";
import { rename } from "node:fs/promises";
import { posterPath, posterUrl } from "../src/poster";
import type { Schedule } from "../src/schedule";
import { filmFor, matchPoster, type Film } from "./film";

const day = 86_400_000;
const cacheLimit = 2 * 1024 * 1024;
const responseLimit = 512 * 1024;
const snapshotLimit = 16 * 1024 * 1024;
type Entry = { checked: number; path: string | null };
type RequestMovie = (url: URL, options: RequestInit) => Promise<Response>;

async function readCache(file: string, now: number) {
  const cache = new Map<string, Entry>();
  const source = Bun.file(file);
  if (!await source.exists() || source.size > cacheLimit) return cache;
  try {
    const data = await source.json();
    for (const [key, entry] of Object.entries(data as Record<string, Entry>)) {
      if (!/^[a-f0-9]{64}$/.test(key) || !entry || !Number.isSafeInteger(entry.checked) ||
          !(entry.path === null || posterPath(entry.path))) continue;
      const age = now - entry.checked;
      if (age >= 0 && age < (entry.path ? 180 : 14) * day)
        cache.set(key, { checked: entry.checked, path: entry.path });
    }
  } catch {
    // A damaged optional cache must not affect the schedule.
  }
  return cache;
}

async function search(film: Film, token: string, request: RequestMovie) {
  const url = new URL("https://api.themoviedb.org/3/search/movie");
  url.searchParams.set("query", film.query);
  url.searchParams.set("language", "ja-JP");
  url.searchParams.set("region", "JP");
  if (film.year) url.searchParams.set("year", String(film.year));
  const response = await request(url, {
    headers: {
      Authorization: "Bearer " + token,
      "User-Agent": "butai/0.1 (+https://github.com/Zagzuz/butai)",
    },
    redirect: "error",
    signal: AbortSignal.timeout(8000),
  });
  if (response.status !== 200 || !response.body) {
    await response.body?.cancel();
    throw new Error("Search unavailable");
  }
  const chunks: Uint8Array[] = [];
  let size = 0;
  const reader = response.body.getReader();
  for (;;) {
    const { done, value } = await reader.read();
    if (done) break;
    size += value.length;
    if (size > responseLimit) {
      await reader.cancel();
      throw new Error("Oversized search response");
    }
    chunks.push(value);
  }
  try {
    const json = new TextDecoder("utf-8", { fatal: true }).decode(Buffer.concat(chunks));
    return matchPoster(film, JSON.parse(json));
  } catch {
    // One malformed result should not starve later titles on every run.
    return undefined;
  }
}

export async function addPosters(scheduleFile: string, cacheFile: string, token: string,
    request: RequestMovie = fetch, pause = () => Bun.sleep(1000)) {
  const source = Bun.file(scheduleFile);
  if (source.size > snapshotLimit) throw new Error("Oversized schedule");
  const schedule: Schedule = await source.json();
  const now = Date.parse(schedule.generated_at);
  const cache = await readCache(cacheFile, now);
  const cinemas = new Set(schedule.venues.filter(v => v.category === "cinema").map(v => v.id));
  const deadline = performance.now() + 5 * 60_000;
  let requests = 0;
  const invalid = new Set<string>();
  let available = true;
  let matched = 0;
  let removed = false;
  if (token.trim()) {
    for (const event of schedule.events) {
      if (event.poster_url !== undefined) removed = true;
      delete event.poster_url;
      if (!cinemas.has(event.venue_id)) continue;
      const film = filmFor(event);
      if (!film) continue;
      const key = createHash("sha256").update(JSON.stringify([film.key, film.year])).digest("hex");
      let entry = cache.get(key);
      if (!entry && available && !invalid.has(key) && requests < 200 && performance.now() < deadline) {
        if (requests) await pause();
        requests++;
        try {
          const path = await search(film, token, request);
          if (path === undefined) {
            invalid.add(key);
            if (invalid.size >= 3) available = false;
            continue;
          }
          entry = { checked: now, path };
          cache.set(key, entry);
        } catch {
          // Do not log exceptions, response bodies or request options. Stop
          // after a failure (including rate limits) but keep applying hits.
          available = false;
          console.warn("TMDB search unavailable. Using cached posters only.");
        }
      }
      if (entry?.path) {
        event.poster_url = posterUrl(entry.path);
        matched++;
      }
    }
    if (invalid.size) console.warn("Skipped malformed TMDB results.");
    if (matched || removed) {
      const output = JSON.stringify(schedule) + "\n";
      if (Buffer.byteLength(output) <= snapshotLimit) {
        await Bun.write(scheduleFile + ".tmp", output);
        await rename(scheduleFile + ".tmp", scheduleFile);
      } else {
        matched = 0;
        console.warn("Poster URLs would exceed the snapshot limit. Keeping the export.");
      }
    }
  }
  // Publish only checked fields, never API payloads or raw search titles.
  // Even 7,000 maximum-length entries fit below the 2 MiB restore limit.
  const entries = [...cache].sort((a, b) => b[1].checked - a[1].checked);
  await Bun.write(cacheFile, JSON.stringify(Object.fromEntries(entries.slice(0, 7000))));
  return { requests, matched };
}

if (import.meta.main) {
  const { requests, matched } = await addPosters("data/schedule.json", process.argv[2]!,
    process.env.TMDB_API_TOKEN ?? "");
  console.log("TMDB searches: %d, screenings with posters: %d", requests, matched);
}
