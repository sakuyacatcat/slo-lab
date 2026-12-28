//! 境界を渡る型。JSON の形だけを決める。値の規則は `slo_model::validate` が持つ。

mod assess;
mod batch;
mod convert;
mod outcome;
mod response;
mod simulate;
mod spec;

pub use assess::{
    AssessRequest, Assumption, AssumptionKind, Basis, Estimate, Evidence, Finding,
    IncidentAllowance, Observed, Quantity, Requirement, SceneVerdict, Tested, Unsteady, Verdict,
};
pub use batch::BatchInput;
pub use outcome::{Action, CheckOutcome, CheckOutcomes};
pub use response::{
    AssessResponse, Batch, BatchResponse, CheckResponse, ParseError, SimulateResponse, SpecError,
    SpecResponse, ValueType, Violation,
};
pub use simulate::{Completion, Counts, Incident, Recovery, SimulateRequest, Simulated, Within};
pub use spec::{
    AckOrder, Delivery, Fault, FaultBounds, FaultTime, FaultsPerYear, Load, Number, Pool,
    Redelivery, Replication, Scenario, ServiceTime, Slo, Spec, Stage, Store, StoreNodes,
    TimedFault, Workload,
};
