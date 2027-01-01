# butai project state

Current as of 2027-01-02. `main` is at `998d624`. Task 30 is on `dev`.

## Main

- The private [GitHub Pages test](https://zagzuz.github.io/butai/) uses
  番組切符 in light and dark. Hosted TMDB matching works. All views share
  検索・絞り込み and preserve the unofficial label and schedule warnings.
- From 1024 px, 一覧 centers tickets in one column and switches to two at
  1280 px. 地図 uses a results rail. タイムライン spans the width under one
  row of controls. Detail posters fit the viewport without cropping on
  phones and desktops, with venue tiles as fallback.
- Timeline edge touches clip only the pixels under the sticky venue column.
  On phones, an edge pull lazily renders the adjacent matching day and
  moves both grids together 1:1. Pulling at least 60 px changes days.
  Shorter pulls spring back. 初日 and 最終日 resist. Reduced motion swaps
  days on release without sliding. Swiping is phone-only because desktop
  has day chips and navigation arrows. Physical iOS review remains open.
- Asia/Tokyo dates and showtimes apply throughout. Shared URLs support
  `view`, `date`, `cat`, `tod` and `q`. Explicit views override saved
  preferences. 会場一覧 includes venues without matches.

## On dev

- `e24b058` splits JST starts into 午前 before 12:00, 昼 12:00–16:59,
  夕 17:00–17:59 and 夜 18:00 onward. `tod=morning` joins `noon`, `evening`
  and `night`. Old `tod=noon` links now select 昼 only. Use
  `tod=morning,noon` for the former before-17:00 range. レイト remains
  a subdivision of 夜 in the list.
- `a26d44c` pins matching dates above 一覧. 前日 and 翌日 skip gaps.
  Scrolling centers the current chip. Jumps can reveal days beyond the
  first seven and respect reduced motion. From 1024 px, 一覧 uses a
  full-width two-column layout. With `184aca2` the strip is 40 px on phones and
  44 px on desktop. All date and arrow targets are at least 44 px.
- `44e7863` and `d5ed3a5` fit the desktop detail popup to its text for
  posters and venue tiles. 出典を見る has its own row below the venue.
  Posters remain uncropped on both layouts. Chrome checks the widest
  rendered text and 閉じる against the padding edge. On Ubuntu the date
  and time can be wider than the incomplete-data notice.

## Operations

- `butai.toml` has 18 venues and seven active parsers. Four Yoshimoto halls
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

## Next

1. Resolve the empty 出典 lines for 第七藝術劇場 and 京都シネマ.
2. Decide on a venue URL parameter. Other candidates include favorites,
   `.ics`, a month calendar, venue pages and GoatCounter.

## Pointers

- [Rules and validation](RULES-AND-VALIDATION.md) and [progress log](PROGRESS-LOG.md)
- [State archive](docs/state-archive.md) for the Pages runbook, fetch and
  export policies, manual listings, poster details, coverage and roadmap
- [Product](PRODUCT.md), [Scout](scout/README.md) and [Daily Pages](.github/workflows/pages.yml)
