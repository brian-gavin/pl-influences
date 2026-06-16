use reqwest::blocking::{Client, ClientBuilder, Request, Response};
use scraper::{Element, ElementRef, Html, Selector};

use crate::{
    langraph::{Language, LanguageInfluences},
    token_bucket::TokenBucket,
};

const USER_AGENT: &str = "PLFTBot/0.1 (https://github.com/brian-gavin/pl-family-tree/; bgavin1996@gmail.com) pl-family-tree/0.1 reqwest/0.13.4";
const WIKI_URL: &str = "https://en.wikipedia.org";

pub struct Crawler {
    client: Client,
    token_bucket: TokenBucket,
}

fn url(href: &str) -> String {
    [WIKI_URL, href].join("")
}

impl Crawler {
    pub fn new() -> reqwest::Result<Crawler> {
        let client = ClientBuilder::new().user_agent(USER_AGENT).build()?;
        Ok(Crawler {
            client,
            token_bucket: TokenBucket::new(10),
        })
    }

    pub fn fetch(&self, lang: Language) -> reqwest::Result<LanguageInfluences> {
        let req = self.client.get(url(lang.href())).build()?;
        let text = self.execute(req)?.text()?;
        let doc = Html::parse_document(&text);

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

        Ok(LanguageInfluences::new(lang, influenced_by, influenced))
    }

    fn execute(&self, req: Request) -> reqwest::Result<Response> {
        self.token_bucket.consume_token();
        self.client.execute(req)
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
