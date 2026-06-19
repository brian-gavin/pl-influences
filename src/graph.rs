use std::{collections::HashMap, iter};

use itertools::Itertools;
use petgraph::{
    dot::{Config, Dot, RankDir},
    graph::{DiGraph, NodeIndex},
};

use crate::{CrawledPage, PageRef};

/// PG is a type alias for the underlying petgraph type of Graph.
type PG = DiGraph<PageRef, &'static str>;

pub struct Graph(pub(crate) PG);

impl Graph {
    pub(crate) fn build(crawled: &iddqd::IdHashMap<CrawledPage>) -> Graph {
        let mut g = DiGraph::new();
        let page_to_idx: HashMap<&str, NodeIndex> = HashMap::from_iter(
            crawled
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
        g.extend_with_edges(crawled.iter().flat_map(|crawled| {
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
        Graph(g)
    }

    pub fn dot(&self) -> Dot<'_, &PG> {
        Dot::with_attr_getters(
            &self.0,
            &[Config::EdgeNoLabel, Config::RankDir(RankDir::LR)],
            &|_, _| Default::default(),
            &|_, (_, n)| format!(r#"URL="{}{}""#, "https://en.wikipedia.org", n.href()),
        )
    }
}
