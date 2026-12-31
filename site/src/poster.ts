const base = "https://image.tmdb.org/t/p/";

export function posterPath(value: unknown): value is string {
  return typeof value === "string" && /^\/[a-zA-Z0-9_-]{1,128}\.jpg$/.test(value);
}

export function posterUrl(path: string, size: 185 | 342 = 185) {
  return base + "w" + size + path;
}

// The snapshot always carries the list URL. Never resolve untrusted paths.
export function posterSource(url: string, detail: boolean) {
  const prefix = base + "w185";
  const path = url.slice(prefix.length);
  if (url.startsWith(prefix) && posterPath(path)) return posterUrl(path, detail ? 342 : 185);
}
