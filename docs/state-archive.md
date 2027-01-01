# Archived project detail

This archive preserves the detailed project notes previously held in ../PROJECT-STATE.md. Snapshot-specific counts and review observations are historical; current status is summarized in ../PROJECT-STATE.md.

Local work on `dev` includes Tasks 1–19 and 21–22, with the Yoshimoto
limitation below. The supervisor handles pushes and hosted CI. Read the
[collection and validation rules](../RULES-AND-VALIDATION.md) before
adding a venue.

## What works now

- `butai.toml` lists 18 venues (four yose, four comedy halls and ten
  cinemas). The 17 remaining draft locations retain the supplied coordinates.
  Orix is out of the catalog. Its offline renderer and tests remain.
- Each event belongs to one Asia/Tokyo date and represents one showtime.
  Unknown times stay empty.
  Listings carry the venue ID, performers, program items (演目, or film
  and screening information), and a venue source separate from any
  promoter or ticket link.
- The engine defaults to a 24-hour interval. Only enabled browser parsers
  start Chromium. The seven active parsers read the checked HTML directly
  and never navigate or fall back to
  [Scout](../scout/README.md). Scout has a separate controlled browser
  path for the four Yoshimoto halls. Those halls are disabled after a
  robots refusal. Hanjotei uses HTTP for all four tabs. Its unused
  loopback handler is still a stub.
  Runtime hints stay in memory. The static site reads the exported snapshot.

## GitHub Pages private test

Ruslan chose [GitHub Pages](https://zagzuz.github.io/butai/) for the
test with friends. Daily Pages run 52940068968 deployed successfully, but
the first TMDB search failed. Hosted poster matching was unverified at the time of this snapshot; hosted TMDB matching now works (see current state). After
promotion to the default branch `main`, the supervisor selects
**GitHub Actions** as the [publishing source](https://docs.github.com/en/pages/getting-started-with-github-pages/configuring-a-publishing-source-for-your-github-pages-site)
in **Settings → Pages → Build and deployment**. Restrict deployments
in the `github-pages` environment to `main` as an additional safeguard.

[Daily Pages](../.github/workflows/pages.yml) runs at **19:17 UTC daily**
(**04:17 JST the next day**, cron `17 19 * * *`). For a [manual run](https://docs.github.com/en/actions/how-tos/manage-workflow-runs/manually-run-a-workflow),
open **Actions → Daily Pages → Run workflow**, select `main` and click
**Run workflow**, or run `gh workflow run pages.yml --ref main` from
the checkout. Both paths perform a live collection. Skip local exports
while Actions is in charge. Both jobs skip every ref except `main`,
including a dispatch on `dev`. Pushes and pull requests only run CI.

1. Only one run on `main` proceeds at a time, from restoring data to
   deploying the site. The build job downloads the
   [published schedule](https://zagzuz.github.io/butai/schedule.json) into a
   temporary file. HTTP 404 starts a run without history and logs a
   notice. Investigate that notice if the site has already launched.
   Any other non-200 status, transfer error or invalid file stops the run.
2. The offline `cargo run -p engine -- check-snapshot PATH` command
   checks the 16 MiB limit, schema, venue list and event references.
   Only a valid download seeds the ignored `data/schedule.json`. The
   usual engine export runs once with its existing fetch policy and
   butai User-Agent. Temporary failures retain eligible future listings
   as `stale`. Refusals clear them. The four Yoshimoto halls stay as
   pins with official links and fetching disabled.
3. Pages restores the optional published `poster-cache.json` alongside
   schedule history. After the export replaces the old file, the
   [poster step](../site/scripts/posters.ts) adds cinema poster URLs before
   the final snapshot check. Only that step receives `TMDB_API_TOKEN`.
   With an empty secret it skips matching. See [film posters](#film-posters).
4. Publication stops if the export fails or the output file is missing,
   unchanged or invalid. The schedule needs at least one venue and can
   have zero events.
   The job runs `bun run build --pages` in `site/`. Its `/butai/` base
   works at both `/butai` and `/butai/`. It copies the refreshed poster
   cache into `dist/` and checks the copied schedule,
   crawler file and base path before uploading `site/dist/`.
   Only the deploy job has Pages write and OIDC permissions. If a check
   fails, the previous site stays live.

Keep `noindex` and the all-crawlers disallow rule in `/butai/robots.txt`
until public opening. Anyone with the URL may still have access.
[Crawlers consult the host root](https://www.rfc-editor.org/rfc/rfc9309.html#section-2.3).
To exclude this project there, the host owner would need to disallow
`/butai/` in `https://zagzuz.github.io/robots.txt`.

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

The site uses Japanese system fonts and Asia/Tokyo time. Below
900px, the bottom bar switches between 一覧, タイムライン and 地図.
一覧 opens first on a new visit. Desktop shows the list and map together
except when the timeline fills the width.

- **一覧** groups upcoming starts by date and by 午前, 昼, 夜 and レイト.
  Rows and show details use inline SVG venue characters or a matched
  cinema poster. Corner badges on venue tiles
  follow the 昼 / 夕 / 夜 filters and appear only for confirmed starts.
  公開日 and 時刻未定 come last each day. The first seven dates appear
  together. 残りの日程を表示 reveals the rest. Open a row for the same
  details as on the timeline, or a venue name for that venue's schedule.
  情報 contains the export time, incomplete-data explanation and correction
  link. Stale events retain a warning and the last successful collection
  time if known. Check 出典 before visiting.
- **タイムライン** shows one day, including earlier starts today in muted
  text. Switch dates using the strip or start a new touch swipe while
  already at a grid edge. Swipe left at the right edge for the next listed
  day or right at the left edge for the previous one. A pull of at least
  60 px changes the day on release, skipping dates without matching shows.
  The strip and URL follow the date. The next day opens at the start and
  the previous day at the end. At the limits, 初日 or 最終日 appears
  during the pull and the date stays put.
  The current time line moves every minute. Each timed block spans one
  hour for layout only. The data supplies no end times. Close starts
  stack in separate lanes. Untimed entries
  appear under their venue. Tap a block for the full title, billing,
  notices and source. Link-only rows lead to official schedules.
- **地図** uses keyless maps with linked attribution in both themes.
  The site never requests venue pages automatically. Numbered clusters
  open a venue chooser, including for both 森ノ宮 halls and both 十三
  cinemas at shared coordinates. 会場一覧 works without WebGL or tiles.

The site follows the device theme by default. The header moon or sun
switches to a saved theme. In 情報 → 表示テーマ, ライト and ダーク save
`light` and `dark` under `butai-theme` in local storage. 端末に合わせる
removes that key and resumes following device changes. Open tabs follow
saved changes. If storage is blocked, the choice lasts for the current page.

Light mode uses [GSI pale tiles](https://maps.gsi.go.jp/development/ichiran.html)
with reduced saturation. Dark mode loads the [OpenFreeMap dark style](https://tiles.openfreemap.org/styles/dark)
on demand and keeps it in memory. Labels use local fonts and prefer Japanese
place and water names. The map displays the provider's linked credits for
OpenFreeMap, OpenMapTiles and OpenStreetMap. If the style or source fails,
only the GSI canvas is darkened and the credit changes to
[地理院タイル（淡色地図）を加工して作成](https://maps.gsi.go.jp/development/ichiran.html).
Changing styles keeps the same map, camera, markers and venue selection.

Date choices include all upcoming starts, today, tomorrow, 今夜 (today
from 18:00), 今週末 (the remaining Saturday and Sunday this week) and a
specific date. The current minute counts. The independent time chips
select 昼 before 17:00, 夕 from 17:00 through 17:59 and 夜 from 18:00.
Hover, focus or hold a chip to see its range. Selecting several includes
any matching range. 今夜 and the time chips exclude unknown times.
Search compares titles, performers and programme items after NFKC
normalization, lowercasing and removing whitespace. All other filters
combine by intersection.

Categories apply to listings, pins and the directory. Date, time and
search narrow the map to venues with matching starts. The directory
keeps venues without listings reachable. Share the query parameters
`view`, `date`, `cat`, `tod` and `q` under the same site path. An explicit
view takes precedence over the saved `butai-view`. Back restores the
previous view. Filter edits replace the current history entry.

The local Chrome review of the 2026-12-31 14:26 Tokyo snapshot covered
18 venues and 705 events across 64 days. The timeline rendered 667
timed blocks without collisions and 38 untimed entries. All four blocked
Yoshimoto halls retained official links. The synthetic Chrome smoke test
checks pin clearance, mobile navigation, time hints, timeline stacking,
dialogs, URL state, source safety, theme persistence and map failures.
The local review covered both themes at 1440×900, 390×844 and 320×568,
including a selected Osaka venue across theme changes and a simulated
OpenFreeMap outage. See [validation](../RULES-AND-VALIDATION.md).

## Film posters

The poster step trims whitespace, removes matching quotes and strips a
leading Bearer prefix from `TMDB_API_TOKEN`. It sends a 32-character hex
key as the v3 `api_key` parameter and other nonempty values as bearer tokens.
The log shows format flags and, on failure, the HTTP status or a known
error identifier. Redirects stop the search without forwarding credentials.

The Pages postprocessor searches TMDB movies in Japanese for Japan. It
skips talks, festival blocks and possible multi-film listings. Only a
unique normalized title or original title on a complete results page
qualifies. Explicit film years allow one year either way for differences
in release dates. Screening dates never supply a year. A namesake without
artwork still counts toward ambiguity. Display titles stay unchanged.

The public cache contains only hashed title/year keys, timestamps and
validated JPG paths or null. Hits last 180 days and misses 14 days.
Missing or damaged cache data is dispensable. Searches run serially with
a one-second pause, an eight-second timeout per search and a budget of
200 searches or five minutes. HTTP or network errors stop new searches.
Malformed responses are skipped, with searches stopping after three.
Failures are retried on a later run. Cached matches still apply.

The browser loads posters directly from `image.tmdb.org` without a
referrer. The list uses w185 and the dialog uses w342. Posters leave
the artwork uncovered and show the time separately. An image error
restores the venue tile and its usual badge. 情報 includes both notices
and the unmodified [TMDB Alt short (blue) logo](https://www.themoviedb.org/assets/v4/logos/v2/blue_short-8e7b30f73a4020692ccca9c88bafe5dcb6f8a62a4c6bc55cd9ba82bb2cd95f6c.svg).
See the [non-commercial terms](../RULES-AND-VALIDATION.md#tmdb-film-poster-licensing).

## Daily export

For a standalone run without Actions, use `cargo run -p engine -- export`
from the root once a day. It reads `butai.toml`, collects once and exits.
The default destination is the ignored `data/schedule.json`.
Pass `export --output PATH` to change it.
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

Edit [data/manual-events.json](../data/manual-events.json) weekly. The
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

The 2026-12-31 14:26 Tokyo export had 18 venues and 705 listings,
including two manual events. The engine checked robots for all seven
active venues. The supplied venue review found no scraping clause for
these seven. The counts below describe this export. All parsers read
checked responses without following links. Tests use synthetic inputs only.

- [天満天神繁昌亭](https://www.hanjotei.jp/performances/) has `full`
  coverage of the public schedule. All 143 listings had titles and
  start times. The four tabs supplied 22 朝席 (`morning`), 60 昼席
  (`day`), 60 夜席 (`night`) and one 深夜 (`itsuya`). The initial HTML
  gives the daytime month tabs' years and the shared 昼席 start unless
  a row specifies its own. Each other tab gives full dates, checked
  against its month, day and slot. Only the JSON string
  `"まだ記事はありません"` confirms an empty extra tab. There is no
  verified empty marker for the HTML. All listings link to the public
  schedule. Billing can be incomplete even with full showtime coverage.
- [神戸新開地・喜楽館](https://kobe-kirakukan.jp/performances/) had 86
  shows, including hidden month and session tabs. Apply the shared 昼席
  start only to noon rows. A visible no-plan message can identify an empty
  list. A hidden placeholder alone is a parse failure.
- [出町座](https://demachiza.com/schedule) had 236 screenings on 19 dates.
  Ignore business hours, reservation status and end times. Explicit days
  off can yield an empty schedule. Hours alone cannot.
- [第七藝術劇場](https://www.nanagei.com/) had 18 entries on ten dates.
  Read 上映予定 only. Keep opening dates and individually named dates,
  with no time. Exclude streams, publicity and dates for シアターセブン.
- [シアターセブン](https://www.theater-seven.com/itiran.html) had 26 entries
  on 17 dates. Six had an explicit 開演 time. The other 20 had no confirmed
  start. Ignore archive links and use publication timers only to filter
  hidden cards. 開場 tells visitors when the doors open.
- [京都シネマ](https://www.kyotocinema.jp/) had 28 starts on two dates.
  Pair each day tab with its panel in order, including blank panels.
  A mismatch or an entirely blank schedule fails the parse.
- [アップリンク京都](https://kyoto.uplink.co.jp/schedule) had 166 starts on
  seven dates. Use the day container's full date and each film's screening
  slots. Exclude end times, ticket controls and sale notices.

At 喜楽館, 出町座 and 京都シネマ, resolve yearless dates from one month
before the current Tokyo month through two months after it. For the
十三 opening lists, extend that window to six months ahead. Record
only the opening date of a run (`opening_date_only: true`, shown as 公開日).
Individual dates and events without a confirmed start show 時刻未定 in
the list. Older snapshots without the flag also use this label until refreshed.
No confirmed empty marker was found for the four newly enabled venues.
Missing schedule structure or malformed rows fail the parse. Performer
and 演目 extraction is conservative, especially for unlabelled lists and
group acts. Each occurrence links to the final checked venue schedule.
No event details or ticket pages are fetched.

## Collection status

Collection requires `fetch_enabled = true`, a registered parser and coverage
other than `link_only`. Omitted flags default to off. Keep coverage
`partial` until completeness is established. Automatic fetching is off for 11 venues.

- なんばグランド花月, よしもと漫才劇場, 森ノ宮よしもと漫才劇場 and
  よしもとお笑い森ノ宮劇場 remain pins with official links. Keep
  `fetch_enabled = false` for all four. See the browser review below.
- シネマ神戸 and パルシネマしんこうえん are link-only because their
  timetables are images. Respect Cinema Kobe's five-second delay if that
  changes. シネ・ヌーヴォ is provisionally link-only. Its site failed to
  respond during draft research and its schedule appears image-based.
- 動楽亭, プラネットプラスワン and シネ・リーブル神戸 need JS review.
- 元町映画館 was removed from the catalog pending permission. Its site
  policy requires an advance application before linking. Keep its pin
  and links out of the export and map. Fetching remains off. The offline
  parser and synthetic tests remain for possible restoration.
- 落語場 京都伏見・笑亭 (`waratei`) is partial and manual. Its
  [local profile](https://fushimi-kyoto.mypl.net/shop/00000374917/)
  lists 京都市伏見区西柳町546-8 and @yu_luo80998. The pin (34.92832,
  135.76003) comes from that profile's geographic metadata, within 10 m
  of the [Ekiten map link](https://www.ekiten.jp/shop_45170696/info/2312010/).
  The supervisor verified the account and supplies the weekly manual facts.

## Yoshimoto browser review

The supplied terms review identified ticket and attendance terms and
recommended asking permission. No permission was obtained or requested.
The 2026-12-31 export temporarily enabled the four halls. Each hall's
robots.txt allowed the public schedule. The engine fetched each schedule
once. Scout opened each checked document in Chromium and loaded one
stylesheet and six scripts per hall. Each page then initiated a request to
`feed-api.yoshimoto.co.jp`. **That host returned HTTP 403 for robots.txt.**
The engine shared the refusal across all four workers. No preflight or
data request went to the feed. The snapshot records `fetch_enabled = true`
and `status = "blocked"` for those attempts. The catalog now disables
all four to prevent further requests.

Keep the pins and links. Reconsider only after a policy or permission
review and a robots policy that allows collection. The populated schedule
markup could not be inspected. The reader for visible titles, dates and
開演 times has synthetic coverage only. Verify it on a permitted public
render before enabling regular collection. A blank calendar cannot
confirm an empty month. Never extract credentials or call the feed directly.

## Fetch policy

The engine fetches the initial schedule once before trying scrapers. HTTP uses
`butai/<version> (+https://github.com/Zagzuz/butai)` with the engine's
package version. Both browsers use that identity. Orix and the Hanjotei
stub still render offline. Fallback reuses the checked document. A refused
or failed fetch ends the attempt for that venue.

- After a valid Hanjotei schedule GET, the same Fetcher sends three
  same-origin form POSTs to `/wp/wp-admin/admin-ajax.php`. Each sends
  `action=child_search` and three `array[]` fields for empty year, empty
  month and the tab slug. Check the exact path against cached robots
  rules before each POST. Share the GET's host limiter, timeout and
  2 MiB UTF-8 limit. Reject redirects on the GET and POSTs. A refusal
  blocks the venue. A temporary error or malformed tab makes the
  entire attempt fail, preserving eligible previous listings as stale.
- The [controlled Scout path](../scout/README.md) accepts only the four
  configured Yoshimoto schedules over loopback. When enabled, repeat
  exports using the same snapshot reuse that Tokyo day's attempt,
  including failures. The long-running loop tracks the day in memory.
  Use one engine and the same output file. Separate output files and
  restarts of the in-memory loop do not share attempt history.
- All browser resource requests start paused. Scout admits at most seven
  distinct same-origin static assets and a single browser-initiated
  preflight and GET to the shared dependency. The engine checks each
  path and query against robots and holds the host lock through response
  status. The cooldown also covers RPC latency. Browser document and
  resource redirects are rejected. There is no fallback on this path.
- Skip disabled venues and block `link_only` origins before any request,
  including robots.txt. Exclude X, Twitter, t.co, sboticket.net and all
  their subdomains. The ordinary fetcher allows up to five page redirects
  within the venue's configured origins. Check each target's path and
  query against its own robots policy. Reject loops, HTTPS downgrades
  and unrelated origins.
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
- Engine requests and browser response headers time out after 20 seconds.
  Scout limits rendering to 120 seconds. Accept up to 512 KiB of UTF-8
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
6. **Done locally.** Add five plain cinema parsers, enable four and
   improve map marker spacing on desktop and mobile.
7. **Done locally.** Add controlled browser rendering, retain four
   Yoshimoto pins after a robots refusal, distinguish cinema openings
   and remove 元町映画館 pending linking permission.
8. **Done locally.** Prepare daily export and Pages deployment for
   Ruslan and friends. The supervisor will launch and verify the test.
   Remove any venue and its listings immediately if it objects.
9. **Done locally.** Collect all four public Hanjotei tabs through
   the shared HTTP Fetcher and verify a complete export.
10. **Done locally.** Redesign the light programme, add the daily
    timeline and full-screen mobile map, and share filters and search
    across views.
11. **Done locally.** Add the night theme, device and saved theme
    controls, and a dark vector map with a filtered GSI fallback.
12. **Done locally.** Improve time-range hints and mobile timeline labels.
13. **Done locally.** Simplify filters and listings, show one update time
    per view, clip timeline fragments at the venue column and ship a
    project-relative favicon. Keep the hour grid and the desktop map divider.
14. **Done locally.** Add the 18 venue monograms and time badges in both themes.
15. **Done locally.** Center each monogram using its painted pixels, with
    centered SVG anchors as the fallback.
16. **Done locally.** Add optional TMDB cinema posters and attribution.
    Both the snapshot check and site restrict `poster_url` to canonical
    TMDB list URLs.
17. **Done locally.** Normalize TMDB credentials and diagnose search failures.
    The first run recorded no status or network error code, so its exact
    cause remains unknown.
18. **Done locally.** Move mobile search and filters into a sheet to leave
    more room for the list and timeline.
19. **Done locally.** Keep the incomplete-data notice and update time
    visible on phones.
20. **Concepts only.** Four theme concepts exist only on the local
    `themes` branch. None has been chosen or implemented.
21. **Done locally.** Add timeline edge swipes and day-limit hints while
    keeping the date strip available to mouse and keyboard users.
22. **Reviewed locally.** Chrome 159 touch emulation replayed a move from
    the previous gesture, even on a plain scroller. This cancelled both
    the return swipe and the final-day hint in review. With clean input,
    immediate reversals and both limit hints worked on the local snapshot
    at 390 and 320 px in both themes. The smoke suite now covers these
    cases. Site behavior is unchanged. Physical iOS testing remains open.
