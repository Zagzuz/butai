use serde::{Deserialize, Serialize};
use url::Url;

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct Venue {
    /// Stable across renames, URL changes and config reordering.
    pub id: String,
    pub name_ja: String,
    pub name_en: String,
    pub category: Category,
    pub city: String,
    pub address: String,
    pub lat: f64,
    pub lon: f64,
    pub official_url: Url,
    pub schedule_url: Url,
    pub coverage: Coverage,
    /// Collection requires explicit opt-in, even for partial or full coverage.
    #[serde(default)]
    pub fetch_enabled: bool,
}

impl Venue {
    pub fn allows_fetch(&self) -> bool {
        self.fetch_enabled && self.coverage.allows_fetch()
    }

    pub fn validate(&self) -> Result<(), &'static str> {
        if [
            &self.id,
            &self.name_ja,
            &self.name_en,
            &self.city,
            &self.address,
        ]
        .iter()
        .any(|field| field.trim().is_empty())
            || self.id != self.id.trim()
        {
            return Err("missing venue metadata or invalid id");
        }
        if !(-90.0..=90.0).contains(&self.lat) || !(-180.0..=180.0).contains(&self.lon) {
            return Err("invalid venue coordinates");
        }
        for url in [&self.official_url, &self.schedule_url] {
            if !matches!(url.scheme(), "http" | "https")
                || !url.username().is_empty()
                || url.password().is_some()
            {
                return Err("expected a public HTTP(S) venue URL");
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Category {
    Yose,
    Comedy,
    Cinema,
    Theater,
    Music,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Coverage {
    Full,
    Partial,
    LinkOnly,
}

impl Coverage {
    pub fn notice(self) -> Option<&'static str> {
        match self {
            Self::Full => None,
            Self::Partial | Self::LinkOnly => Some("情報が不完全な場合があります"),
        }
    }

    pub fn allows_fetch(self) -> bool {
        self != Self::LinkOnly
    }
}
