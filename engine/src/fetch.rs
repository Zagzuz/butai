use std::{
    collections::{HashMap, HashSet},
    time::Duration,
};

use common::{scraper::Document, venue::Venue};
use reqwest::{Client, RequestBuilder, StatusCode, header, redirect, retry};
use scraper::site::HanjoteiSlot;
use tokio::{sync::Mutex, time::Instant};
use url::{Origin, Url};

use crate::{consts::USER_AGENT, limiter::Limiter, robots::Policy, yoshimoto};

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
    Timeout,
    Connect,
    Transport,
    Deferred,
    UnexpectedContentType,
    InvalidBody,
}

impl Stop {
    // Preserve the cause without logging reqwest errors containing request URLs.
    fn transport(error: reqwest::Error) -> Self {
        if error.is_timeout() {
            Self::Timeout
        } else if error.is_connect() {
            Self::Connect
        } else {
            Self::Transport
        }
    }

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
    common::sellers::seller_host(host)
        || ["x.com", "twitter.com", "t.co", "sboticket.net"]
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
            if venue.allows_fetch() && yoshimoto::matches(venue) {
                hosts.entry(yoshimoto::FEED_HOST.to_owned()).or_default();
            }
        }
        Ok(Self {
            client,
            hosts,
            link_only,
        })
    }

    fn host(&self, venue: &Venue, url: &Url) -> Result<&Mutex<Host>, Stop> {
        if hostname(url) == yoshimoto::FEED_HOST
            || url.origin() != venue.schedule_url.origin()
                && url.origin() != venue.official_url.origin()
        {
            return Err(Stop::Forbidden);
        }
        self.allowed_host(venue, url)
    }

    fn allowed_host(&self, venue: &Venue, url: &Url) -> Result<&Mutex<Host>, Stop> {
        if !venue.allows_fetch()
            || !url.username().is_empty()
            || url.password().is_some()
            || self.link_only.contains(&url.origin())
        {
            return Err(Stop::Forbidden);
        }
        self.hosts.get(hostname(url)).ok_or(Stop::Forbidden)
    }

    fn browser_host(&self, venue: &Venue, url: &Url) -> Result<&Mutex<Host>, Stop> {
        if !yoshimoto::matches(venue) || !yoshimoto::resource_origin(venue, url) {
            return Err(Stop::Forbidden);
        }
        self.allowed_host(venue, url)
    }

    /// Chromium sends the original paused request. Never recreate it in reqwest.
    pub async fn browser_permit(
        &self,
        venue: &Venue,
        url: &Url,
    ) -> Result<BrowserPermit<'_>, Stop> {
        let host = self.browser_host(venue, url)?;
        Self::admit_browser(&self.client, host, url).await
    }

    async fn admit_browser<'a>(
        client: &Client,
        host: &'a Mutex<Host>,
        url: &Url,
    ) -> Result<BrowserPermit<'a>, Stop> {
        let mut host = host.lock().await;
        // Page-initiated cross-origin traffic only takes a rate-limit lease.
        // Never send a request (including robots.txt) to the feed from Rust.
        if hostname(url) != yoshimoto::FEED_HOST {
            host.authorize(client, url).await?;
        }
        if !host.limiter.admit().await {
            return Err(Stop::Deferred);
        }
        Ok(BrowserPermit(host))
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
            let response = host.send(self.client.get(url.clone())).await?;
            match response.status().as_u16() {
                301 | 302 | 303 | 307 | 308 => {
                    if hostname(&url) == "ticket.fany.lol"
                        || venue.id == "hanjotei"
                        || crate::yose::calendar(venue).is_some()
                        || crate::calendar::matches(venue)
                    {
                        return Err(Stop::Redirect);
                    }
                    let next = response
                        .headers()
                        .get(header::LOCATION)
                        .and_then(|value| value.to_str().ok())
                        .and_then(|location| url.join(location).ok())
                        .ok_or(Stop::Redirect)?;
                    if yoshimoto::matches(venue)
                        || (url.scheme() == "https" && next.scheme() != "https")
                    {
                        return Err(Stop::Forbidden);
                    }
                    url = next;
                }
                200 => {
                    // Offline fulfillment must never discard server restrictions.
                    if (yoshimoto::matches(venue) || hostname(&url) == "ticket.fany.lol")
                        && ((yoshimoto::matches(venue)
                            && response.headers().contains_key("content-security-policy"))
                            || response.headers().get_all("x-robots-tag").iter().any(|h| {
                                let value = h.to_str().unwrap_or("none").to_ascii_lowercase();
                                value.contains("noindex") || value.contains("none")
                            }))
                    {
                        return Err(Stop::Forbidden);
                    }
                    if !expected_type(&response, &["text/html", "application/xhtml+xml"]) {
                        return Err(Stop::InvalidBody);
                    }
                    let html = if venue.id == "kyoto-muse" {
                        shift_jis(read_limited(response, PAGE_LIMIT).await?).await?
                    } else {
                        read_page(response).await?
                    };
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

    /// Only the public tab search. Neither markup nor returned links select the target.
    pub async fn hanjotei_slot(&self, venue: &Venue, slot: HanjoteiSlot) -> Result<String, Stop> {
        if venue.id != "hanjotei" {
            return Err(Stop::Forbidden);
        }
        let url = venue
            .schedule_url
            .join("/wp/wp-admin/admin-ajax.php")
            .map_err(|_| Stop::Forbidden)?;
        let mut host = self.host(venue, &url)?.lock().await;
        host.authorize(&self.client, &url).await?;
        let body = url::form_urlencoded::Serializer::new(String::new())
            .append_pair("action", "child_search")
            .append_pair("array[]", "")
            .append_pair("array[]", "")
            .append_pair("array[]", slot.slug())
            .finish();
        let request = self
            .client
            .post(url)
            .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
            .body(body);
        let response = host.send(request).await?;
        if response.status().is_redirection() {
            return Err(Stop::Redirect);
        }
        if response.status() != StatusCode::OK {
            return Err(Stop::Http(response.status()));
        }
        // WordPress can serve JSON under its default text/html content type.
        if !expected_type(&response, &["application/json", "text/html"]) {
            return Err(Stop::InvalidBody);
        }
        read_page(response).await
    }
}

pub struct BrowserPermit<'a>(tokio::sync::MutexGuard<'a, Host>);

impl Drop for BrowserPermit<'_> {
    fn drop(&mut self) {
        // Include any RPC/Chromium scheduling latency, even on cancellation.
        self.0.limiter.mark_now();
    }
}

impl Host {
    /// The sole engine HTTP send, including robots.txt and document redirect hops.
    async fn send(&mut self, request: RequestBuilder) -> Result<reqwest::Response, Stop> {
        if !self.limiter.admit().await {
            return Err(Stop::Deferred);
        }
        let response = request.send().await.map_err(Stop::transport)?;
        tracing::debug!(host = hostname(response.url()), status = %response.status(), "HTTP response");
        Ok(response)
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
        // Both attempts hold the same host lock and go through the limiter.
        // Cache only the final result, so concurrent workers share one retry.
        for attempt in 1..=2 {
            let (result, retry_after) = match self.send(client.get(robots.clone())).await {
                Err(reason) => (Err(reason), false),
                Ok(response) => {
                    let retry_after = response.headers().contains_key(header::RETRY_AFTER);
                    (read_policy(response).await, retry_after)
                }
            };
            let reason = match result {
                Ok(policy) => return Ok(policy),
                Err(reason) => reason,
            };
            let transient = matches!(reason, Stop::Timeout | Stop::Connect | Stop::Transport)
                || matches!(reason, Stop::Http(status) if matches!(status.as_u16(), 500 | 502..=504));
            let retrying = attempt == 1 && transient && !retry_after;
            tracing::warn!(
                host = hostname(robots),
                attempt,
                ?reason,
                retrying,
                "robots.txt check failed"
            );
            if reason.is_refusal() {
                return Err(Stop::Forbidden);
            }
            if !retrying {
                break;
            }
        }
        Err(Stop::RobotsUnavailable)
    }
}

async fn read_policy(response: reqwest::Response) -> Result<Policy, Stop> {
    match response.status() {
        StatusCode::NOT_FOUND | StatusCode::GONE => Ok(Policy::default()),
        StatusCode::OK => {
            if !expected_type(&response, &["text/plain"]) {
                return Err(Stop::UnexpectedContentType);
            }
            let umegei = hostname(response.url()) == "www.umegei.com";
            let bytes = read_limited(response, ROBOTS_LIMIT).await?;
            if umegei && std::str::from_utf8(&bytes).is_err() {
                return Policy::umegei(&bytes).ok_or(Stop::InvalidBody);
            }
            Policy::parse(&bytes).ok_or(Stop::InvalidBody)
        }
        // Never follow an unchecked redirect to obtain policy.
        status => Err(Stop::Http(status)),
    }
}

// Use reqwest's charset decoder on already bounded bytes. The venue's
// HTTP headers need not declare its encoding. Never publish decoding loss.
async fn shift_jis(bytes: Vec<u8>) -> Result<String, Stop> {
    let response = reqwest::Response::from(tonic::codegen::http::Response::new(bytes));
    let html = response
        .text_with_charset("shift_jis")
        .await
        .map_err(Stop::transport)?;
    if html.trim().is_empty() || html.contains('\u{fffd}') {
        return Err(Stop::InvalidBody);
    }
    Ok(html)
}

async fn read_page(response: reqwest::Response) -> Result<String, Stop> {
    let body = String::from_utf8(read_limited(response, PAGE_LIMIT).await?)
        .map_err(|_| Stop::InvalidBody)?;
    if body.trim().is_empty() {
        return Err(Stop::InvalidBody);
    }
    Ok(body)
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
    while let Some(chunk) = response.chunk().await.map_err(Stop::transport)? {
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

    #[test]
    fn ticket_hosts_are_ineligible_even_as_configured_schedule_or_redirect_targets() {
        for domain in ["pia.jp", "l-tike.com", "eplus.jp"] {
            for host in [
                domain.to_owned(),
                format!("tickets.{domain}"),
                format!("WWW.{domain}."),
            ] {
                let site = venue(&format!("https://{host}/event"));
                let fetcher = Fetcher::new([&site].into_iter()).unwrap();
                assert!(fetcher.hosts.is_empty());
                assert!(matches!(
                    fetcher.host(&site, &site.schedule_url),
                    Err(Stop::Forbidden)
                ));
                assert!(matches!(
                    fetcher.browser_host(&site, &site.schedule_url),
                    Err(Stop::Forbidden)
                ));
            }
        }
    }

    #[tokio::test]
    async fn muse_decodes_shift_jis_without_replacing_invalid_sequences() {
        assert_eq!(
            shift_jis(b"<h3>\x8b\x9e\x93\x73</h3>".to_vec())
                .await
                .unwrap(),
            "<h3>京都</h3>"
        );
        for bad in [vec![0x82], b"  ".to_vec()] {
            assert_eq!(shift_jis(bad).await, Err(Stop::InvalidBody));
        }
    }

    #[tokio::test]
    async fn hanjotei_tabs_share_the_document_policy_and_crawl_delay() {
        let mut replies = vec![
            response(
                200,
                "User-agent: *\nDisallow: /wp/wp-admin/\nAllow: /wp/wp-admin/admin-ajax.php$\nCrawl-delay: 3.5",
            ),
            response(200, "day").replace("Connection:", "Set-Cookie: token=ignored\r\nConnection:"),
        ];
        replies.extend(vec![response(200, "[]"); 3]);
        let (mut site, requests) = server(replies).await;
        site.id = "hanjotei".into();
        let fetcher = Fetcher::new([&site].into_iter()).unwrap();
        let start = Instant::now();
        fetcher
            .schedule(&site, site.schedule_url.clone())
            .await
            .unwrap();
        for slot in HanjoteiSlot::ALL {
            let before = Instant::now();
            assert_eq!(fetcher.hanjotei_slot(&site, slot).await.unwrap(), "[]");
            // Allow for time spent reading the previous response after its send.
            assert!(before.elapsed() >= Duration::from_secs(3));
        }
        assert!(start.elapsed() >= Duration::from_secs(14));
        crate::test_http::check_with_slots(
            requests,
            &["/robots.txt", "/shows"],
            &["morning", "night", "itsuya"],
        );
    }

    #[test]
    fn only_five_reviewed_halls_and_their_dependencies_are_eligible() {
        let config: crate::config::Config =
            toml::from_str(include_str!("../../butai.toml")).unwrap();
        let mut halls = config
            .sites
            .values()
            .filter(|v| yoshimoto::matches(v))
            .cloned()
            .collect::<Vec<_>>();
        assert_eq!(halls.len(), 5);
        let feed = Url::parse("https://feed-api.yoshimoto.co.jp/synthetic").unwrap();
        let catalog = Fetcher::new(config.sites.values()).unwrap();
        for hall in &mut halls {
            assert!(hall.allows_fetch());
            hall.fetch_enabled = false;
            assert!(matches!(catalog.browser_host(hall, &feed), Err(Stop::Forbidden)));
            hall.fetch_enabled = true;
            assert!(yoshimoto::resource_origin(hall, &feed));
            assert!(yoshimoto::resource_origin(
                hall,
                &hall.schedule_url.join("/assets/js/schedule.js").unwrap()
            ));
        }
        let enabled = Fetcher::new(halls.iter()).unwrap();
        for hall in &halls {
            assert!(enabled.browser_host(hall, &feed).is_ok());
            assert!(enabled.host(hall, &feed).is_err());
            assert!(enabled.browser_host(hall, &hall.schedule_url).is_ok());
        }
        let direct = venue(feed.as_str());
        let misconfigured = Fetcher::new([&direct].into_iter()).unwrap();
        assert!(misconfigured.host(&direct, &feed).is_err());
        let mut linked = venue(feed.as_str());
        linked.coverage = Coverage::LinkOnly;
        let fetcher = Fetcher::new(halls.iter().chain([&linked])).unwrap();
        for hall in &halls {
            for target in [
                feed.as_str(),
                "http://feed-api.yoshimoto.co.jp/",
                "https://feed-api.yoshimoto.co.jp:444/",
                "https://feed-api.yoshimoto.co.jp.invalid/",
                "https://example.invalid/",
                "https://x.com/",
                "https://sub.sboticket.net/",
            ] {
                let url = Url::parse(target).unwrap();
                assert!(matches!(fetcher.browser_host(hall, &url), Err(Stop::Forbidden)));
            }
            for other in &halls {
                assert_eq!(
                    yoshimoto::resource_origin(hall, &other.schedule_url),
                    other.id == hall.id
                );
            }
            let mut changed = hall.clone();
            changed.schedule_url.set_path("/other/");
            assert!(!yoshimoto::matches(&changed));
        }
    }

    #[tokio::test]
    async fn browser_admission_shares_robots_and_host_cooldown_with_html() {
        let (site, requests) = server(vec![
            response(200, "User-agent: butai\nDisallow: /asset?private\nCrawl-delay: 3.5"),
            response(200, "public"),
        ])
        .await;
        let fetcher = Fetcher::new([&site].into_iter()).unwrap();
        let host = fetcher.host(&site, &site.schedule_url).unwrap();
        let private = site.schedule_url.join("/asset?private").unwrap();
        let start = Instant::now();
        assert!(matches!(
            Fetcher::admit_browser(&fetcher.client, host, &private).await,
            Err(Stop::Forbidden)
        ));
        let public = site.schedule_url.join("/asset?public").unwrap();
        let permit = Fetcher::admit_browser(&fetcher.client, host, &public)
            .await
            .unwrap();
        assert!(start.elapsed() >= Duration::from_millis(3500));
        assert!(host.try_lock().is_err());
        let release = Instant::now();
        drop(permit);
        fetcher
            .schedule(&site, site.schedule_url.clone())
            .await
            .unwrap();
        assert!(release.elapsed() >= Duration::from_millis(3500));
        // No direct request for either browser URL. The usual UA is checked on the socket.
        check_requests(requests, &["/robots.txt", "/shows"]);
    }

    #[tokio::test]
    async fn browser_workers_share_one_refused_policy_and_never_send_the_resource() {
        let (site, requests) = server(vec![response(403, "")]).await;
        let fetcher = Fetcher::new([&site].into_iter()).unwrap();
        let host = fetcher.host(&site, &site.schedule_url).unwrap();
        let attempts =
            (0..4).map(|_| Fetcher::admit_browser(&fetcher.client, host, &site.schedule_url));
        for result in futures::future::join_all(attempts).await {
            assert!(matches!(result, Err(Stop::Forbidden)));
        }
        check_requests(requests, &["/robots.txt"]);
    }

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
            response(501, ""),
            "HTTP/1.1 503 Busy\r\nRetry-After: 120\r\nContent-Length: 0\r\n\r\n".into(),
            redirect("/other"),
            response(200, "<html>not robots</html>"),
            "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: 0\r\n\r\n".into(),
            format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n", ROBOTS_LIMIT + 1),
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
    async fn transient_robots_errors_retry_once_and_share_the_final_result() {
        let cases = [
            (response(500, ""), response(403, ""), Stop::Forbidden),
            (
                response(502, ""),
                response(200, "User-agent: *\nDisallow: /shows"),
                Stop::Forbidden,
            ),
            (response(503, ""), response(503, ""), Stop::RobotsUnavailable),
            (response(504, ""), redirect("/other"), Stop::RobotsUnavailable),
            (String::new(), String::new(), Stop::RobotsUnavailable),
            (
                "HTTP/1.1 200 OK\r\nContent-Length: 20\r\n\r\nshort".into(),
                response(503, ""),
                Stop::RobotsUnavailable,
            ),
        ];
        futures::future::join_all(
            cases
                .into_iter()
                .map(|(first, second, expected)| async move {
                    let (site, requests) = server(vec![first, second]).await;
                    let fetcher = Fetcher::new([&site].into_iter()).unwrap();
                    let start = Instant::now();
                    let (a, b) = tokio::join!(
                        fetcher.schedule(&site, site.schedule_url.clone()),
                        fetcher.schedule(&site, site.schedule_url.clone())
                    );
                    assert_eq!(a.err(), Some(expected));
                    assert_eq!(b.err(), Some(expected));
                    assert!(start.elapsed() >= Duration::from_secs(3));
                    check_requests(requests, &["/robots.txt", "/robots.txt"]);
                }),
        )
        .await;
    }

    #[tokio::test]
    async fn recovered_robots_policy_applies_delay_before_only_one_schedule_fetch() {
        let (site, requests) = server(vec![
            response(503, ""),
            response(200, "User-agent: *\nCrawl-delay: 3.5"),
            response(200, "schedule"),
        ])
        .await;
        let fetcher = Fetcher::new([&site].into_iter()).unwrap();
        let start = Instant::now();
        let page = fetcher
            .schedule(&site, site.schedule_url.clone())
            .await
            .unwrap();
        assert_eq!(page.html, "schedule");
        assert!(start.elapsed() >= Duration::from_millis(6500));
        check_requests(requests, &["/robots.txt", "/robots.txt", "/shows"]);
    }

    #[tokio::test]
    async fn expired_rules_refresh_before_the_next_schedule() {
        let (site, requests) = server(vec![
            response(200, "User-agent: *\nDisallow: /shows"),
            response(503, ""),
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
        check_requests(requests, &["/robots.txt", "/robots.txt", "/robots.txt"]);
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
