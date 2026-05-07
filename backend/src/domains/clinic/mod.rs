pub mod hours;
mod model;
mod mutation;
mod query;

pub use hours::{ClinicHoursMutation, ClinicHoursQuery};
pub use mutation::ClinicMutation;
pub use query::ClinicQuery;
