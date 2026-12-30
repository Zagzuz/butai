use serde::{Deserialize, Deserializer, Serialize};
use slotmap::{SecondaryMap, SlotMap, new_key_type};
use tokio::sync::RwLock;
use url::Url;

use crate::site::{SiteHints, de_hints};

new_key_type! {
    pub struct SiteKey;
}

pub struct Config {
    pub sites: SlotMap<SiteKey, Url>,
    /// Initialized from butai.toml. Worker updates last only for this run.
    pub hints: RwLock<SecondaryMap<SiteKey, SiteHints>>,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct RawSite {
    url: Url,
    #[serde(default, flatten, deserialize_with = "de_hints")]
    hints: SiteHints,
}

#[cfg(test)]
impl Config {
    pub async fn snapshot(&self) -> std::collections::HashMap<String, Vec<RawSite>> {
        let hints = self.hints.read().await;
        let sites = self
            .sites
            .iter()
            .map(|(key, url)| RawSite {
                url: url.clone(),
                hints: hints[key],
            })
            .collect::<Vec<_>>();

        [("sites".into(), sites)].into()
    }
}

impl<'de> Deserialize<'de> for Config {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        struct RawConfig {
            sites: Vec<RawSite>,
        }

        let raw = RawConfig::deserialize(d)?;
        let mut sites = SlotMap::<SiteKey, _>::default();
        let mut hints = SecondaryMap::<SiteKey, _>::new();

        for site in raw.sites {
            let key = sites.insert(site.url);
            hints.insert(key, site.hints);
        }

        Ok(Config {
            sites,
            hints: RwLock::new(hints),
        })
    }
}
