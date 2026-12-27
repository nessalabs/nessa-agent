use crate::application::AttachmentStore;
use nessa_agent_domain::agent_execution::prompts::ImageReference;
use nessa_agent_ports::agent_execution::providers::{
    UserImageError, UserImageFuture, UserImageSource,
};
use std::sync::Arc;

pub struct StoredUserImages {
    store: Arc<dyn AttachmentStore>,
}
impl StoredUserImages {
    pub fn new(store: Arc<dyn AttachmentStore>) -> Self {
        Self { store }
    }
}
impl UserImageSource for StoredUserImages {
    fn read(&self, image: ImageReference) -> UserImageFuture<'_> {
        Box::pin(async move {
            match self.store.read(image.digest(), image.size() + 1).await {
                Ok(Some(bytes)) => Ok(bytes),
                Ok(None) => Err(UserImageError::Missing),
                Err(_) => Err(UserImageError::Unavailable),
            }
        })
    }
}
