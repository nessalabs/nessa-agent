use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListenRecord {
    pub gateway_id: String,
    pub build_version: String,
    pub socket: Option<PathBuf>,
    pub tcp: String,
    pub pid: u32,
    pub executable: Option<PathBuf>,
    pub started_at: u64,
}
