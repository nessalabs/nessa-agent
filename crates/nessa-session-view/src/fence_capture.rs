use async_trait::async_trait;

#[async_trait]
pub trait FenceCapture: Send + Sync {
    async fn capture(&self) -> Result<(), FenceCaptureError>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FenceCaptureError {
    Refused,
    NotStored,
}
