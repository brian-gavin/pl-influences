use crate::token_bucket::TokenBucket;
use reqwest::{
    IntoUrl, StatusCode,
    blocking::{self, ClientBuilder, Request, RequestBuilder, Response},
};

const USER_AGENT: &str = "PLFTBot/0.1 (https://github.com/brian-gavin/pl-family-tree/; bgavin1996@gmail.com) pl-family-tree/0.1 reqwest/0.13.4";

pub(crate) struct Client {
    client: blocking::Client,
    token_bucket: TokenBucket,
}

impl Client {
    pub(crate) fn new(token_bucket: TokenBucket) -> reqwest::Result<Client> {
        let client = ClientBuilder::new().user_agent(USER_AGENT).build()?;
        Ok(Client {
            client,
            token_bucket,
        })
    }

    pub(crate) fn get<U: IntoUrl>(&self, url: U) -> RequestBuilder {
        self.client.get(url)
    }

    pub(crate) fn execute(&self, req: Request) -> reqwest::Result<Response> {
        loop {
            self.token_bucket.consume_token();
            let res = self.client.execute(req)?;
            match res.status() {
                StatusCode::TOO_MANY_REQUESTS => todo!("got throttled. sorry!"),
                _ => return Ok(res),
            }
        }
    }
}
