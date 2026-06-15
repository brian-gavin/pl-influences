use std::collections::HashSet;

use scraper::ElementRef;

pub type LangSet = HashSet<Language>;

#[derive(Debug)]
pub struct Language {
    name: String,
    href: String,
    // title: String,
}

#[derive(Debug)]
pub struct LanguageInfluences {
    lang: Language,
    influenced_by: Vec<Language>,
    influenced: Vec<Language>,
}

impl Language {
    pub(crate) fn new(name: String, href: String) -> Language {
        Language { name, href }
    }

    pub(crate) fn new_element(el: ElementRef) -> Option<Language> {
        let href = el.attr("href")?;
        let title = el.attr("title")?;
        // TODO: might have to scrape a "category" page later on.
        let name = (href.starts_with("/wiki/") && !title.starts_with("Category:"))
            .then(|| el.text().collect::<String>())?;
        Some(Language {
            name,
            href: href.to_string(),
        })
    }

    pub(crate) fn name(&self) -> &str {
        &self.name
    }

    pub(crate) fn href(&self) -> &str {
        &self.href
    }
}

impl LanguageInfluences {
    pub(crate) fn new(
        lang: Language,
        influenced_by: Vec<Language>,
        influenced: Vec<Language>,
    ) -> LanguageInfluences {
        LanguageInfluences {
            lang,
            influenced_by,
            influenced,
        }
    }

    pub(crate) fn influenced_by(&self) -> &[Language] {
        &self.influenced_by
    }

    pub(crate) fn influenced(&self) -> &[Language] {
        &self.influenced
    }
}
