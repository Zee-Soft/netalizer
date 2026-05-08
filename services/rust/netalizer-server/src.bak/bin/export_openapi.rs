#![allow(dead_code)]
#![allow(unused_imports)]

use utoipa::OpenApi;

#[path = "../main.rs"]
mod server;

pub(crate) use server::{auth, config};

fn main() {
    let openapi = server::ApiDoc::openapi();
    serde_json::to_writer_pretty(std::io::stdout(), &openapi).expect("writes OpenAPI JSON");
    println!();
}