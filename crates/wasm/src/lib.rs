pub mod echo;

use wasm_bindgen::prelude::wasm_bindgen;

#[wasm_bindgen]
pub fn echo(request: &str) -> String {
    echo::echo(request)
}
