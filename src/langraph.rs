use std::collections::HashSet;

use scraper::ElementRef;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Language {
    name: String,
    href: String,
    // title: String,
}

#[derive(Clone, Debug)]
pub struct Influences {
    pub(crate) influenced_by: Vec<Language>,
    pub(crate) influenced: Vec<Language>,
}

#[derive(Clone, Debug)]
pub(crate) struct LanguageInfluences {
    lang: Language,
    influences: Influences,
}

impl Language {
    pub fn new(name: String, href: String) -> Language {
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

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn href(&self) -> &str {
        &self.href
    }
}

pub type LangSet = HashSet<Language>;

use std::io;

/// pretty prints a language and its influences, in the following format:
///
/// ```raw
/// Rust
/// INFLUENCED BY:
///    Alef, BETA, CLU, C#, C++, Cyclone, Elm, Erlang, Haskell, Hermes, Limbo, Mesa, Napier, Newsqueak, NIL, OCaml, Ruby, Sather, Scheme, Standard ML, Swift
/// INFLUENCED:
///    Idris, PHP, Project Verona, SPARK, Swift, V, Zig, Gleam
/// ```
pub fn pretty_print<W: io::Write>(
    mut w: W,
    lang: &Language,
    influences: &Influences,
) -> io::Result<()> {
    writeln!(w, "\n{} ({})", lang.name, lang.href)?;
    writeln!(w, "INFLUENCED BY:")?;
    writeln!(
        w,
        "   {}",
        influences
            .influenced_by
            .iter()
            .map(|l| l.name())
            .collect::<Vec<_>>()
            .join(", ")
    )?;
    writeln!(w, "INFLUENCED:")?;
    writeln!(
        w,
        "   {}",
        influences
            .influenced
            .iter()
            .map(|l| l.name())
            .collect::<Vec<_>>()
            .join(", ")
    )
}
