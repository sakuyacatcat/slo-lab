#![forbid(unsafe_code)]

mod batch;
mod web;

pub use batch::{BatchError, BatchInput, Records, ZeroRecords, batch};
pub use web::{WebInput, default_web, web};
