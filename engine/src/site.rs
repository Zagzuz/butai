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
        let venues: Vec<_> = config.sites.values().collect();
        assert_eq!(venues.len(), 2);
        assert_eq!(venues[0].id, "orix-theater");
        assert_eq!(venues[1].schedule_url.as_str(), "https://www.hanjotei.jp/");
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
                .replace("\"theater\"", "\"cinema\"");
            let config: Config = toml::from_str(&input).unwrap();
            let venue = config.sites.values().next().unwrap();
            assert_eq!(venue.category, Category::Cinema);
            assert_eq!(venue.coverage, expected);
            assert_eq!(venue.coverage.allows_fetch(), can_fetch);
            assert_eq!(venue.coverage.notice(), message);
        }
        for (field, invalid) in [
            ("orix-theater", "hanjotei"),
            ("orix-theater", " "),
            ("大阪市", ""),
            ("34.6785", "91.0"),
            ("135.4938", "nan"),
            ("https:", "file:"),
            ("full", "unknown"),
        ] {
            assert!(
                toml::from_str::<Config>(&CONFIG.replace(field, invalid)).is_err(),
                "{field}"
            );
        }
    }
}
