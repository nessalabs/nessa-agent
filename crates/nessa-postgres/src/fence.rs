use crate::PostgresError;
use nessa_deployment::{Epoch, Fenced};
use tokio_postgres::GenericClient;

#[derive(Clone, Debug)]
pub struct Fence {
    raise: String,
    read: String,
}

impl Fence {
    pub fn new(table: &str) -> Self {
        Self::at(table, "epoch")
    }

    pub(crate) fn at(table: &str, column: &str) -> Self {
        Self {
            raise: format!(
                "UPDATE {table} SET {column} = greatest({column}, $1) RETURNING {column}"
            ),
            read: format!("SELECT {column} FROM {table} FOR SHARE"),
        }
    }

    pub async fn raise(
        &self,
        client: &(impl GenericClient + Sync),
        epoch: Epoch,
    ) -> Result<Fenced, PostgresError> {
        let fence: i64 = client
            .query_one(&self.raise, &[&stored(epoch)?])
            .await?
            .get(0);
        Ok(epoch.against(read(fence)?))
    }

    pub(crate) async fn stored(
        client: &(impl GenericClient + Sync),
        table: &str,
        column: &str,
    ) -> Result<Option<i64>, tokio_postgres::Error> {
        client
            .query_one(&format!("SELECT max({column}) FROM {table}"), &[])
            .await?
            .try_get(0)
    }

    pub async fn check(
        &self,
        transaction: &(impl GenericClient + Sync),
        epoch: Epoch,
    ) -> Result<Fenced, PostgresError> {
        let fence: i64 = transaction.query_one(&self.read, &[]).await?.get(0);
        Ok(epoch.against(read(fence)?))
    }
}

fn stored(epoch: Epoch) -> Result<i64, PostgresError> {
    i64::try_from(epoch.get())
        .map_err(|_| PostgresError::Invalid(format!("epoch {} does not fit", epoch.get())))
}

fn read(fence: i64) -> Result<u64, PostgresError> {
    u64::try_from(fence).map_err(|_| PostgresError::Invalid(format!("fence {fence}")))
}
