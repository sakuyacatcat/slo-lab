pub mod dto;
pub mod echo;
mod parse_spec;

use wasm_bindgen::prelude::wasm_bindgen;

#[wasm_bindgen]
pub fn echo(request: &str) -> String {
    echo::echo(request)
}

#[wasm_bindgen(js_name = parseSpec)]
pub fn parse_spec(json: &str) -> String {
    parse_spec::parse_spec(json)
}
