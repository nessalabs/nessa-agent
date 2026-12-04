use crate::{
    placeholders::numbered,
    value::{values, Value},
    Body, Dialect, Engine, Epoch, Row, SqlError, SqlSchema, ToSql, Tx,
};
use bytes::{BufMut, BytesMut};
use nessa_postgres::{ensure_schema, Pool, PoolOptions, SchemaComponent};
use std::{error::Error, future::Future, sync::mpsc};
use tokio_postgres::types::{self, IsNull, Type};

const FENCE: SchemaComponent = SchemaComponent {
    name: "nessa_store_fence",
    version: 1,
    create: "CREATE TABLE nessa_store_fence(
               singleton boolean PRIMARY KEY DEFAULT true CHECK (singleton),
               epoch bigint NOT NULL CHECK (epoch >= 0));
             INSERT INTO nessa_store_fence(singleton, epoch) VALUES(true, 0);",
};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PostgresTarget {
    pub url: String,
    pub schema: String,
}

pub(crate) struct PostgresEngine {
    pool: Pool,
    search_path: String,
    runtime: Option<tokio::runtime::Runtime>,
}

impl PostgresEngine {
    pub(crate) fn open(target: &PostgresTarget, schema: SqlSchema) -> Result<Self, SqlError> {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .thread_name("nessa-sql")
            .enable_all()
            .build()
            .map_err(|error| SqlError::Unavailable(error.to_string()))?;
        let pool = Pool::new(&target.url, PoolOptions::default())?;
        let engine = Self {
            pool,
            search_path: format!("SET LOCAL search_path TO \"{}\"", target.schema),
            runtime: Some(runtime),
        };
        let version = i32::try_from(schema.version)
            .map_err(|_| SqlError::Invalid("schema version too large".into()))?;
        let component = SchemaComponent {
            name: schema.name,
            version,
            create: schema.postgres,
        };
        let pool = engine.pool.clone();
        let name = target.schema.clone();
        engine.run(async move {
            ensure_schema(&pool, &name, FENCE).await?;
            ensure_schema(&pool, &name, component).await?;
            Ok::<_, SqlError>(())
        })??;
        Ok(engine)
    }

    fn runtime(&self) -> &tokio::runtime::Runtime {
        self.runtime.as_ref().expect("present until drop")
    }

    fn run<T: Send + 'static>(
        &self,
        work: impl Future<Output = T> + Send + 'static,
    ) -> Result<T, SqlError> {
        let (answer, answered) = mpsc::sync_channel(1);
        self.runtime().spawn(async move {
            let _ = answer.send(work.await);
        });
        answered
            .recv()
            .map_err(|_| SqlError::Unavailable("the store runtime stopped".into()))
    }
}

impl Drop for PostgresEngine {
    fn drop(&mut self) {
        if let Some(runtime) = self.runtime.take() {
            runtime.shutdown_background();
        }
    }
}

enum Command {
    Execute(String, Vec<Value>, mpsc::SyncSender<Result<u64, SqlError>>),
    Query(
        String,
        Vec<Value>,
        mpsc::SyncSender<Result<Vec<Row>, SqlError>>,
    ),
    Batch(String, mpsc::SyncSender<Result<(), SqlError>>),
    Finish(bool, mpsc::SyncSender<Result<(), SqlError>>),
}

impl Engine for PostgresEngine {
    fn transaction(&self, fenced: Option<Epoch>, body: Body<'_>) -> Result<(), SqlError> {
        let (commands, mut receiver) = tokio::sync::mpsc::unbounded_channel::<Command>();
        let (started, start) = mpsc::sync_channel::<Result<(), SqlError>>(1);
        let pool = self.pool.clone();
        let search_path = self.search_path.clone();
        self.runtime().spawn(async move {
            let mut client = match pool.get().await {
                Ok(client) => client,
                Err(error) => {
                    let _ = started.send(Err(error.into()));
                    return;
                }
            };
            let transaction = match client.transaction().await {
                Ok(transaction) => transaction,
                Err(error) => {
                    let _ = started.send(Err(error.into()));
                    return;
                }
            };
            let opened = async {
                transaction.batch_execute(&search_path).await?;
                if let Some(epoch) = fenced {
                    let fence: i64 = transaction
                        .query_one("SELECT epoch FROM nessa_store_fence FOR SHARE", &[])
                        .await?
                        .get(0);
                    if u64::try_from(fence).ok() != Some(epoch.get()) {
                        return Err(SqlError::Deposed);
                    }
                }
                Ok(())
            }
            .await;
            let failed = opened.is_err();
            let _ = started.send(opened);
            if failed {
                return;
            }
            while let Some(command) = receiver.recv().await {
                match command {
                    Command::Execute(sql, params, reply) => {
                        let answer = match bind(&params) {
                            Ok(bound) => transaction
                                .execute(&sql, &references(&bound))
                                .await
                                .map_err(SqlError::from),
                            Err(error) => Err(error),
                        };
                        let _ = reply.send(answer);
                    }
                    Command::Query(sql, params, reply) => {
                        let answer = match bind(&params) {
                            Ok(bound) => match transaction.query(&sql, &references(&bound)).await {
                                Ok(rows) => rows.iter().map(row).collect(),
                                Err(error) => Err(error.into()),
                            },
                            Err(error) => Err(error),
                        };
                        let _ = reply.send(answer);
                    }
                    Command::Batch(sql, reply) => {
                        let _ = reply.send(
                            transaction
                                .batch_execute(&sql)
                                .await
                                .map_err(SqlError::from),
                        );
                    }
                    Command::Finish(commit, reply) => {
                        let answer = if commit {
                            transaction.commit().await
                        } else {
                            transaction.rollback().await
                        };
                        let _ = reply.send(answer.map_err(SqlError::from));
                        return;
                    }
                }
            }
        });
        start
            .recv()
            .map_err(|_| SqlError::Unavailable("the store runtime stopped".into()))??;
        let mut tx = PostgresTx {
            commands: commands.clone(),
            failed: false,
        };
        let outcome = body(&mut tx);
        let commit = matches!(outcome, Ok(true)) && !tx.failed;
        let (reply, answer) = mpsc::sync_channel(1);
        commands
            .send(Command::Finish(commit, reply))
            .map_err(|_| SqlError::Unavailable("the store connection closed".into()))?;
        answer
            .recv()
            .map_err(|_| SqlError::Unavailable("the store connection closed".into()))??;
        match outcome {
            Ok(true) if tx.failed => Err(SqlError::Invalid(
                "a statement failed inside a transaction that then went on".into(),
            )),
            other => other.map(|_| ()),
        }
    }

    fn raise(&self, epoch: Epoch) -> Result<(), SqlError> {
        let pool = self.pool.clone();
        let search_path = self.search_path.clone();
        let mine = i64::try_from(epoch.get())
            .map_err(|_| SqlError::Invalid("epoch does not fit a stored integer".into()))?;
        self.run(async move {
            let mut client = pool.get().await?;
            let transaction = client.transaction().await?;
            transaction.batch_execute(&search_path).await?;
            let fence: i64 = transaction
                .query_one(
                    "UPDATE nessa_store_fence SET epoch = greatest(epoch, $1) RETURNING epoch",
                    &[&mine],
                )
                .await?
                .get(0);
            if fence > mine {
                return Err(SqlError::Deposed);
            }
            transaction.commit().await?;
            Ok(())
        })?
    }

    fn dialect(&self) -> Dialect {
        Dialect::Postgres
    }
}

struct PostgresTx {
    commands: tokio::sync::mpsc::UnboundedSender<Command>,
    failed: bool,
}

impl PostgresTx {
    fn ask<T>(
        &mut self,
        command: impl FnOnce(mpsc::SyncSender<Result<T, SqlError>>) -> Command,
    ) -> Result<T, SqlError> {
        let (reply, answer) = mpsc::sync_channel(1);
        self.commands
            .send(command(reply))
            .map_err(|_| SqlError::Unavailable("the store connection closed".into()))?;
        let answer = answer
            .recv()
            .map_err(|_| SqlError::Unavailable("the store connection closed".into()))?;
        if answer.is_err() {
            self.failed = true;
        }
        answer
    }
}

impl Tx for PostgresTx {
    fn execute(&mut self, sql: &str, params: &[&dyn ToSql]) -> Result<u64, SqlError> {
        let params = values(params)?;
        let sql = numbered(sql);
        self.ask(|reply| Command::Execute(sql, params, reply))
    }

    fn query(&mut self, sql: &str, params: &[&dyn ToSql]) -> Result<Vec<Row>, SqlError> {
        let params = values(params)?;
        let sql = numbered(sql);
        self.ask(|reply| Command::Query(sql, params, reply))
    }

    fn execute_batch(&mut self, sql: &str) -> Result<(), SqlError> {
        let sql = sql.to_owned();
        self.ask(|reply| Command::Batch(sql, reply))
    }

    fn dialect(&self) -> Dialect {
        Dialect::Postgres
    }
}

#[derive(Debug)]
struct Bound(Value);

fn bind(params: &[Value]) -> Result<Vec<Bound>, SqlError> {
    Ok(params.iter().cloned().map(Bound).collect())
}

fn references(bound: &[Bound]) -> Vec<&(dyn types::ToSql + Sync)> {
    bound
        .iter()
        .map(|value| value as &(dyn types::ToSql + Sync))
        .collect()
}

type BoxError = Box<dyn Error + Sync + Send>;

fn mismatch(value: &Value, ty: &Type) -> BoxError {
    format!("cannot store {value:?} in a {ty} column").into()
}

impl types::ToSql for Bound {
    fn to_sql(&self, ty: &Type, out: &mut BytesMut) -> Result<IsNull, BoxError> {
        match &self.0 {
            Value::Null => Ok(IsNull::Yes),
            Value::Integer(number) => match *ty {
                Type::INT8 => number.to_sql(ty, out),
                Type::INT4 => i32::try_from(*number)?.to_sql(ty, out),
                Type::INT2 => i16::try_from(*number)?.to_sql(ty, out),
                Type::BOOL => match number {
                    0 => false.to_sql(ty, out),
                    1 => true.to_sql(ty, out),
                    _ => Err(mismatch(&self.0, ty)),
                },
                Type::FLOAT8 => (*number as f64).to_sql(ty, out),
                Type::TEXT | Type::VARCHAR | Type::UNKNOWN => number.to_string().to_sql(ty, out),
                _ => Err(mismatch(&self.0, ty)),
            },
            Value::Real(number) => match *ty {
                Type::FLOAT8 => number.to_sql(ty, out),
                Type::FLOAT4 => (*number as f32).to_sql(ty, out),
                _ => Err(mismatch(&self.0, ty)),
            },
            Value::Text(text) => match *ty {
                Type::TEXT | Type::VARCHAR | Type::BPCHAR | Type::NAME | Type::UNKNOWN => {
                    text.as_str().to_sql(ty, out)
                }
                Type::JSON => {
                    out.put_slice(text.as_bytes());
                    Ok(IsNull::No)
                }
                Type::JSONB => {
                    out.put_u8(1);
                    out.put_slice(text.as_bytes());
                    Ok(IsNull::No)
                }
                _ => Err(mismatch(&self.0, ty)),
            },
            Value::Blob(bytes) => match *ty {
                Type::BYTEA => bytes.as_slice().to_sql(ty, out),
                _ => Err(mismatch(&self.0, ty)),
            },
        }
    }

    fn accepts(_: &Type) -> bool {
        true
    }

    types::to_sql_checked!();
}

fn row(found: &tokio_postgres::Row) -> Result<Row, SqlError> {
    let mut values = Vec::with_capacity(found.len());
    for (index, column) in found.columns().iter().enumerate() {
        let conversion = |error: tokio_postgres::Error| SqlError::Conversion(error.to_string());
        let value = match *column.type_() {
            Type::INT8 => found
                .try_get::<_, Option<i64>>(index)
                .map_err(conversion)?
                .map(Value::Integer),
            Type::INT4 => found
                .try_get::<_, Option<i32>>(index)
                .map_err(conversion)?
                .map(|number| Value::Integer(i64::from(number))),
            Type::INT2 => found
                .try_get::<_, Option<i16>>(index)
                .map_err(conversion)?
                .map(|number| Value::Integer(i64::from(number))),
            Type::BOOL => found
                .try_get::<_, Option<bool>>(index)
                .map_err(conversion)?
                .map(|flag| Value::Integer(i64::from(flag))),
            Type::FLOAT8 => found
                .try_get::<_, Option<f64>>(index)
                .map_err(conversion)?
                .map(Value::Real),
            Type::FLOAT4 => found
                .try_get::<_, Option<f32>>(index)
                .map_err(conversion)?
                .map(|number| Value::Real(f64::from(number))),
            Type::TEXT | Type::VARCHAR | Type::BPCHAR | Type::NAME => found
                .try_get::<_, Option<String>>(index)
                .map_err(conversion)?
                .map(Value::Text),
            Type::BYTEA => found
                .try_get::<_, Option<Vec<u8>>>(index)
                .map_err(conversion)?
                .map(Value::Blob),
            ref other => {
                return Err(SqlError::Conversion(format!(
                    "column {} has type {other}; cast it in the query",
                    column.name()
                )))
            }
        };
        values.push(value.unwrap_or(Value::Null));
    }
    Ok(Row(values))
}
