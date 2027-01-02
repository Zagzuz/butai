//! Outbound references only. Seller URLs never enter the fetch queue.
use serde::{Deserialize, Serialize};
use url::Url;

pub fn seller_host(host: &str) -> bool {
    let host = host.trim_end_matches('.');
    ["pia.jp", "l-tike.com", "eplus.jp"].iter().any(|domain| {
        host == *domain
            || host
                .strip_suffix(domain)
                .is_some_and(|prefix| prefix.ends_with('.'))
    })
}

pub fn direct(url: &Url) -> bool {
    url.as_str().len() <= 2048
        && matches!(url.scheme(), "https" | "http")
        && url.domain().is_some_and(seller_host)
        && url.username().is_empty()
        && url.password().is_none()
        && url.port().is_none()
        && (url.path() != "/" || url.query().is_some_and(|q| !q.is_empty()))
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Sellers {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub links: Vec<Url>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub p_codes: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub l_codes: Vec<String>,
}

impl Sellers {
    pub const LIMIT: usize = 12;

    pub fn is_empty(&self) -> bool {
        self.links.is_empty() && self.p_codes.is_empty() && self.l_codes.is_empty()
    }

    /// Repeated calendar entries can carry different seller references.
    pub fn merge(&mut self, other: &Self) {
        fn extend<T: Clone + Eq>(items: &mut Vec<T>, extra: &[T]) {
            for item in extra {
                if items.len() >= Sellers::LIMIT {
                    break;
                }
                if !items.contains(item) {
                    items.push(item.clone());
                }
            }
        }
        extend(&mut self.links, &other.links);
        extend(&mut self.p_codes, &other.p_codes);
        extend(&mut self.l_codes, &other.l_codes);
    }

    pub fn valid(&self) -> bool {
        let codes = |values: &[String], len| {
            values.len() <= Self::LIMIT
                && values
                    .iter()
                    .all(|s| s.len() == len && s.bytes().all(|b| b.is_ascii_digit()))
        };
        self.links.len() <= Self::LIMIT
            && self.links.iter().all(direct)
            && codes(&self.p_codes, 6)
            && codes(&self.l_codes, 5)
    }
}
