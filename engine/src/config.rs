use std::collections::HashSet;

use common::venue::Venue;
use serde::{Deserialize, Deserializer, Serialize};
use slotmap::{SecondaryMap, SlotMap, new_key_type};
use tokio::sync::RwLock;

use crate::site::{SiteHints, de_hints};

new_key_type! {
    pub struct SiteKey;
}

pub struct Config {
    pub sites: SlotMap<SiteKey, Venue>,
    /// Initialized from butai.toml. Worker updates last only for this run.
    pub hints: RwLock<SecondaryMap<SiteKey, SiteHints>>,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct RawSite {
    #[serde(flatten)]
    venue: Venue,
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
            .map(|(key, venue)| RawSite {
                venue: venue.clone(),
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

        let mut ids = HashSet::new();
        for site in raw.sites {
            site.venue.validate().map_err(serde::de::Error::custom)?;
            if let Some(url) = crate::yose::calendar(&site.venue)
                && site.venue.allows_fetch()
                && site.venue.schedule_url.as_str() != url
            {
                return Err(serde::de::Error::custom("unexpected yose calendar URL"));
            }
            if let Some(url) = scraper::script::stage::index(&site.venue.id)
                && site.venue.allows_fetch()
                && site.venue.schedule_url.as_str() != url
            {
                return Err(serde::de::Error::custom("unexpected stage calendar URL"));
            }
            if !ids.insert(site.venue.id.clone()) {
                return Err(serde::de::Error::custom("duplicate venue id"));
            }
            let key = sites.insert(site.venue);
            hints.insert(key, site.hints);
        }

        Ok(Config {
            sites,
            hints: RwLock::new(hints),
        })
    }
}
