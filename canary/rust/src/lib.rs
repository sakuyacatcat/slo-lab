//! lint の規則を 1 つずつ、わざと破る。`check.py` が、すべて報告されることを確かめる。

pub fn unwrap_used(x: Option<u8>) -> u8 {
    x.unwrap()
}

pub fn expect_used(x: Option<u8>) -> u8 {
    x.expect("canary")
}

pub fn panic() {
    panic!("canary")
}

pub fn todo() {
    todo!()
}

pub fn unimplemented() {
    unimplemented!()
}

pub fn unreachable() {
    unreachable!()
}

pub fn indexing_slicing(x: &[u8]) -> u8 {
    x[0]
}

pub fn as_conversions(x: u8) -> u32 {
    x as u32
}

pub fn dbg_macro(x: u8) -> u8 {
    dbg!(x)
}

pub fn print_stdout() {
    println!("canary")
}

pub fn print_stderr() {
    eprintln!("canary")
}

pub type HashMap = std::collections::HashMap<u8, u8>;
pub type HashSet = std::collections::HashSet<u8>;
pub type Instant = std::time::Instant;
pub type SystemTime = std::time::SystemTime;

pub fn acos(x: f64) -> f64 {
    x.acos()
}

pub fn acosh(x: f64) -> f64 {
    x.acosh()
}

pub fn asin(x: f64) -> f64 {
    x.asin()
}

pub fn asinh(x: f64) -> f64 {
    x.asinh()
}

pub fn atan(x: f64) -> f64 {
    x.atan()
}

pub fn atan2(x: f64) -> f64 {
    x.atan2(x)
}

pub fn atanh(x: f64) -> f64 {
    x.atanh()
}

pub fn cbrt(x: f64) -> f64 {
    x.cbrt()
}

pub fn cos(x: f64) -> f64 {
    x.cos()
}

pub fn cosh(x: f64) -> f64 {
    x.cosh()
}

pub fn exp(x: f64) -> f64 {
    x.exp()
}

pub fn exp2(x: f64) -> f64 {
    x.exp2()
}

pub fn exp_m1(x: f64) -> f64 {
    x.exp_m1()
}

pub fn hypot(x: f64) -> f64 {
    x.hypot(x)
}

pub fn ln(x: f64) -> f64 {
    x.ln()
}

pub fn ln_1p(x: f64) -> f64 {
    x.ln_1p()
}

pub fn log(x: f64) -> f64 {
    x.log(x)
}

pub fn log10(x: f64) -> f64 {
    x.log10()
}

pub fn log2(x: f64) -> f64 {
    x.log2()
}

pub fn powf(x: f64) -> f64 {
    x.powf(x)
}

pub fn powi(x: f64) -> f64 {
    x.powi(3)
}

pub fn sin(x: f64) -> f64 {
    x.sin()
}

pub fn sin_cos(x: f64) -> (f64, f64) {
    x.sin_cos()
}

pub fn sinh(x: f64) -> f64 {
    x.sinh()
}

pub fn tan(x: f64) -> f64 {
    x.tan()
}

pub fn tanh(x: f64) -> f64 {
    x.tanh()
}
