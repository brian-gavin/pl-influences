use scraper::{Element, ElementRef, Html, Selector};

const URL_RS: &str = "https://en.wikipedia.org/wiki/Rust_(programming_language)";
const URL_C: &str = "https://en.wikipedia.org/wiki/C_(programming_language)";

fn select_influence_table_headers<'d, 's>(
    sel_th: &'s Selector,
    doc: &'d Html,
) -> impl Iterator<Item = ElementRef<'d>> {
    doc.select(&sel_th).filter(|el| {
        let inner = el.inner_html();
        inner == "Influenced by" || inner == "Influenced"
    })
}

fn select_text_of_next_sibling(sel: &Selector, th: ElementRef<'_>) -> Option<Vec<String>> {
    th.parent_element()
        .and_then(|el| el.next_sibling_element())
        .map(|el| {
            el.select(&sel).filter_map(|el| {
                let href = el.attr("href")?;
                let title = el.attr("title")?;
                // TODO: might have to scrape a "category" page later on.
                (href.starts_with("/wiki/") && !title.starts_with("Category:"))
                    .then(|| el.text().collect::<String>())
            })
        })
        .map(|it| it.collect::<Vec<_>>())
}

fn demo(url: &str) {
    let client = pl_family_tree::client().expect("error creating client");
    let req = client.get(url).build().expect("error building request");
    let text = pl_family_tree::execute(&client, req)
        .expect("error fetching page")
        .text()
        .expect("error fetching page text");
    let doc = Html::parse_document(&text);

    let sel_th = Selector::parse(".infobox-header").expect("error parsing selector");
    let sel = Selector::parse("a").expect("error parsing selector");

    let mut influence_ths = select_influence_table_headers(&sel_th, &doc);

    let influenced_by = influence_ths
        .next()
        .and_then(|th| select_text_of_next_sibling(&sel, th));

    let influenced = influence_ths
        .next()
        .and_then(|th| select_text_of_next_sibling(&sel, th));

    println!("INFLUENCED BY:");
    println!(
        "   {}",
        influenced_by.map_or_else(|| String::new(), |v| v.join(", "))
    );
    println!("INFLUENCED:");
    println!(
        "   {}",
        influenced.map_or_else(|| String::new(), |v| v.join(", "))
    );
}

fn main() {
    println!("{}", URL_RS);
    demo(URL_RS);
    println!();
    println!("{}", URL_C);
    demo(URL_C);
}
