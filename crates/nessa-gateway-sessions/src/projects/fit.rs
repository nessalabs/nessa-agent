use nessa_contract_sessions::shapes::{Channel, ChannelListResult};
use nessa_conversation::domain::ChannelId;
use nessa_product_values::SharedRefusal;

use crate::room::{Room, Rows};

pub(super) fn page(
    frame: &str,
    mut projects: Vec<Channel>,
) -> Result<ChannelListResult, SharedRefusal> {
    let mut page = ChannelListResult {
        channels: Vec::new(),
        complete: false,
        cursor: Some(ChannelId::from_random([0; 10]).as_str().to_owned()),
    };
    let mut rows = Rows::of(&mut projects);
    let mut room = Room::beside(frame, &page)?;
    while rows.take_next(&mut room)? {}
    page.complete = !rows.cut;
    page.cursor = rows
        .kept
        .last()
        .filter(|last| rows.cut && last.channel_id != ChannelId::DEFAULT)
        .map(|last| last.channel_id.clone());
    page.channels = rows.kept;
    Ok(page)
}

#[cfg(test)]
#[path = "fit_tests.rs"]
mod tests;
