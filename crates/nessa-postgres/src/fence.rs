use crate::PostgresError;
use nessa_deployment::Epoch;
use tokio_postgres::GenericClient;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Standing {
    Holds,
    Deposed,
}

#[derive(Clone, Debug)]
pub struct Fence {
    raise: String,
    read: String,
}

impl Fence {
    pub fn new(table: &str) -> Self {
        Self {
            raise: format!("UPDATE {table} SET epoch = greatest(epoch, $1) RETURNING epoch"),
            read: format!("SELECT epoch FROM {table} FOR SHARE"),
        }
    }

    pub async fn raise(
        &self,
        client: &(impl GenericClient + Sync),
        epoch: Epoch,
    ) -> Result<Standing, PostgresError> {
        let mine = stored(epoch)?;
        let fence: i64 = client.query_one(&self.raise, &[&mine]).await?.get(0);
        Ok(if fence > mine {
            Standing::Deposed
        } else {
            Standing::Holds
        })
    }

    pub async fn check(
        &self,
        transaction: &(impl GenericClient + Sync),
        epoch: Epoch,
    ) -> Result<Standing, PostgresError> {
        let mine = stored(epoch)?;
        let fence: i64 = transaction.query_one(&self.read, &[]).await?.get(0);
        Ok(if fence == mine {
            Standing::Holds
        } else {
            Standing::Deposed
        })
    }
}

fn stored(epoch: Epoch) -> Result<i64, PostgresError> {
    i64::try_from(epoch.get())
        .map_err(|_| PostgresError::Invalid(format!("epoch {} does not fit", epoch.get())))
}
