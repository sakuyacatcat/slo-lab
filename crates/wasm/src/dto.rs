//! 境界を渡る型。JSON の形だけを決める。値の規則は `slo_model::validate` が持つ。

mod convert;
mod outcome;
mod response;
mod simulate;
mod spec;

pub use outcome::{Action, CheckOutcome, CheckOutcomes};
pub use response::{
    CheckResponse, ParseError, SimulateResponse, SpecError, SpecResponse, ValueType, Violation,
};
pub use simulate::{Completion, Counts, Incident, Recovery, SimulateRequest, Simulated, Within};
pub use spec::{
    AckOrder, Delivery, Fault, FaultBounds, FaultTime, Load, Number, Pool, Redelivery, Replication,
    Scenario, ServiceTime, Slo, Spec, Stage, Store, StoreNodes, TimedFault, Workload,
};
