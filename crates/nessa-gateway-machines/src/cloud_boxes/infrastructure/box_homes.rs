use crate::workspaces::application::{BoxFuture, BoxHomes, CloudBoxes};
use crate::workspaces::domain::{CloudBoxError, CloudBoxId};
use nessa_conversation::application::{
    ChannelStore, ConversationError, ConversationFuture, HomeBoxHold, HomeBoxes,
};
use nessa_conversation::domain::PlaceBox;
use std::sync::{Arc, Weak};

pub fn held_cloud_boxes(boxes: &Arc<CloudBoxes>) -> Arc<dyn HomeBoxes> {
    Arc::new(HeldCloudBoxes(Arc::downgrade(boxes)))
}

pub fn bind_channel_box_homes(channels: Arc<dyn ChannelStore>, boxes: &Arc<CloudBoxes>) {
    boxes.bind_homes(Arc::new(ChannelBoxHomes(channels)));
}

struct HeldCloudBoxes(Weak<CloudBoxes>);

impl HomeBoxes for HeldCloudBoxes {
    fn hold<'a>(&'a self, box_id: &'a PlaceBox) -> ConversationFuture<'a, Option<HomeBoxHold>> {
        Box::pin(async move {
            let Some(boxes) = self.0.upgrade() else {
                return Ok(None);
            };
            let Ok(id) = CloudBoxId::parse(box_id.as_str()) else {
                return Ok(None);
            };
            match boxes.hold_for_home(&id).await {
                Ok(held) => Ok(held.map(HomeBoxHold::new)),
                Err(error) => {
                    tracing::warn!(%error, "the cloud box store did not answer a home check");
                    Err(ConversationError::Unavailable)
                }
            }
        })
    }
}

struct ChannelBoxHomes(Arc<dyn ChannelStore>);

impl BoxHomes for ChannelBoxHomes {
    fn is_home<'a>(&'a self, box_id: &'a CloudBoxId) -> BoxFuture<'a, Result<bool, CloudBoxError>> {
        Box::pin(async move {
            let Ok(place) = PlaceBox::new(box_id.as_str()) else {
                return Ok(false);
            };
            self.0.is_home_box(&place).await.map_err(|error| {
                CloudBoxError::RecordUnavailable(format!("channel places unreadable: {error:?}"))
            })
        })
    }
}

#[cfg(test)]
#[path = "../../../tests/cloud_boxes/box_homes.rs"]
mod tests;
