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
    use futures::executor::block_on;
    use serde::{Deserialize, de::IntoDeserializer};
    use toml::toml;
    use url::Url;

    use crate::config::Config;

    #[test]
    fn ser_de_config() {
        let url = Url::parse("https://google.com").unwrap().to_string();
        let url2 = Url::parse("https://apple.com").unwrap().to_string();
        let table = toml! {
            [[sites]]
            url = url
            scraper = "ghost"
            stable_count = 1

            [[sites]]
            url = url2
        };
        let deserializer = table.clone().into_deserializer();
        let config = Config::deserialize(deserializer).unwrap();
        let snapshot = toml::Value::try_from(block_on(config.snapshot())).unwrap();
        assert_eq!(snapshot, table.into());
    }
}
