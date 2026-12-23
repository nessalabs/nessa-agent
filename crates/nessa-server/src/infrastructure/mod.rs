//! The gateway's ports that start a process on this machine, over the
//! process scope agent programs run in.

mod local_programs;
mod sign_out;

pub(crate) use local_programs::SupervisedPrograms;
pub(crate) use sign_out::ProcessAccountSignOut;
