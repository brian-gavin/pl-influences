use pl_family_tree::{Crawler, Language};

const HREF_RS: &str = "/wiki/Rust_(programming_language)";
const HREF_C: &str = "/wiki/C_(programming_language)";

fn main() {
    let crawler = Crawler::new().expect("error creating client");
    for (name, href) in [("Rust", HREF_RS), ("C", HREF_C)] {
        let lang = Language::new(name.to_string(), href.to_string());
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
}
