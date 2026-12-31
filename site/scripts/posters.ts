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

function credentials(raw: string) {
  // Quotes can wrap either the whole header value or just the credential.
  const unquote = (text: string) => text.replace(/^(["'])([\s\S]*)\1$/, "$2").trim();
  const trimmed = raw.trim();
  const header = unquote(trimmed);
  const bare = header.replace(/^Bearer(?:\s+|$)/i, "");
  const value = unquote(bare);
  const apiKey = /^[a-f0-9]{32}$/i.test(value);
  const jwt = /^[^.]+\.[^.]+\.[^.]+$/.test(value);
  const summary = `surrounding whitespace=${raw !== trimmed}, quotes=${trimmed !== header || bare !== value}, ` +
    `Bearer prefix=${header !== bare}, JWT-like=${jwt}, 32-hex key=${apiKey}`;
  return { value, apiKey, summary };
}

// Fetch errors can include the full request URL. Only emit known identifiers,
// never arbitrary exception fields (even name and code can contain user data).
const errorNames = new Set(["Error", "TypeError", "AbortError", "TimeoutError", "NetworkError"]);
const errorCodes = new Set([
  "ConnectionRefused", "ConnectionClosed", "ConnectionReset", "FailedToOpenSocket",
  "UnableToConnect", "UnexpectedRedirect", "TimeoutError", "DNSLookupFailed",
  "ECONNREFUSED", "ECONNRESET", "ETIMEDOUT", "EAI_AGAIN", "ENOTFOUND", "ENETUNREACH",
  "EHOSTUNREACH", "EPIPE", "ERR_INVALID_CHAR", "ERR_TLS_CERT_ALTNAME_INVALID",
  "CERT_HAS_EXPIRED", "UNABLE_TO_VERIFY_LEAF_SIGNATURE", "UNABLE_TO_GET_ISSUER_CERT_LOCALLY",
]);

function networkFailure(error: unknown) {
  const label = error instanceof Error ? error.name : "Error";
  const name = errorNames.has(label) ? label : "Error";
  for (const source of [error, error instanceof Error ? error.cause : undefined]) {
    if (!source || typeof source !== "object" || !("code" in source)) continue;
    const code = source.code;
    if (typeof code === "string" && errorCodes.has(code)) return name + " " + code;
  }
  return name;
}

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

async function search(film: Film, auth: ReturnType<typeof credentials>, request: RequestMovie) {
  const url = new URL("https://api.themoviedb.org/3/search/movie");
  url.searchParams.set("query", film.query);
  url.searchParams.set("language", "ja-JP");
  url.searchParams.set("region", "JP");
  if (film.year) url.searchParams.set("year", String(film.year));
  const headers: Record<string, string> = { "User-Agent": "butai/0.1 (+https://github.com/Zagzuz/butai)" };
  if (auth.apiKey) url.searchParams.set("api_key", auth.value);
  else headers.Authorization = "Bearer " + auth.value;
  const response = await request(url, {
    headers,
    redirect: "manual", // Report the 3xx status without following the redirect.
    signal: AbortSignal.timeout(8000),
  });
  if (response.status !== 200 || !response.body) {
    await response.body?.cancel().catch(() => {});
    return { failure: response.status === 200 ? "HTTP 200 without a body" : `HTTP ${response.status}` };
  }
  const chunks: Uint8Array[] = [];
  let size = 0;
  const reader = response.body.getReader();
  for (;;) {
    const { done, value } = await reader.read();
    if (done) break;
    size += value.length;
    if (size > responseLimit) {
      await reader.cancel().catch(() => {});
      return { failure: "HTTP 200 oversized response" };
    }
    chunks.push(value);
  }
  try {
    const json = new TextDecoder("utf-8", { fatal: true }).decode(Buffer.concat(chunks));
    const path = matchPoster(film, JSON.parse(json));
    // A reflected hex key could otherwise pass the JPG filename check.
    return { path: path?.includes(auth.value) ? undefined : path };
  } catch {
    // One malformed result should not starve later titles on every run.
    return { path: undefined };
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
  const auth = credentials(token);
  if (token) console.log("TMDB credential format: " + auth.summary);
  if (auth.value) {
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
        const result = await search(film, auth, request).catch(error => ({ failure: networkFailure(error) }));
        if ("failure" in result) {
          available = false;
          console.warn(`TMDB search unavailable (${result.failure}). Using cached posters only.`);
          continue;
        }
        if (result.path === undefined) {
          invalid.add(key);
          if (invalid.size >= 3) available = false;
          continue;
        }
        entry = { checked: now, path: result.path };
        cache.set(key, entry);
      }
      if (entry?.path) {
        event.poster_url = posterUrl(entry.path);
        matched++;
      }
    }
    if (invalid.size) console.warn("Skipped malformed TMDB results (HTTP 200).");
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
