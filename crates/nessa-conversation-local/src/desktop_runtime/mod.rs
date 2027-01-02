#[cfg(any(target_os = "macos", target_os = "linux"))]
mod files;
#[cfg(any(target_os = "macos", target_os = "linux"))]
pub use files::RetirementFiles;
#[cfg(any(target_os = "macos", target_os = "linux"))]
mod conversation_data;
#[cfg(any(target_os = "macos", target_os = "linux"))]
pub use conversation_data::ConversationDirectory;
#[cfg(any(target_os = "macos", target_os = "linux"))]
mod answering;
#[cfg(any(target_os = "macos", target_os = "linux"))]
pub use answering::Retirements;
