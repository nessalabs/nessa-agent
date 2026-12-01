use crate::conversation::application::{
    ConversationError, ConversationFuture, ConversationService, HomeBoxHold, HomeBoxes,
};
use crate::conversation::domain::PlaceBox;
use crate::workspaces::application::{BoxFuture, BoxHomes, CloudBoxes};
use crate::workspaces::domain::{CloudBoxError, CloudBoxId};
use std::sync::{Arc, Weak};

pub fn bind_box_homes(service: &ConversationService, boxes: &Arc<CloudBoxes>) {
    service.bind_home_boxes(Arc::new(HeldCloudBoxes(Arc::downgrade(boxes))));
    boxes.bind_homes(Arc::new(ChannelBoxHomes(service.clone())));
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

struct ChannelBoxHomes(ConversationService);

impl BoxHomes for ChannelBoxHomes {
    fn is_home<'a>(&'a self, box_id: &'a CloudBoxId) -> BoxFuture<'a, Result<bool, CloudBoxError>> {
        Box::pin(async move {
            let Ok(place) = PlaceBox::new(box_id.as_str()) else {
                return Ok(false);
            };
            self.0.is_home_box(&place).await.map_err(|error| {
                CloudBoxError::ReceiptUnavailable(format!("channel places unreadable: {error:?}"))
            })
        })
    }
}

#[cfg(test)]
#[path = "../../../tests/cloud_boxes/box_homes.rs"]
mod tests;
