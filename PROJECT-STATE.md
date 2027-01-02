# butai project state

January 2, 2027 JST. Pages is live from `main` at `7172d04`.
CI passed on both `dev` and `main`. [Pages run 53282635224](https://github.com/Zagzuz/butai/actions/runs/53282635224)
deployed `schedule.json` with 2,251 events (757,828 bytes).

## Live features

- Task 44 added 241 音楽 listings across Zepp Namba, Zepp Osaka Bayside,
  BIGCAT, 心斎橋JANUS, 京都磔磔, 京都MUSE and 神戸チキンジョージ.
  See the [music review](docs/music.md), [Selebro review](docs/selebro.md)
  and [stage review](docs/stage.md).
- Desktop 一覧 option 1 is live at `7172d04`. Filters sit above the tickets
  on the left and a sticky, content-height detail pane on the right.
  A title click selects a show. 詳細を見る opens the popup.
- The catalog has 40 venues, 34 enabled for collection. With 笑亭 manual
  listings, 35 are supported. Five catalog venues and 38 directory entries
  remain grey.

## Local dev

- Task 45 adds public FANY results for six prefectures. The January 2 audit
  added 235 shows across 38 venues and marked 928 events, including 688
  matches at the five Yoshimoto halls. Sales labels describe sales rounds,
  not remaining seats. The catalog now has 74 venues, including 34 FANY
  entries. ロームシアター京都 moved out of the grey directory.
- Task 45b restores two title lines in タイムライン. Only marked blocks
  grow taller to fit the ticket label.
- One daily search pass covers this month and next. Retry stale results
  only, clear labels on failure and remove FANY data on refusal. Public
  date filters can miss starts after ten results on a busy day.

## Operations

- [Daily Pages](.github/workflows/pages.yml) runs on `main` at 04:17 JST.
  Restore and validate the published snapshot, export once, validate,
  build and deploy. Keep noindex and robots disallow during the
  [private test](https://zagzuz.github.io/butai/). Push and PR CI are offline.
- Respect [collection and validation rules](RULES-AND-VALIDATION.md).
  Use loopback Scout for the five Yoshimoto schedules. Only their own
  JavaScript may initiate feed traffic. A refusal clears listings.
  Only stale stage, monthly music and Yoshimoto venues can retry on the
  same Tokyo day.
- Check 笑亭 weekly and add on-site shows with source posts to
  [manual events](data/manual-events.json). Keep 元町映画館 excluded.
  TMDB use is non-commercial only. See the [operations archive](docs/state-archive.md),
  [progress log](PROGRESS-LOG.md) and [music review](docs/music.md).
- Run `sh scripts/check-ci.sh` before committing. The pre-push hook
  runs it too. Review real data per the [versions checklist](RULES-AND-VALIDATION.md#versions).

## Follow-up

- Check the next live Hyogo calendar for labeled starts after cross-links.
  Umeda permits free links only to its homepage calendar.
- Keep the 14 イオンシネマ sites and 和歌山県民文化会館 unverified after
  robots refusals. MOVIX堺 and 大津 had missing links. びわ湖ホール is
  closed for renovation through February 2028. AiiA 2.5 Theater Kobe
  has a closing notice for April 30, 2027.
- Resolve the empty 出典 lines for 第七藝術劇場 and 京都シネマ. Physical iOS
  swipe review and the 390 px day highlight near list expansion remain open.
- Revisit a venue URL parameter with Ruslan.
