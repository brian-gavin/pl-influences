mod client;
mod crawler;
mod graph;
mod page;
mod token_bucket;

use std::{error::Error, fs, path::PathBuf};

use clap::{Parser, Subcommand};

pub use crate::{
    crawler::Crawler,
    page::{CrawledPage, PageRef},
};

#[derive(Parser)]
#[command(version, about, long_about = None)]
#[command(propagate_version = true)]
pub struct Args {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Run a demo that prints a few page results
    Demo,
    /// Crawl wikipedia, and output a graphviz dot file
    Crawl(CrawlArgs),
    /// Output a graphviz dot file for a given crawler state
    Dot(DotArgs),
}

#[derive(Parser, Debug)]
#[command(version, about, long_about = None)]
pub struct CrawlArgs {
    /// Filename to optionally save the crawled state.
    #[arg(short, long)]
    save: Option<PathBuf>,

    /// Filename to optionally load a crawled state.
    #[arg(short, long)]
    restore: Option<PathBuf>,

    /// Page degrees-from-root limit.
    #[arg(short, long, default_value_t = 3)]
    limit: usize,

    /// href of the page to begin crawling from.
    #[arg(short, long, value_parser=parse_href, default_values_t = [HREF_RS.to_string()])]
    from_root: Vec<String>,
}

fn parse_href(s: &str) -> Result<String, String> {
    if s.starts_with("/wiki/") {
        Ok(s.to_string())
    } else {
        Err(format!("root href '{}' must begin with '/wiki/'.", s))
    }
}

#[derive(Parser, Debug)]
#[command(version, about, long_about = None)]
struct DotArgs {
    /// Filename to load a crawled state.
    #[arg(short, long)]
    restore: PathBuf,
}

pub fn run(args: Args) -> Result<(), Box<dyn Error>> {
    match args.command {
        Commands::Demo => demo(Crawler::default()?),
        Commands::Crawl(crawl_args) => crawl(crawl_args),
        Commands::Dot(dot_args) => dot(dot_args),
    }
}

fn crawl(args: CrawlArgs) -> Result<(), Box<dyn Error>> {
    let restore: Option<iddqd::IdHashMap<CrawledPage>> = args
        .restore
        .map_or(Ok(None), |p| fs::read(p).map(Option::Some))?
        .map_or(Ok(None), |v| serde_json::from_slice(&v))?;

    let mut crawler = Crawler::new(args.limit, restore)?;
    let save = args.save.map_or(Ok(None), |p| {
        fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(p)
            .map(Option::Some)
    })?;
    let root = PageRef::new_root("".to_string(), args.from_root[0].clone());
    crawler.crawl_from(root);
    if let Some(save) = save {
        crawler.save_crawled(save)?;
    }
    let g = crawler.graph();
    println!("{}", g.dot());
    Ok(())
}

fn dot(args: DotArgs) -> Result<(), Box<dyn Error>> {
    let restore = serde_json::from_slice(&fs::read(args.restore)?)?;
    let crawler = Crawler::new(0, Some(restore))?;
    println!("{}", crawler.graph().dot());
    Ok(())
}

const HREF_RS: &str = "/wiki/Rust_(programming_language)";
const HREF_C: &str = "/wiki/C_(programming_language)";
const HREF_HS: &str = "/wiki/Haskell";
const HREF_PS: &str = "/wiki/Pascal_(programming_language)";

fn demo(crawler: Crawler) -> Result<(), Box<dyn Error>> {
    // Pages with intesesting influence,influenced-by sections that have parsing enhancements that are TODO.
    // also, Rust, the root page.
    const INTERESTING_PAGES: [(&str, &str); 4] = [
        ("Rust", HREF_RS),
        ("C", HREF_C),
        ("Haskell", HREF_HS),
        ("Pascal", HREF_PS),
    ];
    for (name, href) in INTERESTING_PAGES {
        let lang = PageRef::new_root(name.to_string(), href.to_string());
        let crawled = crawler.fetch(lang)?;
        println!("{}", &crawled);
    }
    Ok(())
}
