//! Crawler obeys the Wikipedia website bot rules, per: https://wikitech.wikimedia.org/wiki/Robot_policy
//!
//! General rules:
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
//!
//! Website rules:
//!
//! 1. Always crawl the website via the /wiki/Article_name URLs, with no query parameters.
//! This will ensure that if the content is CDN-cached, you’ll get a faster response allowing you to crawl
//! the site faster and more efficiently.
//!
//! 2. If you're making read requests, do not emulate a browser - do not store cookies or execute javascript,
//! unless you're not crawling the sites at high volume (so, more than 5 requests per second).
//!
//! 3. Assuming you are following all of our best practices ideally, still ensure that the maximum concurrent
//! number of requests is fewer than 10 overall, and keep the average requests per second below 20.
//!
//! 4. Avoid accessing content that is not current, or via non-canonical URLs: do not crawl the site using the
//! oldId or curid parameters, and only use the /wiki/Title format URLs.

use std::{
    iter,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering::SeqCst},
        mpsc,
    },
    time::Duration,
};

use log::{debug, info};
use reqwest::{
    StatusCode,
    blocking::{Client, ClientBuilder, Request, Response},
};
use scraper::{Element, ElementRef, Html, Selector};
use threadpool::ThreadPool;

use crate::{
    langraph::{LangSet, Language, LanguageInfluences},
    pretty_print,
    token_bucket::TokenBucket,
};

const USER_AGENT: &str = "PLFTBot/0.1 (https://github.com/brian-gavin/pl-family-tree/; bgavin1996@gmail.com) pl-family-tree/0.1 reqwest/0.13.4";
const WIKI_URL: &str = "https://en.wikipedia.org";
/// This size obeys Website Rule 3 by keeping average requests per second below 20.
const TOKEN_BUCKET_SIZE: u32 = 20;
/// This size obeys Website Rule 3 by keeping concurrent requests below 10.
const THREAD_POOL_SIZE: usize = 10;

pub struct Crawler {
    pool: ThreadPool,
    client: Arc<CrawlerClient>,
    crawled: LangSet,

    // degree_limit is used for a debugging mode, to spawn a crawler that only crawls
    // up to limit degrees away from the root page.
    degree_limit: Option<usize>,
    count: Arc<AtomicUsize>,
}

struct LanguagePage {
    degree: usize,
    lang: Language,
}

fn url(href: &str) -> String {
    [WIKI_URL, href].join("")
}

impl Crawler {
    pub fn new() -> reqwest::Result<Crawler> {
        Crawler::make(None)
    }

    pub fn new_with_limit(limit: usize) -> reqwest::Result<Crawler> {
        Crawler::make(Some(limit))
    }

    fn make(limit: Option<usize>) -> reqwest::Result<Crawler> {
        let client = ClientBuilder::new().user_agent(USER_AGENT).build()?;
        Ok(Crawler {
            pool: ThreadPool::new(THREAD_POOL_SIZE),
            client: Arc::new(CrawlerClient {
                client,
                token_bucket: TokenBucket::new(TOKEN_BUCKET_SIZE),
            }),
            crawled: LangSet::new(),
            degree_limit: limit,
            count: Arc::new(AtomicUsize::new(0)),
        })
    }

    pub fn start_with_root(&mut self, lang: Language) {
        let (tx, rx) = mpsc::channel();
        tx.send(LanguagePage { degree: 0, lang }).unwrap();
        loop {
            let Ok(page) = rx.recv_timeout(Duration::from_secs(5)) else {
                info!("hit recv timeout. check pool is still active.");
                if self.pool.active_count() == 0 {
                    info!("pool inactive. exit.");
                    return;
                }
                info!("pool working.");
                continue;
            };
            info!("rx: {}", page.lang.href());
            if self.crawled.contains(&page.lang) {
                debug!("skip {}: already crawled.", page.lang.href());
                continue;
            }
            self.crawled.insert(page.lang.clone());
            if limit_reached(self.degree_limit, page.degree) {
                debug!("{}: past degree limit of {}", page.lang.href(), page.degree);
                continue;
            }
            let worker = CrawlerWorker {
                tx: tx.clone(),
                page,
                client: self.client.clone(),
                count: self.count.clone(),
                // limit: self.degree_limit,
            };
            self.pool.execute(move || worker.work())
        }
    }

    pub fn fetch(&self, lang: &Language) -> reqwest::Result<LanguageInfluences> {
        self.client.fetch(lang)
    }
}

impl Drop for Crawler {
    fn drop(&mut self) {
        self.pool.join();
    }
}

struct CrawlerWorker {
    tx: mpsc::Sender<LanguagePage>,
    page: LanguagePage,
    client: Arc<CrawlerClient>,
    count: Arc<AtomicUsize>,
    // limit: Option<usize>,
}

impl CrawlerWorker {
    fn work(self) {
        debug!("spawn a thread for {}", self.page.lang.href());
        if let Ok(influences) = self.client.fetch(&self.page.lang) {
            pretty_print(std::io::stdout().lock(), &self.page.lang, &influences).unwrap();
            self.count.fetch_add(1, SeqCst);
            for lang in iter::chain(
                influences.influenced.into_iter(),
                influences.influenced_by.into_iter(),
            ) {
                debug!("fetcher: send {}", lang.href());
                if let Err(e) = self.tx.send(LanguagePage {
                    degree: self.page.degree + 1,
                    lang,
                }) {
                    info!("crawler worker exiting: send failed: {}", e);
                    return;
                };
            }
        }
    }
}

struct CrawlerClient {
    client: Client,
    token_bucket: TokenBucket,
}

impl CrawlerClient {
    fn fetch(&self, lang: &Language) -> reqwest::Result<LanguageInfluences> {
        let url = url(lang.href());
        debug!("fetching {}", url);
        let req = self.client.get(&url).build()?;
        let res = self.execute(req)?;
        debug!("res {}: {}", res.url(), res.status());
        let doc = Html::parse_document(&res.text()?);

        let sel_th = Selector::parse(".infobox-header").expect("error parsing selector");
        let sel = Selector::parse("a").expect("error parsing selector");

        let mut influence_ths = select_influence_table_headers(&sel_th, &doc);

        let influenced_by = influence_ths
            .next()
            .and_then(|th| select_languages_from_th(&sel, th))
            .unwrap_or_default();

        let influenced = influence_ths
            .next()
            .and_then(|th| select_languages_from_th(&sel, th))
            .unwrap_or_default();

        Ok(LanguageInfluences {
            influenced_by,
            influenced,
        })
    }

    fn execute(&self, req: Request) -> reqwest::Result<Response> {
        loop {
            self.token_bucket.consume_token();
            let res = self.client.execute(req)?;
            match res.status() {
                StatusCode::TOO_MANY_REQUESTS => todo!("got throttled. sorry!"),
                _ => return Ok(res),
            }
        }
    }
}

fn select_influence_table_headers<'d, 's>(
    sel_th: &'s Selector,
    doc: &'d Html,
) -> impl Iterator<Item = ElementRef<'d>> {
    doc.select(&sel_th).filter(|el| {
        let inner = el.inner_html();
        inner == "Influenced by" || inner == "Influenced"
    })
}

fn select_languages_from_th(sel: &Selector, th: ElementRef<'_>) -> Option<Vec<Language>> {
    th.parent_element()
        .and_then(|el| el.next_sibling_element())
        .map(|el| el.select(&sel).filter_map(|el| Language::new_element(el)))
        .map(|it| it.collect::<Vec<_>>())
}

/// returns true if limit = Some(x) and count >= x.
fn limit_reached(limit: Option<usize>, count: usize) -> bool {
    limit.map(|limit| count.ge(&limit)).unwrap_or(false)
}
