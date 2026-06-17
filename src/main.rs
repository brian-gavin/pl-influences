use std::env;

use pl_family_tree::{Crawler, Language, pretty_print};

const HREF_RS: &str = "/wiki/Rust_(programming_language)";
const HREF_C: &str = "/wiki/C_(programming_language)";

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
            let root = Language::new("Rust".to_string(), HREF_RS.to_string());
            crawler.start_with_root(root);
        }
        None => {
            let crawler = Crawler::new().expect("error creating client");
            demo(crawler);
        }
    }
}

fn demo(crawler: Crawler) {
    for (name, href) in [("Rust", HREF_RS), ("C", HREF_C)] {
        let lang = Language::new(name.to_string(), href.to_string());
        let influences = crawler
            .fetch(&lang)
            .expect("error fetching lang influences");
        pretty_print(std::io::stdout().lock(), &lang, &influences).unwrap();
    }
}
