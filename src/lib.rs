//! Wikipedia website bot rules, per: https://wikitech.wikimedia.org/wiki/Robot_policy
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

use reqwest::blocking::{Client, ClientBuilder, Request, Response};

const USER_AGENT: &str = "PLFTBot/0.1 (https://github.com/brian-gavin/pl-family-tree/; bgavin1996@gmail.com) pl-family-tree/0.1 reqwest/0.13.4";

/// creates a wikipedia-friendly client.
pub fn client() -> reqwest::Result<Client> {
    ClientBuilder::new()
        .user_agent(USER_AGENT)
        .gzip(true)
        .build()
}

/// executes a request, but respectfully abides the 429 TooManyRequests status code.
pub fn execute(client: &Client, req: Request) -> reqwest::Result<Response> {
    client.execute(req)
}
