//! Where each store of a deployment is opened (ADR 1705): one file per store
//! family, each owned by the phase that moves that store onto its port. Every
//! module is declared here once, so a later phase fills its own file and adds
//! no `mod` line.

mod apps;
mod attachments;
mod backup;
mod conversations;
mod issues;
mod secrets;
mod webhooks;
