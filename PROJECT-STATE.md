# butai project state

January 2, 2027 JST. Task 46 is local on `dev`. Pages has not been
updated by this task. The [earlier music deployment](https://github.com/Zagzuz/butai/actions/runs/53282635224)
at `7172d04` contained 2,251 events.

## Coverage

- The catalog has 74 venues. The 34 FANY-only venues currently show
  掲載停止中 on Pages. GitHub Actions receives HTTP 403 even for FANY
  robots.txt. Treat it as a refusal. Keep the collector and clear FANY
  listings and labels on refusal.
- On dev, sources that never succeeded have grey 未対応 pins and official
  links in 会場一覧. Only a later stop after success shows 掲載停止中.
  With FANY blocked from the start, 35 venues supply listings and 76
  are grey, including five other catalog venues and 37 directory entries.
- Task 46 reads ぴあ, ローチケ and イープラス links and P/L codes from
  existing venue listings. The popup and desktop 一覧 pane use title
  searches when no direct link exists. Codes remain data only. Never
  request seller pages. Count real coverage on the next routine export.
- The seven music calendars are covered in the [music review](docs/music.md).
  See also [Selebro](docs/selebro.md) and [stage](docs/stage.md).
- Desktop 一覧 keeps the selected show beside the list. 詳細を見る opens
  the popup. タイムライン reserves two title lines above sales labels.
- The earlier local FANY audit found 235 extra shows and 928 sales labels.
  Sales rounds do not indicate seat availability. Busy dates can lose
  results after ten starts. Keep one daily pass over this month and next,
  retrying only stale results.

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
