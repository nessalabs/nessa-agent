use nessa_data::local::{OpenError, Schema, Upgrade};

const DEFINITION: &str = include_str!("channels.sql");

const UPGRADES: [Upgrade; 4] = [
    Upgrade::new(14, include_str!("channels_from_14.sql")),
    Upgrade::new(15, include_str!("channels_from_15.sql")),
    Upgrade::new(16, include_str!("channels_from_16.sql")),
    Upgrade::new(17, include_str!("channels_from_17.sql")),
];

pub(crate) fn schema() -> Result<Schema, OpenError> {
    Schema::new(DEFINITION)?
        .with_upgrades(&UPGRADES)?
        .starting_again_before(14)
}
