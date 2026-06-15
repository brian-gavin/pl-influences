//! Wikipedia website bot rules, per: https://wikitech.wikimedia.org/wiki/Robot_policy
//!
//! 1. Always crawl the website via the /wiki/Article_name URLs, with no query parameters.
//! This will ensure that if the content is CDN-cached, you’ll get a faster response allowing you to
//! crawl the site faster and more efficiently.
//!
//! 2. If you're making read requests, do not emulate a browser - do not store cookies or execute javascript,
//! unless you're not crawling the sites at high volume (so, more than 5 requests per second).
//!
//! 3. Assuming you are following all of our best practices ideally, still ensure that the maximum concurrent
//! number of requests is fewer than 10 overall, and keep the average requests per second below 20.
//!
//! 4. Avoid accessing content that is not current, or via non-canonical URLs:
//! do not crawl the site using the oldId or curid parameters, and only use the /wiki/Title format URLs.

mod crawler;
mod langraph;

use crate::{crawler::Crawler, langraph::Language};

pub fn demo(name: &str, href: &str) {
    let lang = Language::new(name.to_string(), href.to_string());
    let crawler = Crawler::new().expect("error creating client");
    let lang_influences = crawler.fetch(lang).expect("error fetching lang influences");
    println!("INFLUENCED BY:");
    println!(
        "   {}",
        lang_influences
            .influenced_by()
            .iter()
            .map(|l| l.name())
            .collect::<Vec<_>>()
            .join(", ")
    );
    println!("INFLUENCED:");
    println!(
        "   {}",
        lang_influences
            .influenced()
            .iter()
            .map(|l| l.name())
            .collect::<Vec<_>>()
            .join(", ")
    );
}
