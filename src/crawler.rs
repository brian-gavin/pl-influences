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
    collections::{HashMap, HashSet},
    iter,
    sync::{
        Arc,
        atomic::{
            AtomicUsize,
            Ordering::{Acquire, SeqCst},
        },
    },
    thread,
    time::Duration,
};

use crossbeam::channel;
use itertools::Itertools;
use log::{debug, error, info, trace, warn};
use petgraph::graph::{DiGraph, NodeIndex};
use scraper::{Element, ElementRef, Html, Selector};

use crate::{
    client::Client,
    page::{CrawledPage, PageRef},
    token_bucket::TokenBucket,
};

const WIKI_URL: &str = "https://en.wikipedia.org";

/// This size obeys Website Rule 3 by keeping average requests per second below 20.
const TOKEN_BUCKET_SIZE: u32 = 20;
/// This size obeys Website Rule 3 by keeping concurrent requests below 10.
const N_THREADS: usize = 10;

pub struct Crawler {
    client: Arc<Client>,

    pending: HashSet<String>,
    crawled: iddqd::IdHashMap<CrawledPage>,

    // degree_limit is used for a debugging mode, to spawn a crawler that only crawls
    // up to limit degrees away from the root page.
    degree_limit: Option<usize>,
    count: Arc<AtomicUsize>,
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

    fn make(degree_limit: Option<usize>) -> reqwest::Result<Crawler> {
        Ok(Crawler {
            client: Arc::new(Client::new(TokenBucket::new(TOKEN_BUCKET_SIZE))?),
            pending: HashSet::new(),
            crawled: iddqd::IdHashMap::new(),
            degree_limit,
            count: Arc::new(AtomicUsize::new(0)),
        })
    }

    pub fn crawl_from(&mut self, root: PageRef) {
        let (handles, tx_ref, rx_crawled) = self.start_fetchers();
        tx_ref.send(root).unwrap();
        self.crawl_loop(tx_ref, rx_crawled);
        info!(
            "crawled {} pages (in {} requests)",
            self.crawled.len(),
            self.count.load(Acquire)
        );
        info!("joining fetchers");
        handles
            .into_iter()
            .filter_map(|h| h.join().err())
            .for_each(|e| {
                error!("fetcher panic: {:?}", e);
            });
    }

    fn crawl_loop(
        &mut self,
        tx_ref: channel::Sender<PageRef>,
        rx_crawled: channel::Receiver<reqwest::Result<CrawledPage>>,
    ) {
        info!("starting crawl loop");
        loop {
            let crawled = match rx_crawled.recv_timeout(Duration::from_millis(2000)) {
                Err(_) => {
                    warn!("hit crawler receive timeout, exiting loop");
                    break;
                }
                Ok(Err(e)) => {
                    error!("request error {}", e);
                    continue;
                }
                Ok(Ok(crawled)) => crawled,
            };
            self.process_crawled_page(&crawled);
            for page in crawled.pages_to_crawl() {
                trace!("checking page to crawl: {:?}", page);
                if self.should_skip_page(&page) {
                    continue;
                }
                let href = page.href().to_string();
                info!("crawl: {}", href);
                if let Err(_) = tx_ref.send(page) {
                    error!("crawler tx error, exiting loop");
                    break;
                }
                self.pending.insert(href);
            }
        }
        info!("nothing left to crawl, close tx and wait for fetches to finish");
        drop(tx_ref);
        for crawled in rx_crawled.iter() {
            let crawled = match crawled {
                Err(e) => {
                    error!("request error {}", e);
                    continue;
                }
                Ok(crawled) => crawled,
            };
            self.process_crawled_page(&crawled);
        }
        info!("done processing crawled pages");
    }

    fn process_crawled_page(&mut self, crawled: &CrawledPage) {
        self.pending.remove(crawled.href());
        if let Err(dup) = self.crawled.insert_unique(crawled.clone()) {
            warn!(
                "received crawled page {}, but it was already in the set",
                dup.new_item().href()
            );
        }
    }

    fn should_skip_page(&self, page: &PageRef) -> bool {
        if self.crawled.contains_key(page.href()) {
            debug!("skip {}: already crawled", page.href());
            return true;
        }
        if self.pending.contains(page.href()) {
            debug!("skip {}: pending", page.href());
            return true;
        }
        if self.exceeds_limit(page.degree()) {
            debug!("skip {}: degree {} past limit", page.href(), page.degree());
            return true;
        }
        false
    }

    fn start_fetchers(
        &self,
    ) -> (
        Vec<thread::JoinHandle<()>>,
        channel::Sender<PageRef>,
        channel::Receiver<reqwest::Result<CrawledPage>>,
    ) {
        info!("starting fetchers");
        let (tx_ref, rx_ref) = channel::unbounded();
        let (tx_crawled, rx_crawled) = channel::unbounded();
        let v = (0..N_THREADS)
            .map(|_| {
                let tx_crawled = tx_crawled.clone();
                let rx_ref = rx_ref.clone();
                let f = self.fetcher();
                thread::spawn(move || f.fetch_loop(tx_crawled, rx_ref))
            })
            .collect();
        return (v, tx_ref, rx_crawled);
    }

    fn fetcher(&self) -> Fetcher {
        Fetcher {
            client: self.client.clone(),
            count: self.count.clone(),
        }
    }

    pub fn fetch(&self, page: &PageRef) -> reqwest::Result<CrawledPage> {
        self.fetcher().fetch(page)
    }

    fn exceeds_limit(&self, degree: usize) -> bool {
        self.degree_limit
            .map(|limit| degree.ge(&limit))
            .unwrap_or(false)
    }

    pub fn graph(&self) -> DiGraph<PageRef, &str> {
        let mut g = DiGraph::new();
        let page_to_idx: HashMap<&str, NodeIndex> = HashMap::from_iter(
            self.crawled
                .iter()
                .flat_map(|crawled| {
                    iter::chain(
                        iter::once(crawled.page_ref()),
                        crawled
                            .influenced()
                            .iter()
                            .chain(crawled.influenced_by().iter()),
                    )
                })
                .unique_by(|p| p.href())
                .map(|page| (page.href(), g.add_node(page.clone()))),
        );
        // map the crawled page to edges in the influenced-by graph
        // A -> B if A influnced B.
        // So, for page A with influenced(B, C) and influenced_by(D),
        // we will map to (A, B), (A,C), (D, A)
        g.extend_with_edges(self.crawled.iter().flat_map(|crawled| {
            iter::chain(
                crawled.influenced().iter().map(|influenced| {
                    (
                        *page_to_idx.get(crawled.href()).unwrap(),
                        *page_to_idx.get(influenced.href()).unwrap(),
                    )
                }),
                crawled.influenced_by().iter().map(|influenced_by| {
                    (
                        *page_to_idx.get(influenced_by.href()).unwrap(),
                        *page_to_idx.get(crawled.href()).unwrap(),
                    )
                }),
            )
        }));
        g
    }
}

struct Fetcher {
    client: Arc<Client>,
    count: Arc<AtomicUsize>,
}

impl Fetcher {
    fn fetch_loop(
        self,
        tx: channel::Sender<reqwest::Result<CrawledPage>>,
        rx: channel::Receiver<PageRef>,
    ) {
        debug!("spawn a thread");
        for page in rx.iter() {
            let crawled = self.fetch(&page).inspect(|crawled| {
                trace!("fetched: {:?}", &crawled);
                self.count.fetch_add(1, SeqCst);
            });
            if let Err(_) = tx.send(crawled) {
                info!("fetcher exiting: tx closed");
                return;
            };
        }
        info!("fetcher exiting: rx closed");
    }

    fn fetch(&self, page: &PageRef) -> reqwest::Result<CrawledPage> {
        let url = url(page.href());
        debug!("fetching {}", url);
        let req = self.client.get(&url).build()?;
        let res = self.client.execute(req)?;
        debug!("res {}: {}", res.url(), res.status());
        let doc = Html::parse_document(&res.text()?);

        let sel_th = Selector::parse(".infobox-header").expect("error parsing selector");
        let sel = Selector::parse("a").expect("error parsing selector");

        let mut influence_ths = select_influence_table_headers(&sel_th, &doc);

        let new_page_degree = page.degree() + 1;
        let influenced_by = influence_ths
            .next()
            .and_then(|th| select_page_refs_from_th(new_page_degree, &sel, th))
            .unwrap_or_default();

        let influenced = influence_ths
            .next()
            .and_then(|th| select_page_refs_from_th(new_page_degree, &sel, th))
            .unwrap_or_default();

        Ok(CrawledPage::new(page.clone(), influenced_by, influenced))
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

fn select_page_refs_from_th(
    new_page_degree: usize,
    sel: &Selector,
    th: ElementRef<'_>,
) -> Option<Vec<PageRef>> {
    th.parent_element()
        .and_then(|el| el.next_sibling_element())
        .map(|el| {
            el.select(&sel)
                .filter_map(|el| PageRef::new_element(new_page_degree, el))
        })
        .map(|it| it.collect::<Vec<_>>())
}
