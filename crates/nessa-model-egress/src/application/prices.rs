use std::sync::Arc;

use async_trait::async_trait;
use nessa_agent_launch::protocol::TurnPrices;

use crate::domain::PriceTable;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PricesPending;

impl std::fmt::Display for PricesPending {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("the turn's price table cannot be read yet")
    }
}

impl std::error::Error for PricesPending {}

#[async_trait]
pub trait PriceSource: Send + Sync {
    async fn for_turn(&self, turn: &TurnPrices) -> Result<Arc<PriceTable>, PricesPending>;
}
