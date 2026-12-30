use std::{
    collections::{HashMap, HashSet},
    time::Duration,
};

use common::{scraper::Document, venue::Venue};
use reqwest::{Client, StatusCode, header, redirect, retry};
use tokio::{sync::Mutex, time::Instant};
use url::{Origin, Url};

use crate::{consts::USER_AGENT, limiter::Limiter, robots::Policy};

const ROBOTS_LIMIT: usize = 512 * 1024;
const PAGE_LIMIT: usize = 2 * 1024 * 1024;
const MAX_REDIRECTS: usize = 5;
const POLICY_TTL: Duration = Duration::from_secs(3600);
const FAILURE_TTL: Duration = Duration::from_secs(900);

/// One instance per engine, shared across workers, scraper kinds and ticks.
/// Config bounds the number of hosts and origins that can enter the cache.
pub struct Fetcher {
    client: Client,
    hosts: HashMap<String, Mutex<Host>>,
    link_only: HashSet<Origin>,
}

#[derive(Default)]
struct Host {
    limiter: Limiter,
    policies: HashMap<Origin, CachedPolicy>,
}

struct CachedPolicy {
    expires: Instant,
    policy: Result<Policy, Stop>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stop {
    Forbidden,
    RobotsUnavailable,
    Redirect,
    Http(StatusCode),
    Transport,
    Deferred,
    InvalidBody,
}

impl Stop {
    pub fn is_refusal(self) -> bool {
        match self {
            Self::Forbidden => true,
            Self::Http(status) => matches!(status.as_u16(), 401 | 403 | 451),
            _ => false,
        }
    }
}

fn hostname(url: &Url) -> &str {
    url.host_str().unwrap_or_default().trim_end_matches('.')
}

fn excluded(host: &str) -> bool {
    ["x.com", "twitter.com", "t.co", "sboticket.net"]
        .iter()
        .any(|domain| {
            host == *domain
                || host
                    .strip_suffix(domain)
                    .is_some_and(|prefix| prefix.ends_with('.'))
        })
}

impl Fetcher {
    pub fn new<'a>(venues: impl Iterator<Item = &'a Venue>) -> Result<Self, reqwest::Error> {
        let client = Client::builder()
            .no_proxy()
            .user_agent(USER_AGENT)
            .redirect(redirect::Policy::none())
            .retry(retry::never())
            .timeout(Duration::from_secs(20))
            .build()?;

        let mut hosts = HashMap::new();
        let mut link_only = HashSet::new();
        for venue in venues {
            for url in [&venue.official_url, &venue.schedule_url] {
                if !venue.coverage.allows_fetch() || excluded(hostname(url)) {
                    link_only.insert(url.origin());
                } else if venue.fetch_enabled {
                    hosts.entry(hostname(url).to_owned()).or_default();
                }
            }
        }
        Ok(Self {
            client,
            hosts,
            link_only,
        })
    }

    fn host(&self, venue: &Venue, url: &Url) -> Result<&Mutex<Host>, Stop> {
        let origin = url.origin();
        if !venue.allows_fetch()
            || !url.username().is_empty()
            || url.password().is_some()
            || self.link_only.contains(&origin)
            || (origin != venue.schedule_url.origin() && origin != venue.official_url.origin())
        {
            return Err(Stop::Forbidden);
        }
        self.hosts.get(hostname(url)).ok_or(Stop::Forbidden)
    }

    pub async fn schedule(&self, venue: &Venue, mut url: Url) -> Result<Document, Stop> {
        let mut visited = HashSet::new();
        for _ in 0..=MAX_REDIRECTS {
            url.set_fragment(None);
            if !visited.insert(url.clone()) {
                break;
            }
            // Release before the next hop, including a return to the same host.
            let mut host = self.host(venue, &url)?.lock().await;
            host.authorize(&self.client, &url).await?;
            let response = host.get(&self.client, &url).await?;
            match response.status().as_u16() {
                301 | 302 | 303 | 307 | 308 => {
                    let next = response
                        .headers()
                        .get(header::LOCATION)
                        .and_then(|value| value.to_str().ok())
                        .and_then(|location| url.join(location).ok())
                        .ok_or(Stop::Redirect)?;
                    if url.scheme() == "https" && next.scheme() != "https" {
                        return Err(Stop::Forbidden);
                    }
                    url = next;
                }
                200 => {
                    if !expected_type(&response, &["text/html", "application/xhtml+xml"]) {
                        return Err(Stop::InvalidBody);
                    }
                    let bytes = read_limited(response, PAGE_LIMIT).await?;
                    let html = String::from_utf8(bytes).map_err(|_| Stop::InvalidBody)?;
                    if html.trim().is_empty() {
                        return Err(Stop::InvalidBody);
                    }
                    return Ok(Document {
                        user_agent: USER_AGENT,
                        url,
                        html,
                    });
                }
                _ => return Err(Stop::Http(response.status())),
            }
        }
        Err(Stop::Redirect)
    }
}

impl Host {
    /// The sole outbound HTTP send, including robots.txt and redirect hops.
    async fn get(&mut self, client: &Client, url: &Url) -> Result<reqwest::Response, Stop> {
        if !self.limiter.admit().await {
            return Err(Stop::Deferred);
        }
        client
            .get(url.clone())
            .send()
            .await
            .map_err(|_| Stop::Transport)
    }

    async fn authorize(&mut self, client: &Client, url: &Url) -> Result<(), Stop> {
        let origin = url.origin();
        if self
            .policies
            .get(&origin)
            .is_none_or(|entry| entry.expires <= Instant::now())
        {
            let robots = url.join("/robots.txt").map_err(|_| Stop::Forbidden)?;
            let policy = self.load_policy(client, &robots).await;
            let ttl = match &policy {
                Ok(policy) => {
                    self.limiter.respect(policy.delay);
                    POLICY_TTL
                }
                Err(_) => FAILURE_TTL,
            };
            self.policies.insert(
                origin.clone(),
                CachedPolicy {
                    expires: Instant::now() + ttl,
                    policy,
                },
            );
        }
        let policy = self.policies[&origin]
            .policy
            .as_ref()
            .map_err(|&stop| stop)?;
        if !policy.allows(url) {
            return Err(Stop::Forbidden);
        }
        Ok(())
    }

    async fn load_policy(&mut self, client: &Client, robots: &Url) -> Result<Policy, Stop> {
        let response = self
            .get(client, robots)
            .await
            .map_err(|_| Stop::RobotsUnavailable)?;
        match response.status() {
            StatusCode::NOT_FOUND | StatusCode::GONE => Ok(Policy::default()),
            StatusCode::OK if expected_type(&response, &["text/plain"]) => {
                let bytes = read_limited(response, ROBOTS_LIMIT)
                    .await
                    .map_err(|_| Stop::RobotsUnavailable)?;
                Policy::parse(&bytes).ok_or(Stop::RobotsUnavailable)
            }
            status if Stop::Http(status).is_refusal() => Err(Stop::Forbidden),
            // Never follow an unchecked redirect to obtain policy.
            _ => Err(Stop::RobotsUnavailable),
        }
    }
}

fn expected_type(response: &reqwest::Response, allowed: &[&str]) -> bool {
    response
        .headers()
        .get(header::CONTENT_TYPE)
        .is_none_or(|value| {
            value
                .to_str()
                .ok()
                .and_then(|value| value.split(';').next())
                .is_some_and(|mime| {
                    allowed
                        .iter()
                        .any(|item| mime.trim().eq_ignore_ascii_case(item))
                })
        })
}

async fn read_limited(mut response: reqwest::Response, limit: usize) -> Result<Vec<u8>, Stop> {
    if response
        .content_length()
        .is_some_and(|size| size > limit as u64)
    {
        return Err(Stop::InvalidBody);
    }
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|_| Stop::Transport)? {
        if chunk.len() > limit - body.len() {
            return Err(Stop::InvalidBody);
        }
        body.extend_from_slice(&chunk);
    }
    Ok(body)
}

#[cfg(test)]
mod tests {
    use common::venue::Coverage;

    use super::*;
    use crate::test_http::{check_requests, redirect, response, server, venue};

    #[tokio::test]
    async fn concurrent_workers_share_robots_and_crawl_delay() {
        let (site, requests) = server(vec![
            response(200, "User-agent: *\nCrawl-delay: 3.5"),
            response(200, "one"),
            response(200, "two"),
        ])
        .await;
        let fetcher = Fetcher::new([&site].into_iter()).unwrap();
        let start = Instant::now();
        let (a, b) = tokio::join!(
            fetcher.schedule(&site, site.schedule_url.clone()),
            fetcher.schedule(&site, site.schedule_url.clone())
        );
        assert_eq!(a.unwrap().user_agent, USER_AGENT);
        assert_eq!(b.unwrap().user_agent, USER_AGENT);
        assert!(start.elapsed() >= Duration::from_secs(7));
        check_requests(requests, &["/robots.txt", "/shows", "/shows"]);
    }

    #[tokio::test]
    async fn redirect_checks_target_policy_and_shares_host_delay_across_ports() {
        let (target, target_requests) =
            server(vec![response(200, "User-agent: butai\nDisallow: /shows")]).await;
        let (mut site, requests) =
            server(vec![response(404, ""), redirect(target.schedule_url.as_str())]).await;
        site.official_url = target.schedule_url;
        let fetcher = Fetcher::new([&site].into_iter()).unwrap();
        let start = Instant::now();
        assert!(matches!(
            fetcher.schedule(&site, site.schedule_url.clone()).await,
            Err(Stop::Forbidden)
        ));
        assert!(start.elapsed() >= Duration::from_secs(6));
        check_requests(requests, &["/robots.txt", "/shows"]);
        check_requests(target_requests, &["/robots.txt"]);
    }

    #[tokio::test]
    async fn redirects_use_cached_rules_and_retain_the_final_source() {
        let (site, requests) = server(vec![
            response(410, ""),
            redirect("/public?month=1#anchor"),
            response(200, "schedule"),
        ])
        .await;
        let fetcher = Fetcher::new([&site].into_iter()).unwrap();
        let page = fetcher
            .schedule(&site, site.schedule_url.clone())
            .await
            .unwrap();
        assert_eq!(page.html, "schedule");
        assert_eq!(page.url, site.schedule_url.join("/public?month=1").unwrap());
        check_requests(requests, &["/robots.txt", "/shows", "/public?month=1"]);
    }

    #[tokio::test]
    async fn even_same_origin_redirects_must_pass_robots() {
        let (site, requests) = server(vec![
            response(200, "User-agent: *\nDisallow: /shows?secret"),
            redirect("?secret"),
        ])
        .await;
        let fetcher = Fetcher::new([&site].into_iter()).unwrap();
        assert!(matches!(
            fetcher.schedule(&site, site.schedule_url.clone()).await,
            Err(Stop::Forbidden)
        ));
        check_requests(requests, &["/robots.txt", "/shows"]);
    }

    #[tokio::test]
    async fn explicit_access_refusals_are_distinct_from_temporary_failures() {
        for status in [401, 403, 451] {
            assert!(Stop::Http(StatusCode::from_u16(status).unwrap()).is_refusal());
            let (site, requests) = server(vec![response(status, "")]).await;
            let fetcher = Fetcher::new([&site].into_iter()).unwrap();
            for _ in 0..2 {
                assert!(matches!(
                    fetcher.schedule(&site, site.schedule_url.clone()).await,
                    Err(Stop::Forbidden)
                ));
            }
            check_requests(requests, &["/robots.txt"]);
        }
        for status in [404, 429, 503] {
            assert!(!Stop::Http(StatusCode::from_u16(status).unwrap()).is_refusal());
        }
    }

    #[tokio::test]
    async fn unavailable_robots_cached_without_fallback_or_unchecked_redirects() {
        for reply in [
            response(429, ""),
            response(503, ""),
            redirect("/other"),
            response(200, "<html>not robots</html>"),
            "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: 0\r\n\r\n".into(),
            format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n", ROBOTS_LIMIT + 1),
            "HTTP/1.1 200 OK\r\nContent-Length: 20\r\n\r\nshort".into(),
        ] {
            let (site, requests) = server(vec![reply]).await;
            let fetcher = Fetcher::new([&site].into_iter()).unwrap();
            for _ in 0..2 {
                assert!(matches!(
                    fetcher.schedule(&site, site.schedule_url.clone()).await,
                    Err(Stop::RobotsUnavailable)
                ));
            }
            check_requests(requests, &["/robots.txt"]);
        }
    }

    #[tokio::test]
    async fn expired_rules_refresh_before_the_next_schedule() {
        let (site, requests) = server(vec![
            response(200, "User-agent: *\nDisallow: /shows"),
            response(503, ""),
        ])
        .await;
        let fetcher = Fetcher::new([&site].into_iter()).unwrap();
        assert!(matches!(
            fetcher.schedule(&site, site.schedule_url.clone()).await,
            Err(Stop::Forbidden)
        ));
        let host = fetcher.host(&site, &site.schedule_url).unwrap();
        host.lock()
            .await
            .policies
            .get_mut(&site.schedule_url.origin())
            .unwrap()
            .expires = Instant::now();
        assert!(matches!(
            fetcher.schedule(&site, site.schedule_url.clone()).await,
            Err(Stop::RobotsUnavailable)
        ));
        check_requests(requests, &["/robots.txt", "/robots.txt"]);
    }

    #[tokio::test]
    async fn stops_at_redirect_loops_and_page_access_errors() {
        let cases = [
            (redirect("/shows#loop"), Stop::Redirect),
            (redirect("https://elsewhere.invalid/"), Stop::Forbidden),
            (response(403, ""), Stop::Http(StatusCode::FORBIDDEN)),
            (response(429, ""), Stop::Http(StatusCode::TOO_MANY_REQUESTS)),
            (response(200, " "), Stop::InvalidBody),
        ];
        futures::future::join_all(cases.into_iter().map(|(reply, expected)| async move {
            let (site, requests) = server(vec![response(404, ""), reply]).await;
            let fetcher = Fetcher::new([&site].into_iter()).unwrap();
            assert_eq!(
                fetcher
                    .schedule(&site, site.schedule_url.clone())
                    .await
                    .err(),
                Some(expected)
            );
            check_requests(requests, &["/robots.txt", "/shows"]);
        }))
        .await;
    }

    #[test]
    fn restricts_origins_before_robots_and_isolates_unrelated_hosts() {
        let mut linked = venue("https://link.invalid/");
        linked.coverage = Coverage::LinkOnly;
        let mut site = venue("https://sample.invalid/");
        site.official_url = linked.official_url.clone();
        let other = venue("https://other.invalid/");
        let fetcher = Fetcher::new([&site, &other, &linked].into_iter()).unwrap();
        let _busy = fetcher
            .host(&site, &site.schedule_url)
            .unwrap()
            .try_lock()
            .unwrap();
        assert!(
            fetcher
                .host(&other, &other.schedule_url)
                .unwrap()
                .try_lock()
                .is_ok()
        );
        assert!(fetcher.host(&linked, &linked.schedule_url).is_err());
        assert!(fetcher.host(&site, &site.official_url).is_err());
        assert!(fetcher.host(&site, &other.schedule_url).is_err());
        let mut paused = site.clone();
        paused.fetch_enabled = false;
        assert!(fetcher.host(&paused, &paused.schedule_url).is_err());
        for url in [
            "https://x.com/",
            "https://WWW.X.COM./",
            "https://twitter.com/",
            "https://t.co/",
            "https://sboticket.net/",
            "https://tickets.sub.SBOTICKET.net./",
        ] {
            let blocked = venue(url);
            let fetcher = Fetcher::new([&blocked].into_iter()).unwrap();
            assert!(fetcher.host(&blocked, &blocked.schedule_url).is_err());
        }
    }
}
