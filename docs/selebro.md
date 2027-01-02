# Selebro collection review

Checked on January 2, 2027 JST before implementing collection.

- [robots.txt](https://selebro.co.jp/robots.txt) returns 200. Its wildcard
  group disallows only the WordPress admin subtree at `/wp/wp-admin/` and
  allows its AJAX endpoint. Neither schedule is excluded.
- The [company homepage](https://selebro.co.jp/), [sitemap](https://selebro.co.jp/sitemap.xml)
  and [page sitemap](https://selebro.co.jp/page-sitemap.xml) revealed no
  terms or copyright policy governing automated collection or reuse of
  schedule facts. The [ENKI privacy policy](https://selebro.co.jp/enki/privacy-policy-enki/)
  concerns personal information on the ENKI product site.
- Checked META VALLEY's [home](https://selebro.co.jp/metavalley/),
  [about](https://selebro.co.jp/metavalley/about/),
  [FAQ](https://selebro.co.jp/metavalley/contact/),
  [schedule](https://selebro.co.jp/metavalley/schedule/) and
  [sample event](https://selebro.co.jp/metavalley/schedule/20270106/).
  Checked HOLY MOUNTAIN's [home](https://selebro.co.jp/holymountain/),
  [about](https://selebro.co.jp/holymountain/about/),
  [FAQ](https://selebro.co.jp/holymountain/contact/) and
  [schedule](https://selebro.co.jp/holymountain/schedule/).
  Both sites display Selebro's copyright notice. No venue terms, privacy
  or copyright rules barring this collection were found. This is not
  express permission. Respect future changes and removal requests.

The two rooms share the same address and schedule markup. Fetch one
index per room per Tokyo day through the engine's shared host limiter
and robots cache. No event page requests are needed for daily collection.
Only use the printed date and weekday, START times, titles and billed acts.
The secondary heading can also be a subtitle, and some cards omit a lineup
or a time. Keep partial coverage and link to the room's own event page.
The export has no field for OPEN.
