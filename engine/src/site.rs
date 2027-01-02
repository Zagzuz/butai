use serde::{Deserialize, Deserializer, Serialize};

#[derive(Debug, Copy, Clone, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ScraperKind {
    Ghost,
    Scout,
    Script,
}

impl ScraperKind {
    pub fn elevate(&mut self) -> bool {
        *self = match self {
            ScraperKind::Ghost => ScraperKind::Script,
            ScraperKind::Scout => return false,
            ScraperKind::Script => ScraperKind::Scout,
        };

        true
    }
}

#[derive(Debug, Default, Copy, Clone, Deserialize, Serialize)]
pub struct SiteHints {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scraper: Option<ScraperKind>,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub stable_count: u32,
}

pub fn de_hints<'de, D>(deserializer: D) -> Result<SiteHints, D::Error>
where
    D: Deserializer<'de>,
{
    let mut hints = SiteHints::deserialize(deserializer)?;
    if hints.scraper.is_none() {
        hints.stable_count = 0;
    }
    Ok(hints)
}

#[inline(always)]
fn is_zero(v: &u32) -> bool {
    *v == 0
}

#[cfg(test)]
mod tests {
    use common::venue::{Category, Coverage};
    use futures::executor::block_on;

    use crate::config::Config;

    const CONFIG: &str = include_str!("../../butai.toml");

    #[test]
    fn ser_de_config() {
        let config: Config = toml::from_str(CONFIG).unwrap();
        let snapshot = toml::Value::try_from(block_on(config.snapshot())).unwrap();
        assert_eq!(snapshot, CONFIG.parse::<toml::Table>().unwrap().into());
        let venues: std::collections::HashMap<_, _> = config
            .sites
            .values()
            .map(|venue| (venue.id.as_str(), venue))
            .collect();
        let groups: &[(Category, &[&str])] = &[
            (
                Category::Yose,
                &[
                    "hanjotei",
                    "dorakutei",
                    "kirakukan",
                    "waratei",
                    "kadoza",
                    "mondo-yose",
                    "shichifukuza",
                    "yonenaritei",
                    "namikiza",
                    "rakugo-museum",
                    "kyozome",
                ],
            ),
            (
                Category::Comedy,
                &[
                    "ngk",
                    "manzai-gekijyo",
                    "morinomiya-manzai",
                    "morinomiya-owarai",
                    "dotonbori",
                    "fany-ustone",
                    "fany-moriyama",
                    "fany-rohm",
                    "fany-kokusai",
                    "fany-ebisu",
                    "fany-amity",
                    "fany-akashi",
                    "fany-akatombo",
                    "fany-takemaru",
                    "fany-sazanka",
                    "fany-nara-park",
                    "fany-wakayama",
                    "fany-ww",
                    "fany-yes",
                    "fany-pollux",
                    "fany-ups",
                    "fany-zaza",
                    "fany-nishinari",
                    "fany-parco",
                    "fany-namikiri",
                    "fany-chuo",
                    "fany-ytv",
                    "fany-purple",
                    "fany-lpag",
                    "fany-abc",
                    "fany-independent",
                    "fany-cube",
                    "fany-lovely",
                    "fany-may",
                    "fany-gakuya",
                    "fany-tsurumi",
                    "fany-muse",
                    "fany-sky",
                    "fany-gabu",
                ],
            ),
            (
                Category::Theater,
                &[
                    "minamiza",
                    "umegei",
                    "hyogo-pac",
                    "festival-hall",
                    "nara100",
                ],
            ),
            (
                Category::Music,
                &[
                    "meta-valley",
                    "holy-mountain",
                    "zepp-namba",
                    "zepp-osaka-bayside",
                    "bigcat",
                    "janus",
                    "takutaku",
                    "kyoto-muse",
                    "chicken-george",
                ],
            ),
            (
                Category::Cinema,
                &[
                    "cine-nouveau",
                    "nanagei",
                    "theater-seven",
                    "planet-plus-one",
                    "demachiza",
                    "kyoto-cinema",
                    "uplink-kyoto",
                    "cine-libre-kobe",
                    "cinema-kobe",
                    "palcinema",
                ],
            ),
        ];
        assert_eq!(venues.len(), groups.iter().map(|(_, ids)| ids.len()).sum::<usize>());
        for &(category, ids) in groups {
            for &id in ids {
                let venue = venues[id];
                assert_eq!(venue.category, category, "{id}");
                let coverage = match id {
                    "hanjotei" => Coverage::Full,
                    "cine-nouveau" | "cinema-kobe" | "palcinema" => Coverage::LinkOnly,
                    _ => Coverage::Partial,
                };
                assert_eq!(venue.coverage, coverage, "{id}");
                assert_eq!(
                    venue.fetch_enabled,
                    matches!(
                        id,
                        "hanjotei"
                            | "dorakutei"
                            | "kadoza"
                            | "mondo-yose"
                            | "shichifukuza"
                            | "yonenaritei"
                            | "namikiza"
                            | "rakugo-museum"
                            | "kyozome"
                            | "kirakukan"
                            | "demachiza"
                            | "nanagei"
                            | "theater-seven"
                            | "kyoto-cinema"
                            | "uplink-kyoto"
                            | "ngk"
                            | "manzai-gekijyo"
                            | "morinomiya-manzai"
                            | "morinomiya-owarai"
                            | "dotonbori"
                            | "meta-valley"
                            | "holy-mountain"
                            | "zepp-namba"
                            | "zepp-osaka-bayside"
                            | "bigcat"
                            | "janus"
                            | "takutaku"
                            | "kyoto-muse"
                            | "chicken-george"
                            | "minamiza"
                            | "umegei"
                            | "hyogo-pac"
                            | "festival-hall"
                            | "nara100"
                    ) || crate::fany::dedicated(venue),
                    "{id}"
                );
            }
        }
        assert_eq!(venues["waratei"].schedule_url.as_str(), "https://x.com/yu_luo80998");
        for (id, name, city) in scraper::script::yose::ASSOCIATION {
            assert_eq!(venues[id].name_ja, name);
            assert_eq!(venues[id].city, city);
        }
        let own_calendar = CONFIG.replace(
            "https://kamigatarakugo.jp/rakugokai/",
            "https://www.beicho.co.jp/dourakutei/",
        );
        assert!(toml::from_str::<Config>(&own_calendar).is_err());
    }

    #[test]
    fn validates_venues_and_coverage() {
        let notice = Some("情報が不完全な場合があります");
        for (coverage, expected, can_fetch, message) in [
            ("full", Coverage::Full, true, None),
            ("partial", Coverage::Partial, true, notice),
            ("link_only", Coverage::LinkOnly, false, notice),
        ] {
            let input = CONFIG
                .replace("full", coverage)
                .replace("fetch_enabled = true", "")
                .replace("fetch_enabled = false", "");
            let config: Config = toml::from_str(&input).unwrap();
            let venue = config.sites.values().next().unwrap();
            assert!(!venue.allows_fetch());
            assert_eq!(venue.coverage, expected);
            assert_eq!(venue.coverage.allows_fetch(), can_fetch);
            assert_eq!(venue.coverage.notice(), message);
        }
        for (field, invalid) in [
            ("dorakutei", "hanjotei"),
            ("dorakutei", " "),
            ("大阪市", ""),
            ("34.69653", "91.0"),
            ("135.51261", "nan"),
            ("https:", "file:"),
            ("partial", "unknown"),
            ("full", "unknown"),
        ] {
            assert!(
                toml::from_str::<Config>(&CONFIG.replace(field, invalid)).is_err(),
                "{field}"
            );
        }
    }
}
