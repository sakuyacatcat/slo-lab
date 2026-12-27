//! 境界を渡る型を、引数のディレクトリに TypeScript で書き出す。

use std::env;

use slo_wasm::dto::{
    AssessRequest, AssessResponse, BatchResponse, CheckResponse, SimulateRequest, SimulateResponse,
    Spec, SpecResponse,
};
use slo_wasm::echo::{EchoRequest, EchoResponse};
use ts_rs::{Config, ExportError, TS};

fn main() -> Result<(), ExportError> {
    let config = Config::new().with_out_dir(env::args_os().nth(1).unwrap_or_default());
    EchoRequest::export_all(&config)?;
    EchoResponse::export_all(&config)?;
    Spec::export_all(&config)?;
    BatchResponse::export_all(&config)?;
    SpecResponse::export_all(&config)?;
    CheckResponse::export_all(&config)?;
    SimulateRequest::export_all(&config)?;
    SimulateResponse::export_all(&config)?;
    AssessRequest::export_all(&config)?;
    AssessResponse::export_all(&config)
}
