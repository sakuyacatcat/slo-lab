#![forbid(unsafe_code)]

mod error;
mod spec;
pub mod unvalidated;
mod value;

pub use error::{Path, SpecError, Violation};
pub use spec::{
    AckOrder, Delivery, Fault, FaultBounds, FaultTime, FaultsPerYear, Load, Pool, Redelivery,
    Replication, Scenario, ServiceTime, Slo, Spec, Stage, Store, StoreNodes, TimedFault, Workload,
    validate,
};
pub use value::{Attempts, Count, OutOfRange, PerYear, Rate, Ratio, Seconds, whole};
