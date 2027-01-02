# butai project state

Current as of 2027-01-02. Task 39 is local on dev. Main remains at
`50985e9` with the narrow desktop list. Daily Pages succeeded this morning.

## Dev

- The daily export now covers 心斎橋角座 (current and next JST month)
  and seven Kansai halls from one 上方落語協会 calendar (current month
  plus two). 動楽亭 uses only that calendar. 島之内寄席 is at 角座.
  繁昌亭, 喜楽館 and 角座 keep their own sources. Rechecked both hosts'
  robots and policy links on January 2. No applicable prohibition found.
- The January 2 local export added 60 events. The site now has 16 supported
  venues and 53 link-only venues including 44 from the static directory.
  Real-data checks covered all six widths in both themes. See
  `target/grokbot/task39-shots/` for the light screenshots.
- The map retains the grey pin toggle and mixed-cluster dot. AiiA 2.5
  Theater Kobe has a closing notice for April 30, 2027.
- The 14 イオンシネマ sites remain unverified after the robots refusal.
  和歌山県民文化会館 also returned a robots refusal. MOVIX堺 redirected
  to a missing page. The Alex Cinemas directory omitted 大津 and its venue
  URL returned 404. びわ湖ホール is closed for renovation until the end
  of February 2028 as planned. The existing シネ・ヌーヴォ robots request
  timed out twice.

## Main

- The private [GitHub Pages test](https://zagzuz.github.io/butai/) uses
  番組切符 in light and dark. Hosted TMDB matching works. All views share
  検索・絞り込み and preserve the unofficial label and schedule warnings.
- From 1024 px, 一覧 has one fluid ticket column beside a sticky 288 px
  filter panel that fills the height from the toolbar to 12 px above the
  viewport edge. The day strip and ‹ › navigation stay in place as filters
  scroll. Both outer margins are 50% wider than the header inset. On phones,
  the day strip stays at the top. Matching-day navigation skips gaps,
  reveals later days and respects reduced motion. At 390 px, unusually short
  days near the expansion boundary can leave the highlighted date behind the
  requested date; this predates the release.
- 午前, 昼, 夕 and 夜 split JST starts at 12:00, 17:00 and 18:00.
  `tod=morning,noon` replaces the old before-17:00 `tod=noon` range;
  レイト remains a subdivision of 夜. 地図 uses a results rail and
  タイムライン spans the width under one row of controls. 会場一覧 includes
  venues without matches. Desktop detail dialogs fit their text; posters stay
  uncropped on phones and desktops, with venue tiles as fallback. 情報 retains
  the site's trust and source information.
- Timeline edge touches clip only the pixels under the sticky venue column.
  On phones, an edge pull lazily renders the adjacent matching day and
  moves both grids together 1:1. Pulling at least 60 px changes days.
  Shorter pulls spring back. 初日 and 最終日 resist. Reduced motion swaps
  days on release without sliding. Swiping is phone-only because desktop
  has day chips and navigation arrows. Physical iOS review remains open.
- Asia/Tokyo dates and showtimes apply throughout. Shared URLs support
  `view`, `date`, `cat`, `tod` and `q`. Explicit views override saved
  preferences. 会場一覧 includes venues without matches.

## Operations

- The pre-push hook is enabled on Ruslan’s PC. It runs
  `sh scripts/check-ci.sh` for Rust, Scout, Site and the design detector.
- `butai.toml` has 25 venues and nine active schedule sources. Four Yoshimoto halls
  remain official-link pins after a robots refusal. Review permission and
  robots policy before enabling collection. 元町映画館 remains excluded
  pending linking permission. Respect terms, robots, per-host delays and
  venue source links. Use synthetic test fixtures only.
- Daily Pages runs on `main` at 19:17 UTC (04:17 JST the next day). It
  restores and validates the published snapshot, exports once to
  `data/schedule.json`, validates, builds and deploys. The site reads static
  data and never fetches venue pages. Keep `noindex` and robots disallow
  until public opening. Push and pull request workflows run CI only.
- Review the confirmed 笑亭 account’s public posts weekly. Add one
  [manual entry](data/manual-events.json) per on-site showtime with its
  post link. Omit off-site 別席 events.
- The TMDB key covers non-commercial use. Before ads, sponsorship or
  paid access, obtain a commercial agreement or disable posters.

- Task 36 adds a single Japanese label table and a Bun audit for missing,
  blank and unused keys. TypeScript rejects duplicate keys. CI and the local
  pre-push script run Playwright checks across all 72 versions with synthetic
  data. The before and after screenshots matched pixel for pixel. See
  [review tiers](RULES-AND-VALIDATION.md#versions) for manual checks.

## Next

1. Resolve the empty 出典 lines for 第七藝術劇場 and 京都シネマ.
2. Revisit the list layout later at Ruslan’s request.
3. Decide on a venue URL parameter. Other candidates include favorites,
   `.ics`, a month calendar, venue pages and GoatCounter.

## Pointers

- [Rules and validation](RULES-AND-VALIDATION.md) and [progress log](PROGRESS-LOG.md)
- [State archive](docs/state-archive.md) for the Pages runbook, fetch and
  export policies, manual listings, poster details, coverage and roadmap
- [Product](PRODUCT.md), [Scout](scout/README.md) and [Daily Pages](.github/workflows/pages.yml)
