use std::sync::Arc;

use async_trait::async_trait;
use nessa_agent_launch::protocol::TurnPrices;

use crate::application::{PriceSource, PricesPending};
use crate::domain::PriceTable;

pub const PRICES_DIGEST: &str = "0000000000000000000000000000000000000000000000000000000000000001";

pub fn turn_prices() -> TurnPrices {
    TurnPrices {
        digest: PRICES_DIGEST.into(),
    }
}

pub struct FixedPrices {
    table: Arc<PriceTable>,
}

impl FixedPrices {
    pub fn with(table: PriceTable) -> Self {
        Self {
            table: Arc::new(table),
        }
    }
}

#[async_trait]
impl PriceSource for FixedPrices {
    async fn for_turn(&self, turn: &TurnPrices) -> Result<Arc<PriceTable>, PricesPending> {
        (turn.digest == PRICES_DIGEST)
            .then(|| Arc::clone(&self.table))
            .ok_or(PricesPending)
    }
}
