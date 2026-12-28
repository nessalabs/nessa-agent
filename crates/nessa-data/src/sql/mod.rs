mod error;
#[cfg(feature = "postgres")]
mod placeholders;
#[cfg(feature = "postgres")]
mod postgres;
mod sqlite;
mod tenancy;
mod value;

pub use crate::local::OpenError;
pub use error::SqlError;
pub use nessa_deployment::Epoch;
#[cfg(feature = "postgres")]
pub use nessa_postgres::{BlockingDatabase, PoolOptions};
#[cfg(feature = "postgres")]
pub use postgres::{postgres_layout, PostgresTarget};
pub use tenancy::SqliteTenancy;
pub use value::{FromSql, Row, ToSql, Value};

use crate::local::{Schema, Upgrade};
use std::{path::Path, sync::Arc};

pub trait Tx {
    fn execute(&mut self, sql: &str, params: &[&dyn ToSql]) -> Result<u64, SqlError>;

    fn query(&mut self, sql: &str, params: &[&dyn ToSql]) -> Result<Vec<Row>, SqlError>;

    fn execute_batch(&mut self, sql: &str) -> Result<(), SqlError>;

    fn query_opt(&mut self, sql: &str, params: &[&dyn ToSql]) -> Result<Option<Row>, SqlError> {
        let mut rows = self.query(sql, params)?;
        match rows.len() {
            0 => Ok(None),
            1 => Ok(rows.pop()),
            _ => Err(SqlError::Invalid("more than one row".into())),
        }
    }

    fn query_one(&mut self, sql: &str, params: &[&dyn ToSql]) -> Result<Row, SqlError> {
        self.query_opt(sql, params)?.ok_or(SqlError::NotFound)
    }

    fn dialect(&self) -> Dialect;
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Dialect {
    Sqlite,
    Postgres,
}

#[macro_export]
macro_rules! params {
    () => {
        &[] as &[&dyn $crate::ToSql]
    };
    ($($param:expr),+ $(,)?) => {
        &[$(&$param as &dyn $crate::ToSql),+] as &[&dyn $crate::ToSql]
    };
}

#[derive(Clone, Copy, Debug)]
pub struct SqlSchema {
    pub name: &'static str,
    pub sqlite: &'static str,
    pub postgres: &'static str,
    pub steps: &'static [SqlStep],
}

#[derive(Clone, Copy, Debug)]
pub struct SqlStep {
    pub from: u32,
    pub sqlite: &'static str,
    pub postgres: &'static str,
}

impl SqlSchema {
    fn stated(&self) -> Result<Schema, SqlError> {
        let steps: Vec<Upgrade> = self
            .steps
            .iter()
            .map(|step| Upgrade::new(step.from, step.sqlite))
            .collect();
        Schema::new(self.sqlite)
            .and_then(|schema| schema.with_upgrades(steps))
            .map_err(|error| SqlError::Invalid(format!("{}: {error}", self.name)))
    }
}

pub(crate) type Body<'a> = &'a mut dyn FnMut(&mut dyn Tx) -> Result<bool, SqlError>;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Access {
    Snapshot,
    LockingRead,
    Fenced { epoch: Epoch, fence_off: bool },
}

pub(crate) trait Engine: Send + Sync + 'static {
    fn transaction(&self, access: Access, body: Body<'_>) -> Result<(), SqlError>;

    fn raise(&self, epoch: Epoch) -> Result<(), SqlError>;

    fn dialect(&self) -> Dialect;

    fn reader(&self) -> Arc<dyn Engine>;
}

#[derive(Clone)]
pub struct SqlReader {
    engine: Arc<dyn Engine>,
    #[cfg(feature = "eval")]
    eval_hooks: Option<Arc<dyn EvalHooks>>,
}

impl SqlReader {
    pub fn sqlite(path: &Path, schema: SqlSchema) -> Result<Self, SqlError> {
        Ok(Self {
            engine: Arc::new(sqlite::SqliteReader::new(path, schema)?),
            #[cfg(feature = "eval")]
            eval_hooks: None,
        })
    }

    #[cfg(feature = "postgres")]
    pub fn postgres(target: &PostgresTarget, schema: SqlSchema) -> Result<Self, SqlError> {
        Ok(Self {
            engine: Arc::new(postgres::PostgresEngine::reader(target, schema)?),
            #[cfg(feature = "eval")]
            eval_hooks: None,
        })
    }

    #[cfg(feature = "eval")]
    pub fn with_eval_hooks(mut self, hooks: Arc<dyn EvalHooks>) -> Self {
        self.eval_hooks = Some(hooks);
        self
    }

    pub fn read<T, E: From<SqlError>>(
        &self,
        work: impl FnOnce(&mut dyn Tx) -> Result<T, E>,
    ) -> Result<T, E> {
        run(
            self.engine.as_ref(),
            Access::Snapshot,
            #[cfg(feature = "eval")]
            self.eval_hooks.as_deref(),
            work,
        )
    }
}

#[derive(Clone)]
pub struct SqlStore {
    engine: Arc<dyn Engine>,
    epoch: Epoch,
    #[cfg(feature = "eval")]
    eval_hooks: Option<Arc<dyn EvalHooks>>,
}

impl SqlStore {
    pub fn sqlite(path: &Path, schema: SqlSchema, epoch: Epoch) -> Result<Self, SqlError> {
        Ok(Self {
            engine: Arc::new(sqlite::SqliteEngine::open(path, schema, epoch)?),
            epoch,
            #[cfg(feature = "eval")]
            eval_hooks: None,
        })
    }

    #[cfg(feature = "postgres")]
    pub fn postgres(
        target: &PostgresTarget,
        schema: SqlSchema,
        epoch: Epoch,
    ) -> Result<Self, SqlError> {
        Ok(Self {
            engine: Arc::new(postgres::PostgresEngine::open(target, schema, epoch)?),
            epoch,
            #[cfg(feature = "eval")]
            eval_hooks: None,
        })
    }

    #[cfg(feature = "eval")]
    pub fn with_eval_hooks(mut self, hooks: Arc<dyn EvalHooks>) -> Self {
        self.eval_hooks = Some(hooks);
        self
    }

    pub fn sqlite_fence(path: &Path) -> Result<u64, SqlError> {
        sqlite::stored_fence(path)
    }

    pub fn epoch(&self) -> Epoch {
        self.epoch
    }

    pub fn reader(&self) -> SqlReader {
        SqlReader {
            engine: self.engine.reader(),
            #[cfg(feature = "eval")]
            eval_hooks: self.eval_hooks.clone(),
        }
    }

    pub fn dialect(&self) -> Dialect {
        self.engine.dialect()
    }

    pub fn raise(&self, epoch: Epoch) -> Result<(), SqlError> {
        self.engine.raise(epoch)
    }

    pub fn write_at<T, E: From<SqlError>>(
        &self,
        epoch: Epoch,
        work: impl FnOnce(&mut dyn Tx) -> Result<T, E>,
    ) -> Result<T, E> {
        self.run(
            Access::Fenced {
                epoch,
                fence_off: self.fence_off(),
            },
            work,
        )
    }

    pub fn read<T, E: From<SqlError>>(
        &self,
        work: impl FnOnce(&mut dyn Tx) -> Result<T, E>,
    ) -> Result<T, E> {
        self.run(Access::Snapshot, work)
    }

    pub fn read_locking<T, E: From<SqlError>>(
        &self,
        work: impl FnOnce(&mut dyn Tx) -> Result<T, E>,
    ) -> Result<T, E> {
        self.run(Access::LockingRead, work)
    }

    pub fn write<T, E: From<SqlError>>(
        &self,
        work: impl FnOnce(&mut dyn Tx) -> Result<T, E>,
    ) -> Result<T, E> {
        self.run(
            Access::Fenced {
                epoch: self.epoch,
                fence_off: self.fence_off(),
            },
            work,
        )
    }

    fn fence_off(&self) -> bool {
        #[cfg(feature = "eval")]
        {
            self.eval_hooks
                .as_deref()
                .is_some_and(|hooks| hooks.store_fence_off())
        }
        #[cfg(not(feature = "eval"))]
        {
            false
        }
    }

    fn run<T, E: From<SqlError>>(
        &self,
        access: Access,
        work: impl FnOnce(&mut dyn Tx) -> Result<T, E>,
    ) -> Result<T, E> {
        run(
            self.engine.as_ref(),
            access,
            #[cfg(feature = "eval")]
            self.eval_hooks.as_deref(),
            work,
        )
    }
}

pub(crate) fn selects(sql: &str) -> Result<(), SqlError> {
    let first = sql.trim_start().get(..6).unwrap_or_default();
    let ends = sql.trim_start().as_bytes().get(6).copied();
    let one = !sql.contains(';');
    if one
        && first.eq_ignore_ascii_case("select")
        && ends.is_some_and(|byte| byte.is_ascii_whitespace())
    {
        Ok(())
    } else {
        Err(SqlError::Invalid(
            "a read-only handle runs one SELECT statement at a time".into(),
        ))
    }
}

#[cfg(feature = "eval")]
pub trait EvalHooks: Send + Sync {
    fn store_fence_off(&self) -> bool;
    fn before_statement(&self);
}

#[cfg(feature = "eval")]
struct Paced<'a> {
    tx: &'a mut dyn Tx,
    hooks: Option<&'a dyn EvalHooks>,
}

#[cfg(feature = "eval")]
impl Tx for Paced<'_> {
    fn execute(&mut self, sql: &str, params: &[&dyn ToSql]) -> Result<u64, SqlError> {
        if let Some(hooks) = self.hooks {
            hooks.before_statement();
        }
        self.tx.execute(sql, params)
    }

    fn query(&mut self, sql: &str, params: &[&dyn ToSql]) -> Result<Vec<Row>, SqlError> {
        if let Some(hooks) = self.hooks {
            hooks.before_statement();
        }
        self.tx.query(sql, params)
    }

    fn execute_batch(&mut self, sql: &str) -> Result<(), SqlError> {
        if let Some(hooks) = self.hooks {
            hooks.before_statement();
        }
        self.tx.execute_batch(sql)
    }

    fn dialect(&self) -> Dialect {
        self.tx.dialect()
    }
}

fn run<T, E: From<SqlError>>(
    engine: &dyn Engine,
    access: Access,
    #[cfg(feature = "eval")] eval_hooks: Option<&dyn EvalHooks>,
    work: impl FnOnce(&mut dyn Tx) -> Result<T, E>,
) -> Result<T, E> {
    let mut work = Some(work);
    let mut answer = None;
    engine.transaction(access, &mut |tx| {
        let work = work
            .take()
            .ok_or_else(|| SqlError::Invalid("a transaction body ran twice".into()))?;
        #[cfg(feature = "eval")]
        let result = work(&mut Paced {
            tx,
            hooks: eval_hooks,
        });
        #[cfg(not(feature = "eval"))]
        let result = work(tx);
        let commit = result.is_ok();
        answer = Some(result);
        Ok(commit)
    })?;
    answer.unwrap_or_else(|| Err(SqlError::Invalid("a transaction body never ran".into()).into()))
}
