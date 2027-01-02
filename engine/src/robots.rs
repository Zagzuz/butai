use std::time::Duration;

use crab_robots::Robots;
use url::{Position, Url};

const AGENT: &str = "butai";

#[derive(Default)]
pub struct Policy {
    rules: Robots,
    pub delay: Duration,
}

impl Policy {
    // Umeda pads ASCII directives with Shift JIS full-width spaces before
    // Japanese comments. Reject any other non-UTF-8 bytes in a directive.
    pub fn umegei(body: &[u8]) -> Option<Self> {
        let mut core = Vec::new();
        for line in body.split(|b| matches!(b, b'\n' | b'\r')) {
            let mut directive = line.split(|b| *b == b'#').next()?.trim_ascii_end();
            while let Some(prefix) = directive.strip_suffix(b"\x81@") {
                directive = prefix.trim_ascii_end();
            }
            core.extend_from_slice(directive);
            core.push(b'\n');
        }
        Self::parse(&core)
    }

    pub fn allows(&self, url: &Url) -> bool {
        let path = &url[Position::BeforePath..Position::AfterQuery];
        self.rules.applied(AGENT).allows(&normalize(path))
    }

    /// Validate before handing path matching to crab-robots. Crawl-delay is
    /// an extension, so retain the largest relevant value, including '*'.
    pub fn parse(body: &[u8]) -> Option<Self> {
        let text = std::str::from_utf8(body)
            .ok()?
            .trim_start_matches('\u{feff}');
        let mut core = String::new();
        let mut delay = Duration::ZERO;
        let mut in_group = false;
        let mut applicable = false;
        let mut has_rules = false;
        let mut unknown_directive = false;

        for line in text.split(['\r', '\n']) {
            let line = line.split('#').next()?.trim();
            if line.is_empty() {
                continue;
            }
            let (key, value) = line.split_once(':')?;
            let value = value.trim();
            match key.trim().to_ascii_lowercase().as_str() {
                "user-agent" => {
                    if value.is_empty() {
                        return None;
                    }
                    if has_rules {
                        applicable = false;
                        has_rules = false;
                    }
                    in_group = true;
                    applicable |= value == "*" || value.eq_ignore_ascii_case(AGENT);
                    core.push_str(line);
                }
                "allow" | "disallow" if in_group => {
                    if !value.is_empty() && !value.starts_with(['/', '*']) {
                        return None;
                    }
                    has_rules = true;
                    core.push_str(key.trim());
                    core.push(':');
                    core.push_str(&normalize(value).replace(' ', "%20"));
                }
                "crawl-delay" if in_group => {
                    has_rules = true;
                    // End an agent list even if delay was its only directive.
                    core.push_str("Disallow:");
                    if applicable {
                        let seconds = value.parse::<f64>().ok()?;
                        if !(0.0..=86400.0).contains(&seconds) {
                            return None;
                        }
                        delay = delay.max(Duration::from_secs_f64(seconds));
                    }
                }
                "allow" | "disallow" | "crawl-delay" => return None,
                "sitemap" => continue,
                _ => {
                    unknown_directive = true;
                    continue;
                }
            }
            core.push('\n');
        }
        if !in_group && unknown_directive {
            return None;
        }
        Some(Self {
            rules: Robots::from(core.as_str()),
            delay,
        })
    }
}

// Decode only unreserved ASCII. Escaped '/', '*' and '$' must stay literal.
fn normalize(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars();
    while let Some(c) = chars.next() {
        if c == '%'
            && let Some(pair) = chars.as_str().get(..2)
            && pair.bytes().all(|b| b.is_ascii_hexdigit())
            && let Ok(byte) = u8::from_str_radix(pair, 16)
            && (byte.is_ascii_alphanumeric() || b"-._~".contains(&byte))
        {
            chars.nth(1);
            out.push(char::from(byte));
        } else {
            out.push(c);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_specific_and_repeated_groups_paths_and_queries() {
        let policy = Policy::parse(
            b"\xef\xbb\xbfUser-agent: *\r\nDisallow: /\nCrawl-delay: 5\n\
            User-agent: Other\nCrawl-delay: 90\n\
            User-agent: OTHER2\nUser-agent: BuTai\nDisallow: /shows\nCrawl-Delay: 7.5 # seconds\n\
            User-agent: butai\nAllow: /shows/open\nDisallow: /*?private=*$\n\
            Disallow: /tie\nAllow: /tie\nDisallow: /exact$\n",
        )
        .unwrap();
        assert_eq!(policy.delay, Duration::from_millis(7500));
        for (path, allowed) in [
            ("/", true),
            ("/shows", false),
            ("/%73hows", false),
            ("/shows/open/1", true),
            ("/abc?private=1", false),
            ("/tie", true),
            ("/exact#anchor", false),
            ("/exactly", true),
        ] {
            assert_eq!(
                policy.allows(&Url::parse(&format!("https://test.invalid{path}")).unwrap()),
                allowed,
                "{path}"
            );
        }
    }

    #[test]
    fn legacy_padding_preserves_umegei_exclusions() {
        let p = Policy::umegei(
            b"User-agent: *\r\nDisallow: /dantai/\x81@ \x81@ # \x82\xcd\nDisallow: /mailmaga/\x81@",
        )
        .unwrap();
        for (path, allowed) in [
            ("dantai/a", false),
            ("mailmaga/", false),
            ("system/schedules/", true),
        ] {
            assert_eq!(
                p.allows(&Url::parse(&format!("https://www.umegei.com/{path}")).unwrap()),
                allowed
            );
        }
        assert!(Policy::umegei(b"User-agent: *\nDisallow: /\xff").is_none());
    }

    #[test]
    fn wildcard_and_unicode_paths() {
        let policy =
            Policy::parse("User-Agent: *\rDisallow: /演目\rCrawl-delay: 6".as_bytes()).unwrap();
        assert!(!policy.allows(&Url::parse("https://test.invalid/演目").unwrap()));
        assert_eq!(policy.delay, Duration::from_secs(6));
    }

    #[test]
    fn distinguishes_empty_from_invalid() {
        for body in [
            "",
            "# no rules",
            "User-agent: *\nDisallow:",
            "Sitemap: https://test.invalid/",
        ] {
            assert!(Policy::parse(body.as_bytes()).is_some());
        }
        for body in [
            "<html>error</html>",
            "Disallow: /",
            "User-agent: *\nCrawl-delay: NaN",
            "User-agent: *\nCrawl-delay: 86401",
            "User-agent: *\nDisallow /",
            "User-agent: *\nDisallow: private",
        ] {
            assert!(Policy::parse(body.as_bytes()).is_none());
        }
        assert!(Policy::parse(&[0xff]).is_none());
    }
}
