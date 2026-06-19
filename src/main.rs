use std::env;

use petgraph::dot::{Config, Dot, RankDir};
use pl_family_tree::{Crawler, PageRef};

const VAR_LIMIT: &str = "PLFT_CRAWLER_DEGREE_LIMIT";

fn main() {
    env_logger::init();
    let limit = match env::var(VAR_LIMIT) {
        Ok(limit) => {
            eprintln!("{} set as {}. crawling.", VAR_LIMIT, limit);
            Some(limit.parse().unwrap())
        }
        Err(e) => {
            eprintln!("{} not set: {}. running in demo mode.", VAR_LIMIT, e);
            None
        }
    };
    match limit {
        Some(limit) => {
            let mut crawler = Crawler::new_with_limit(limit).expect("error creating crawler");
            let root = PageRef::new_root("Rust".to_string(), HREF_RS.to_string());
            crawler.crawl_from(root);
            let g = crawler.graph();
            println!(
                "{}",
                Dot::with_attr_getters(
                    &g,
                    &[Config::EdgeNoLabel, Config::RankDir(RankDir::LR)],
                    &|_, _| Default::default(),
                    &|_, (_, n)| format!(r#"URL="{}{}""#, "https://en.wikipedia.org", n.href()),
                )
            );
        }
        None => {
            let crawler = Crawler::new().expect("error creating client");
            demo(crawler);
        }
    }
}

const HREF_RS: &str = "/wiki/Rust_(programming_language)";
const HREF_C: &str = "/wiki/C_(programming_language)";
const HREF_HS: &str = "/wiki/Haskell";
const HREF_PS: &str = "/wiki/Pascal_(programming_language)";

fn demo(crawler: Crawler) {
    // Pages with intesesting influence,influenced-by sections that have parsing enhancements that are TODO.
    // also, Rust, the root page.
    const INTERESTING_PAGES: [(&str, &str); 4] = [
        ("Rust", HREF_RS),
        ("C", HREF_C),
        ("Haskell", HREF_HS),
        ("Pascal", HREF_PS),
    ];
    for (name, href) in INTERESTING_PAGES {
        let lang = PageRef::new_root(name.to_string(), href.to_string());
        let influences = crawler
            .fetch(&lang)
            .expect("error fetching lang influences");
        println!("{}", &influences);
    }
}
