//! Inspect only the current performance block. Never follow a link or
//! infer an event URL from a seller's code or from adjacent performances.
use std::sync::LazyLock;

use common::sellers::{Sellers, direct};
use html_scraper::ElementRef;
use regex::Regex;
use url::Url;

use super::{LINK, element_text};

pub(super) fn capture(card: ElementRef<'_>) -> Sellers {
    let mut sellers = Sellers::default();
    for a in std::iter::once(card).chain(card.select(&LINK)) {
        if sellers.links.len() == Sellers::LIMIT {
            break;
        }
        let Some(href) = a.attr("href").map(str::trim) else {
            continue;
        };
        let url = if href.starts_with("//") {
            Url::parse(&format!("https:{href}"))
        } else {
            Url::parse(href)
        };
        if let Ok(url) = url
            && direct(&url)
            && !sellers.links.contains(&url)
        {
            sellers.links.push(url);
        }
    }
    static CODE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)([pl])\s*コード[\s:：】〕）)\]]*([0-9]{3}\s*[-‐‑–−ー]?\s*[0-9]{2,3})")
            .unwrap()
    });
    let Some(text) = element_text(card) else {
        return sellers;
    };
    let text: String = text
        .chars()
        .map(|c| match c {
            '！'..='～' => char::from_u32(c as u32 - 0xfee0).unwrap(),
            _ => c,
        })
        .collect();
    for parts in CODE.captures_iter(&text) {
        // Adjacent inline spans can join the next label to the last digit.
        if text[parts.get(0).unwrap().end()..].starts_with(|c: char| c.is_ascii_digit()) {
            continue;
        }
        let code: String = parts[2].chars().filter(char::is_ascii_digit).collect();
        let (list, len) = if parts[1].eq_ignore_ascii_case("P") {
            (&mut sellers.p_codes, 6)
        } else {
            (&mut sellers.l_codes, 5)
        };
        if code.len() == len && list.len() < Sellers::LIMIT && !list.contains(&code) {
            list.push(code);
        }
    }
    sellers
}

#[cfg(test)]
mod tests {
    use super::*;
    use html_scraper::Html;

    #[test]
    fn ignore_spoofs_homepages_scripts_malformed_codes_and_excess_links() {
        let bad = r#"<a href="https://pia.jp.invalid/item"></a><a href="https://notpia.jp/item"></a>
            <a href="javascript:location='https://eplus.jp/show'"></a><a href="https://l-tike.com/"></a>
            <a href="https://user@eplus.jp/item"></a><a href="https://pia.jp:9000/item"></a>
            <a href="https://pia.jp@else.invalid/item"></a><a href="ftp://eplus.jp/item"></a>
            <style>Lコード:12345</style><p>Pコード:12345 Lコード:123456 Pコード:123-4567</p>"#;
        assert!(capture(Html::parse_fragment(bad).root_element()).is_empty());
        let html = (0..20)
            .map(|n| format!(r#"<a href="https://pia.jp/{n}">Pコード:123-{n:03}</a> "#))
            .collect::<String>();
        let offers = capture(Html::parse_fragment(&html).root_element());
        assert_eq!(offers.links.len(), Sellers::LIMIT);
        assert_eq!(offers.p_codes.len(), Sellers::LIMIT);
        assert!(offers.valid());
    }
}
