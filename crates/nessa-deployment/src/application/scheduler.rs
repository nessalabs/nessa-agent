use std::{future::Future, pin::Pin};

pub type Job = Pin<Box<dyn Future<Output = ()> + Send + 'static>>;

pub trait Scheduler: Send + Sync {
    fn spawn(&self, name: &'static str, job: Job);
}
