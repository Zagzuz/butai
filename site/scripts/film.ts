import { posterPath } from "../src/poster";
import type { Show } from "../src/schedule";

// Check the full listing before removing tags: a tag can describe a whole programme.
const programme = /特集|作品集|日替|映画祭|フェスティバル|上映会|併映|同時上映|連続上映|短編集|プログラム|オムニバス/;
const talk = /談義|大学|トーク|講演|講座|講義|対談|座談|舞台挨拶|シンポジウム|\b(?:talk|lecture|festival|double feature|q&a)\b/i;
const multiple = /[二三四五六七八九十2-9]\s*(?:本|作品)|本立|[+/|]|』.*『|」.*「|\s&\s/;
const tags = /【[^】]*】|〈[^〉]*〉|<[^>]*>/g;
const edition = /(?:4K(?:\s*デジタル)?(?:\s*(?:リマスター|レストア|完全))?版?|デジタル(?:リマスター|レストア)?版?|(?:日本語)?(?:字幕|吹替|吹き替え)版|劇場版)$/i;
const yearTag = /[(【〈<]\s*((?:18|19|20)\d\d)(?:年(?:製作|制作|公開|版)?)?\s*[)】〉>]|((?:18|19|20)\d\d)年(?:製作|制作|公開|版)/g;
const yearOnly = /^(?:18|19|20)\d\d(?:年(?:製作|制作|公開|版)?)?$/;

function clean(title: string) {
  let text = title.normalize("NFKC").replace(tags, " ").replace(/\s+/g, " ").trim();
  // Ordinary parentheses can be part of the title. Only remove known editions.
  for (;;) {
    const part = text.match(/\(([^()]*)\)$/)?.[1];
    if (part !== undefined && part.trim().replace(edition, "") === "")
      text = text.slice(0, -part.length - 2).trimEnd();
    else if (edition.test(text)) text = text.replace(edition, "").trimEnd();
    else break;
  }
  return text;
}

function normalized(title: string) {
  return clean(title).toLowerCase().replace(/[\s\p{P}]/gu, "");
}

export interface Film {
  query: string;
  key: string;
  year?: number;
}

export function filmFor(show: Pick<Show, "title" | "program">): Film | undefined {
  if (show.title.length > 512) return;
  const title = show.title.normalize("NFKC").trim();
  if (programme.test(title) || talk.test(title) || multiple.test(title)) return;
  // Never infer a release year from the date of a screening or a numeric title.
  const years = new Set<number>();
  const stripped = title.replace(yearTag, (_, bracket, suffix) => {
    years.add(Number(bracket ?? suffix));
    return " ";
  });
  for (const item of show.program) {
    const value = item.normalize("NFKC").trim();
    if (!value || value === title) continue;
    if (!yearOnly.test(value)) return;
    years.add(Number(value.slice(0, 4)));
  }
  const query = clean(stripped);
  const key = normalized(query);
  if (!key || years.size > 1 || query.length > 256) return;
  return { query, key, year: [...years][0] };
}

// Only a complete result set can establish uniqueness. Null is a cacheable
// miss. Invalid responses throw so the next run can retry.
export function matchPoster(film: Film, response: unknown): string | null {
  if (!response || typeof response !== "object" || !("results" in response) ||
      !Array.isArray(response.results) || !("page" in response) || response.page !== 1 ||
      !("total_pages" in response) || !Number.isSafeInteger(response.total_pages) ||
      !("total_results" in response) || !Number.isSafeInteger(response.total_results))
    throw new Error("Invalid search response");
  if (Number(response.total_pages) > 1 && Number(response.total_results) > response.results.length) return null;
  if (response.results.length !== response.total_results ||
      !(response.total_pages === 1 || (response.total_pages === 0 && !response.results.length)))
    throw new Error("Incomplete search results");
  const matches: (string | null)[] = [];
  for (const movie of response.results) {
    if (typeof movie?.title !== "string" || typeof movie.original_title !== "string" ||
        movie.title.length > 1024 || movie.original_title.length > 1024 ||
        !(movie.poster_path === null || posterPath(movie.poster_path)))
      throw new Error("Invalid movie");
    if (![movie.title, movie.original_title].some(title => normalized(title) === film.key)) continue;
    if (film.year) {
      const date = movie.release_date;
      if (!date) return null;
      if (typeof date !== "string" || !/^\d{4}-\d{2}-\d{2}$/.test(date) ||
          new Date(date).toISOString().slice(0, 10) !== date) throw new Error("Invalid release date");
      if (Math.abs(Number(date.slice(0, 4)) - film.year) > 1) continue;
    }
    matches.push(movie.poster_path);
  }
  // A namesake without artwork still makes the match ambiguous.
  return matches.length === 1 ? matches[0]! : null;
}
