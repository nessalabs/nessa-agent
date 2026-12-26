use std::future::Future;
use std::io;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::Arc;

use tokio::io::{AsyncBufRead, AsyncWrite};

use super::{Build, LinkFile, Role};

pub type Pending<'a, T> = Pin<Box<dyn Future<Output = io::Result<T>> + Send + 'a>>;

pub struct LinkStream {
    pub reader: Box<dyn AsyncBufRead + Unpin + Send>,
    pub writer: Box<dyn AsyncWrite + Unpin + Send>,
}

pub trait LaunchedApp: Send + Sync {
    fn running(&self) -> bool;
}

pub trait AppLauncher: Send + Sync {
    fn executable(&self, to: Role) -> Option<PathBuf>;
    fn launch(&self, to: Role) -> io::Result<Box<dyn LaunchedApp>>;
}

pub trait LinkFiles: Send + Sync {
    fn has_folder(&self) -> bool;
    fn read(&self) -> io::Result<LinkFile>;
    fn publish(&self, link: &LinkFile) -> io::Result<()>;
    fn withdraw(&self, ours: &LinkFile);
    fn build_of(&self, executable: &std::path::Path) -> io::Result<Build>;
}

pub trait LinkListener: Send {
    fn port(&self) -> u16;
    fn accept(&mut self) -> Pending<'_, LinkStream>;
}

pub trait LinkNetwork: Send + Sync {
    fn dial(&self, port: u16) -> Pending<'_, LinkStream>;
    fn listen(&self) -> Pending<'_, Box<dyn LinkListener>>;
}

#[derive(Clone)]
pub struct LinkPorts {
    pub launcher: Arc<dyn AppLauncher>,
    pub files: Arc<dyn LinkFiles>,
    pub network: Arc<dyn LinkNetwork>,
}
