//! 境界を渡る型。JSON の形だけを決める。値の規則は `slo_model::validate` が持つ。

mod convert;
mod response;
mod spec;

pub use response::{ParseError, SpecError, SpecResponse, ValueType, Violation};
pub use spec::{
    AckOrder, Delivery, Fault, FaultBounds, FaultTime, Load, Number, Pool, Redelivery, Replication,
    Scenario, ServiceTime, Slo, Spec, Stage, Store, StoreNodes, TimedFault, Workload,
};
