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
    hash::Hash,
    iter,
    sync::{
        Arc,
        atomic::{
            AtomicUsize,
            Ordering::{Acquire, SeqCst},
        },
        mpsc,
    },
    time::Duration,
};

use log::{debug, info, trace, warn};
use petgraph::graph::{DiGraph, NodeIndex};
use scraper::{Element, ElementRef, Html, Selector};
use threadpool::ThreadPool;

use crate::{
    client::Client,
    page::{CrawledPage, PageRef},
    token_bucket::TokenBucket,
};

const WIKI_URL: &str = "https://en.wikipedia.org";

/// This size obeys Website Rule 3 by keeping average requests per second below 20.
const TOKEN_BUCKET_SIZE: u32 = 20;
/// This size obeys Website Rule 3 by keeping concurrent requests below 10.
const THREAD_POOL_SIZE: usize = 10;

pub struct Crawler {
    pool: ThreadPool,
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
            pool: ThreadPool::new(THREAD_POOL_SIZE),
            client: Arc::new(Client::new(TokenBucket::new(TOKEN_BUCKET_SIZE))?),
            pending: HashSet::new(),
            crawled: iddqd::IdHashMap::new(),
            degree_limit,
            count: Arc::new(AtomicUsize::new(0)),
        })
    }

    pub fn crawl_from(&mut self, root: PageRef) {
        self.crawl_loop(root);
        info!(
            "crawled {} pages (in {} requests).",
            self.crawled.len(),
            self.count.load(Acquire)
        );
    }

    fn crawl_loop(&mut self, root_page: PageRef) {
        let (tx, rx) = mpsc::channel();
        self.worker().work(tx.clone(), root_page);
        loop {
            let Ok(crawled) = rx.recv_timeout(Duration::from_secs(5)) else {
                info!("hit recv timeout. check pool is still active.");
                if self.pool.active_count() == 0 {
                    info!("pool inactive. exit.");
                    return;
                }
                info!("pool active.");
                continue;
            };
            self.pending.remove(crawled.href());
            if let Err(dup) = self.crawled.insert_unique(crawled.clone()) {
                warn!(
                    "received crawled page {}, but it was already in the set.",
                    dup.new_item().href()
                );
            }
            for page in crawled.pages_to_crawl() {
                debug!("rx: {}", page.href());
                if self.crawled.contains_key(page.href()) {
                    debug!("skip {}: already crawled.", page.href());
                    continue;
                }
                if self.pending.contains(page.href()) {
                    debug!("skip {}: pending.", page.href());
                    continue;
                }
                if self.exceeds_limit(page.degree()) {
                    debug!("{}: degree {} past limit.", page.href(), page.degree());
                    continue;
                }
                info!("crawl: {}", page.href());
                self.pending.insert(page.href().to_string());
                let worker = self.worker();
                let tx = tx.clone();
                self.pool.execute(move || worker.work(tx, page))
            }
        }
    }

    fn worker(&self) -> CrawlerWorker {
        CrawlerWorker {
            client: self.client.clone(),
            count: self.count.clone(),
        }
    }

    pub fn fetch(&self, page: &PageRef) -> reqwest::Result<CrawledPage> {
        self.worker().fetch(page)
    }

    fn exceeds_limit(&self, degree: usize) -> bool {
        self.degree_limit
            .map(|limit| degree.ge(&limit))
            .unwrap_or(false)
    }

    pub fn graph(&self) -> DiGraph<PageRef, ()> {
        let mut g = DiGraph::new();
        let mut page_to_idx: HashMap<&PageRef, Option<NodeIndex>> = HashMap::from_iter(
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
                .map(|page| (page, None)),
        );
        page_to_idx.iter_mut().for_each(|(page, idx)| {
            *idx = Some(g.add_node((*page).clone()));
        });
        // map the crawled page to edges in the influenced-by graph
        // A -> B if A influnced B.
        // So, for page A with influenced(B) and influenced_by(D),
        // we will map to (A, B), (D, A)
        g.extend_with_edges(self.crawled.iter().flat_map(|crawled| {
            iter::chain(
                crawled.influenced().iter().map(|influenced| {
                    (
                        page_to_idx.get(crawled.page_ref()).unwrap().unwrap(),
                        page_to_idx.get(influenced).unwrap().unwrap(),
                    )
                }),
                crawled.influenced_by().iter().map(|influenced_by| {
                    (
                        page_to_idx.get(influenced_by).unwrap().unwrap(),
                        page_to_idx.get(crawled.page_ref()).unwrap().unwrap(),
                    )
                }),
            )
        }));
        g
    }
}

impl Drop for Crawler {
    fn drop(&mut self) {
        self.pool.join();
    }
}

struct CrawlerWorker {
    client: Arc<Client>,
    count: Arc<AtomicUsize>,
}

impl CrawlerWorker {
    fn work(self, tx: mpsc::Sender<CrawledPage>, page: PageRef) {
        debug!("spawn a thread for {}", page.href());
        if let Ok(crawled) = self.fetch(&page) {
            trace!("fetched: {:?}", &crawled);
            self.count.fetch_add(1, SeqCst);
            if let Err(e) = tx.send(crawled) {
                info!("crawler worker exiting: send failed: {}", e);
                return;
            };
        }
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
