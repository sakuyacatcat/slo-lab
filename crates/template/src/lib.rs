#![forbid(unsafe_code)]

mod batch;
mod web;

pub use batch::{
    BatchError, BatchField, BatchInput, BatchProblem, BatchWords, BatchWordsError, Records,
    ZeroRecords, batch, batch_from_words, default_batch,
};
pub use web::{WebInput, default_web, web};
