use iddqd::id_upcast;
use scraper::ElementRef;
use serde::{Deserialize, Serialize};
use std::fmt::Display;

/// PageRef represents a reference to a page, parsed from <a></a> elements.
#[derive(Clone, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct PageRef {
    pub(crate) name: String,
    pub(crate) href: String,
    // title: String,
    pub(crate) degree: usize,
}

impl PageRef {
    pub fn new_root(name: String, href: String) -> PageRef {
        PageRef {
            name,
            href,
            degree: 0,
        }
    }

    pub(crate) fn new_element(degree: usize, el: ElementRef) -> Option<PageRef> {
        let href = el.attr("href")?.to_string();
        let title = el.attr("title")?;
        // TODO: might have to scrape a "category" page later on.
        let name = (href.starts_with("/wiki/") && !title.starts_with("Category:"))
            .then(|| el.text().collect::<String>())?;
        Some(PageRef { name, href, degree })
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn href(&self) -> &str {
        &self.href
    }

    pub fn degree(&self) -> usize {
        self.degree
    }
}

impl Display for PageRef {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.name())
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CrawledPage {
    pref: PageRef,
    influenced_by: Vec<PageRef>,
    influenced: Vec<PageRef>,
}

impl CrawledPage {
    pub(crate) fn new(
        pref: PageRef,
        influenced_by: Vec<PageRef>,
        influenced: Vec<PageRef>,
    ) -> CrawledPage {
        CrawledPage {
            pref,
            influenced_by,
            influenced,
        }
    }

    pub fn page_ref(&self) -> &PageRef {
        &self.pref
    }

    pub fn href(&self) -> &str {
        self.pref.href()
    }

    pub fn degree(&self) -> usize {
        self.pref.degree()
    }

    pub fn influenced_by(&self) -> &[PageRef] {
        &self.influenced_by
    }

    pub fn influenced(&self) -> &[PageRef] {
        &self.influenced
    }

    pub fn pages_to_crawl(&self) -> impl Iterator<Item = PageRef> {
        self.influenced()
            .iter()
            .chain(self.influenced_by().iter())
            .cloned()
    }
}

impl iddqd::IdHashItem for CrawledPage {
    type Key<'a>
        = &'a str
    where
        Self: 'a;

    fn key(&self) -> Self::Key<'_> {
        self.href()
    }

    id_upcast!();
}

/// pretty prints a language and its influences, in the following format:
///
/// ```raw
/// Rust
/// INFLUENCED BY:
///    Alef, BETA, CLU, C#, C++, Cyclone, Elm, Erlang, Haskell, Hermes, Limbo, Mesa, Napier, Newsqueak, NIL, OCaml, Ruby, Sather, Scheme, Standard ML, Swift
/// INFLUENCED:
///    Idris, PHP, Project Verona, SPARK, Swift, V, Zig, Gleam
/// ```
impl Display for CrawledPage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        writeln!(f, "\n{} ({})", self.pref.name, self.pref.href)?;
        writeln!(f, "INFLUENCED BY:")?;
        writeln!(
            f,
            "   {}",
            self.influenced_by
                .iter()
                .map(|l| l.name())
                .collect::<Vec<_>>()
                .join(", ")
        )?;
        writeln!(f, "INFLUENCED:")?;
        write!(
            f,
            "   {}",
            self.influenced
                .iter()
                .map(|l| l.name())
                .collect::<Vec<_>>()
                .join(", ")
        )
    }
}
