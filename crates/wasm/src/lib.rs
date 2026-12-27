mod assess;
mod check;
mod default_spec;
pub mod dto;
pub mod echo;
mod parse_spec;
mod simulate;

use wasm_bindgen::prelude::wasm_bindgen;

#[wasm_bindgen]
pub fn echo(request: &str) -> String {
    echo::echo(request)
}

#[wasm_bindgen(js_name = parseSpec)]
pub fn parse_spec(json: &str) -> String {
    parse_spec::parse_spec(json)
}

#[wasm_bindgen]
pub fn check(json: &str) -> String {
    check::check(json)
}

#[wasm_bindgen]
pub fn simulate(json: &str) -> String {
    simulate::simulate(json)
}

#[wasm_bindgen]
pub fn assess(json: &str) -> String {
    assess::assess(json)
}

#[wasm_bindgen(js_name = defaultWebSpec)]
pub fn default_web_spec() -> String {
    default_spec::default_web_spec()
}
