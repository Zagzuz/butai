# butai project state

Tasks 1 and 2 are complete locally on `dev`. The supervisor handles pushes
and hosted CI. Read [the collection and validation rules](RULES-AND-VALIDATION.md)
before adding a venue. **Next up is task 3**, once the supervisor supplies
the agreed draft list.

## What works now

- `butai.toml` still has just Orix Theater and 天満天神繁昌亭
  ([Hanjotei](https://www.hanjotei.jp/)). Each entry has a stable ID,
  Japanese and English names, category, city, address, fixed coordinates,
  official and schedule URLs, and coverage. Check the coordinates and
  coverage against the draft before using them on a map.
- Orix uses the current Tokyo month. Each event belongs to one
  Asia/Tokyo date and represents one showtime. Unknown times stay empty.
  Listings carry the venue ID, performers, program items (演目, or film
  and screening information), and a venue source separate from any
  promoter or ticket link.
- [Scout](scout/README.md) listens on loopback. The Hanjotei handler
  reports navigation errors but remains a stub. Successful navigation
  returns no events. Runtime hints stay in memory. There is no schedule
  persistence or display yet.

## Fetch policy

The engine fetches the schedule once before trying scrapers. HTTP uses
`butai/<version> (+https://github.com/Zagzuz/butai)` with the engine's
package version. Both browsers use that identity and render the checked
document offline. Fallback reuses it. A refused or failed fetch ends the
attempt for that venue. External scripts, images and other subresources
cannot load. Pages requiring additional requests need a separate review.

- Skip `link_only` venues and their configured origins before any request,
  including robots.txt. Exclude X and its subdomains even for partial
  venues. Accept up to five page redirects within the venue's configured
  origins. Check each target's path and query against its own robots
  policy. Reject loops, HTTPS downgrades and unrelated origins.
- Cache robots.txt by scheme, host and port for one hour in memory.
  A valid 200 response supplies rules. Empty rules, 404 and 410 mean no
  robots restrictions. Other statuses, including redirects, 401, 403,
  429 and server errors, stop collection. So do network errors, unreadable
  or oversized files and invalid applicable delays. Cache failures for
  15 minutes, then retry robots.txt on a subsequent attempt.
- All engine workers share a per-host lock and wait at least three
  seconds between request starts, including robots.txt and redirects.
  Keep the longest observed applicable `Crawl-delay` for the process,
  including fractional seconds and wildcard groups. Defer waits over
  a minute to a later run. Treat delays outside 0–86,400 seconds as
  invalid. Run a single engine instance since limits are process-local.
- Requests time out after 20 seconds. Accept up to 512 KiB of UTF-8
  robots.txt and 2 MiB of UTF-8 schedule HTML. Keep documents transient.
  The local tests use synthetic HTML and loopback servers. No live venue
  behavior, terms or current robots policies have been verified in task 2.

## MVP roadmap

1. **Done locally.** Record the rules, June review, project state and CI.
2. **Done locally.** Define venue and occurrence data, enforce responsible
   fetching and correct Hanjotei navigation and error handling.
3. **Next.** The first Kansai venues are agreed. Wait for the draft list,
   verify fixed locations, sources, coverage and terms, then start with
   plain HTML for two or three venues. Keep Orix configured for development
   now and drop it from the final venue list.
   - For the four Yoshimoto Osaka halls, open their public pages in the
     Scout browser. Never extract or reuse API keys. Review terms and
     permission first. Keep all requests subject to the engine policy.
   - List 笑亭 (Kyoto) as `partial` with a link to its X account. The
     supervisor will separately collect weekly event facts from public X
     posts in a local static data file. butai must never fetch X because
     x.com robots.txt disallows generic bots.
4. Run daily, merge the supervisor's local file and write static JSON.
5. Build one MapLibre page with free tiles, “tonight” and “this weekend”
   filters and venue source links. Show “情報が不完全な場合があります”
   for both `partial` and `link_only` venues.
6. Start with a private test for Ruslan and friends. Use `noindex` until
   public opening. Remove any venue and its listings immediately if it
   objects.
