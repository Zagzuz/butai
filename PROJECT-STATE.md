# butai project state

Tasks 1–5 are complete locally on `dev`. The supervisor handles pushes
and hosted CI. Read [the collection and validation rules](RULES-AND-VALIDATION.md)
before adding a venue. **Next up is task 6**, a private test.

## What works now

- `butai.toml` lists 19 venues (four yose, four comedy halls and eleven
  cinemas). The 18 agreed draft locations retain the supplied coordinates.
  Orix is out of the catalog. Its offline renderer and tests remain.
- Each event belongs to one Asia/Tokyo date and represents one showtime.
  Unknown times stay empty.
  Listings carry the venue ID, performers, program items (演目, or film
  and screening information), and a venue source separate from any
  promoter or ticket link.
- The engine defaults to a 24-hour interval. Only enabled browser parsers
  start Chromium. The three active parsers read the checked HTML directly
  and never navigate or fall back to
  [Scout](scout/README.md). Its loopback Hanjotei handler is still a stub.
  Runtime hints stay in memory. The static site reads the exported snapshot.

## Static map

After the daily export, run these commands from the root. Rebuilding or
previewing the site does not require another export.

```sh
cd site
bun install --frozen-lockfile
bun run build
python -m http.server 8000 --bind 127.0.0.1 --directory dist
```

Open [the local preview](http://127.0.0.1:8000/). The last command is an
optional loopback preview with Python 3. Use HTTP so the browser can load
`schedule.json`. The ignored `site/dist/` folder includes the snapshot,
HTML, styles, JavaScript, MapLibre GL JS and its license. Keep `noindex`
until public opening. It does not restrict access.

- The map loads [GSI pale tiles](https://maps.gsi.go.jp/development/ichiran.html)
  live with linked attribution. No key is needed. The site makes no requests
  for venue pages. Source links open only on user action.
- Select a numbered pin to choose among nearby venues. Both 森ノ宮 halls
  and both 十三 cinemas remain individually selectable even at the same
  coordinates. 会場一覧 works without WebGL or tiles.
- Categories filter venues and events together. Date filters affect events
  only so venues without listings stay reachable. All times use Asia/Tokyo.
  すべての予定 shows upcoming starts including the current minute. 今夜 starts
  at 18:00 today. 今週末 covers the rest of this week's Saturday and Sunday.
  Unknown start times remain visible except under 今夜.
- The header shows the export time. Stale listings show a warning with
  the last successful collection time if known. Check 出典 before visiting.
  Partial and link-only venues carry the incomplete information notice.
- The 2026-12-31 local review used one export with 19 venues and 384
  listings including two manual 笑亭 shows. All three active scrapes succeeded.
  CI uses the separate synthetic build and intercepts map tiles and site
  requests in Chrome. See [validation](RULES-AND-VALIDATION.md).

## Daily export

From the root run `cargo run -p engine -- export` once a day. It reads
`butai.toml`, collects once and exits. The default destination is the
ignored `data/schedule.json`. Pass `export --output PATH` to change it.
Reuse that file between runs. Without a subcommand the engine still runs
its in-memory loop at the configured interval.

- JSON contains `generated_at` (UTC), `venues` in catalog order and
  `events`. Venue records include coordinates, coverage, official and
  schedule links, `source_url`, `status` and nullable `last_success_at`.
  A successful collection uses the final checked URL and this export's
  timestamp, even for a confirmed empty list.
- Only today and later in Asia/Tokyo survive. Events sort by date, time
  (null if unknown), venue ID and title. The first occurrence of each
  such key wins. Different showtimes stay separate.
- `fresh` replaces the previous schedule. Parse and temporary network
  failures, including unavailable robots rules, produce `stale` with
  the last successful timestamp and remaining events for the same venue
  ID and configured URLs. A first failure has no events or timestamp.
  An unavailable policy still prevents fetching the schedule.
- Robots disallows, forbidden requests and HTTP 401, 403 or 451 on
  robots or schedule responses produce `blocked` and clear listings.
  Disabling collection or switching to link-only drops previous scraped
  listings (`disabled`). For an opt-out remove the venue from
  `butai.toml` and re-export immediately to drop both pin and events.
- A partial run succeeds. Inspect venue statuses. Invalid previous JSON
  or a file error fails the command. The snapshot is limited to 16 MiB,
  flushed and synced before same-directory atomic replacement, including
  on Windows.

## Manual listings

Edit [data/manual-events.json](data/manual-events.json) weekly. The
export reads this UTF-8 JSON array before making requests. Use `[]` when
there are no listings. Pass `export --manual PATH` to select another file.
The following is a **synthetic format example**. Replace the example facts
and post ID with verified ones.

```json
[
  {
    "venue_id": "waratei",
    "title": "見本の会",
    "date": "2032-01-02",
    "time": "13:30",
    "performers": ["見本亭 一郎"],
    "program": ["見本の演目"],
    "source_url": "https://x.com/yu_luo80998/status/123"
  }
]
```

- Use one object per showtime. Only `time` may be omitted or null.
  Dates use `YYYY-MM-DD` and times use 24-hour `HH:MM`, both in Tokyo.
  Keep `performers` and `program` in billing order, using `[]` if unknown.
  Each title and array item must be nonblank, on one line and no longer
  than 256 characters. Supply facts only. Do not copy post text or images.
- Use the ID from `butai.toml` and the venue's own public schedule or
  event URL. Its HTTP(S) origin must match the configured official or
  schedule URL. For 笑亭 use a public post from the supervisor-confirmed
  account `@yu_luo80998` with a numeric status ID. The exporter checks
  links locally and never requests them. Confirm the post and location
  yourself. Omit off-site 別席 events.
- Unknown or removed IDs and link-only venues are skipped with a warning.
  Missing files, files over 1 MiB, malformed JSON, extra fields or invalid
  facts for a current venue stop the export and leave the old file intact.
- Events carry `origin` (`scraped` or `manual`). The manual file replaces
  all previous manual rows on every run, even when scraping fails.
  Scraped occurrences win ties. A blocked venue suppresses both sources
  until a successful collection. A manual-only import sets status
  `manual` and `last_success_at` to the import time, which does not
  indicate when the supervisor last reviewed the post. For mixed sources
  these fields reflect the scrape.

## Active schedules

On 2026-12-31 the engine fetcher checked robots and loaded one public
schedule per active venue. All three worked with the existing UTF-8 and
redirect policy. The terms review in the supplied draft found no scraping
clause for these three. The following counts are a one-time check of the
in-memory DOM, not ongoing expectations. Tests use synthetic pages only.

- [天満天神繁昌亭](https://www.hanjotei.jp/performances/) had 60 daytime
  entries. Use the month tabs' explicit years and the 昼席 start on the
  page unless the entry gives its own start. Other tabs require additional
  requests and are outside current coverage. No verified empty marker.
- [神戸新開地・喜楽館](https://kobe-kirakukan.jp/performances/) had 86
  shows, including hidden month and session tabs. Apply the shared 昼席
  start only to noon rows. A visible no-plan message can identify an empty
  list. A hidden placeholder alone is a parse failure.
- [出町座](https://demachiza.com/schedule) had 236 screenings on 19 dates.
  Ignore business hours, reservation status and end times. Explicit days
  off can yield an empty schedule. Hours alone cannot.

For the two yearless calendars, resolve dates against the Tokyo month
from one month back through two months ahead. Missing structure or invalid
dated rows fail the parse. Performer and 演目 extraction is conservative,
especially for unlabelled lists and group acts. Each occurrence links to
the final checked venue schedule. No event details or ticket pages are fetched.

## Collection status

Collection requires `fetch_enabled = true`, a registered parser and coverage
other than `link_only`. Omitted flags default to off. Keep coverage
`partial` until completeness is established. The remaining 16 sites are disabled.

- The four Yoshimoto halls (NGK, よしもと漫才劇場, 森ノ宮よしもと漫才劇場
  and よしもとお笑い森ノ宮劇場) are disabled pending terms and permission
  review. A later Scout task will open their public pages in the browser
  under the engine's request policy. Never extract or reuse API keys.
- シネマ神戸 and パルシネマしんこうえん are link-only because their
  timetables are images. Respect Cinema Kobe's five-second delay if that
  changes. シネ・ヌーヴォ is provisionally link-only. Its site failed to
  respond during draft research and its schedule appears image-based.
- 動楽亭, プラネットプラスワン and シネ・リーブル神戸 need JS review.
  第七藝術劇場, シアターセブン, 京都シネマ, アップリンク京都 and 元町映画館
  await venue-page parsers. Recheck terms and robots before activation.
- 落語場 京都伏見・笑亭 (`waratei`) is partial and manual. Its
  [local profile](https://fushimi-kyoto.mypl.net/shop/00000374917/)
  lists 京都市伏見区西柳町546-8 and @yu_luo80998. The pin (34.92832,
  135.76003) comes from that profile's geographic metadata, within 10 m
  of the [Ekiten map link](https://www.ekiten.jp/shop_45170696/info/2312010/).
  The supervisor verified the account and supplies the weekly manual facts.

## Fetch policy

The engine fetches the schedule once before trying scrapers. HTTP uses
`butai/<version> (+https://github.com/Zagzuz/butai)` with the engine's
package version. Both browsers use that identity and render the checked
document offline. Fallback reuses it. A refused or failed fetch ends the
attempt for that venue. External scripts, images and other subresources
cannot load. Pages requiring additional requests need a separate review.

- Skip disabled venues and block `link_only` origins before any request,
  including robots.txt. Exclude X, Twitter, t.co, sboticket.net and all
  their subdomains. Accept up to five page redirects within the venue's configured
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
  The local tests use synthetic HTML and loopback servers.

## MVP roadmap

1. **Done locally.** Record the rules, June review, project state and CI.
2. **Done locally.** Define venue and occurrence data, enforce responsible
   fetching and correct Hanjotei navigation and error handling.
3. **Done locally.** Add the venues and enable three plain HTML parsers.
4. **Done locally.** Export daily static JSON with manual facts, status
   and recovery from temporary failures.
5. **Done locally.** Build the static MapLibre page with date and category
   filters, source links, coverage notices and stale warnings.
6. **Next.** Start with a private test for Ruslan and friends. Use `noindex` until
   public opening. Remove any venue and its listings immediately if it
   objects.
