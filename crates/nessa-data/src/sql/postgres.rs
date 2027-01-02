use super::{
    placeholders::numbered,
    value::{values, Value},
    Access, Body, Dialect, Engine, Epoch, Row, SqlError, SqlSchema, ToSql, Tx,
};
use bytes::{BufMut, BytesMut};
use nessa_deployment::Fenced;
use nessa_postgres::{
    ensure_fenced_schema, BlockingDatabase, Fence, FenceCell, SchemaComponent, SchemaLayout,
    SchemaStep,
};
use std::{
    error::Error,
    sync::{mpsc, Arc},
};
use tokio_postgres::{
    types::{self, IsNull, Type},
    IsolationLevel,
};

const FENCE_TABLE: &str = "nessa_store_fence";

const FENCE: SchemaComponent = SchemaComponent {
    name: "nessa_store_fence",
    version: 1,
    create: "CREATE TABLE nessa_store_fence(
               singleton boolean PRIMARY KEY DEFAULT true CHECK (singleton),
               epoch bigint NOT NULL CHECK (epoch >= 0));
             INSERT INTO nessa_store_fence(singleton, epoch) VALUES(true, 0);",
};

#[derive(Clone)]
pub struct PostgresTarget {
    pub database: BlockingDatabase,
    pub schema: String,
}

pub(crate) struct PostgresEngine {
    database: BlockingDatabase,
    schema: String,
    search_path: String,
    fence: Fence,
    component: &'static str,
    version: i32,
    read_only: bool,
}

fn stated(schema: SqlSchema) -> Result<i32, SqlError> {
    i32::try_from(schema.stated()?.version())
        .map_err(|_| SqlError::Invalid("schema version too large".into()))
}

async fn opened(
    transaction: &tokio_postgres::Transaction<'_>,
    schema: &str,
    component: &'static str,
    version: i32,
) -> Result<(), SqlError> {
    let versions = format!("\"{schema}\".nessa_schema_versions");
    let present: bool = transaction
        .query_one("SELECT to_regclass($1::text) IS NOT NULL", &[&versions])
        .await?
        .get(0);
    if !present {
        return Err(SqlError::Unopened);
    }
    let found: Vec<(String, i32)> = transaction
        .query(
            &format!("SELECT component, version FROM {versions} WHERE component = ANY($1)"),
            &[&vec![component, FENCE.name]],
        )
        .await?
        .into_iter()
        .map(|row| (row.get(0), row.get(1)))
        .collect();
    let of = |name: &str| {
        found
            .iter()
            .find(|(component, _)| component == name)
            .map(|(_, version)| *version)
    };
    match (of(FENCE.name), of(component)) {
        (Some(_), Some(found)) if found == version => Ok(()),
        (Some(_), Some(found)) => Err(SqlError::SchemaMismatch {
            found: i64::from(found),
            expected: u32::try_from(version).unwrap_or(0),
        }),
        _ => Err(SqlError::Unopened),
    }
}

const READ_ONLY: &str = "a read-only handle does not write";

impl PostgresEngine {
    pub(crate) fn open(
        target: &PostgresTarget,
        schema: SqlSchema,
        epoch: Epoch,
    ) -> Result<Self, SqlError> {
        let engine = Self {
            database: target.database.clone(),
            schema: target.schema.clone(),
            search_path: format!("SET LOCAL search_path TO \"{}\"", target.schema),
            fence: Fence::new(FENCE_TABLE),
            component: schema.name,
            version: stated(schema)?,
            read_only: false,
        };
        let component = component(schema)?;
        let pool = engine.database.pool().clone();
        let name = target.schema.clone();
        let fence = engine.fence.clone();
        let steps = steps(schema)?;
        admitted(engine.database.run(async move {
            ensure_fenced_schema(&pool, &name, (FENCE, &fence), epoch, component, &steps).await
        })??)?;
        Ok(engine)
    }
}

fn steps(schema: SqlSchema) -> Result<Vec<SchemaStep>, SqlError> {
    schema
        .steps
        .iter()
        .map(|step| {
            Ok(SchemaStep {
                from: i32::try_from(step.from)
                    .map_err(|_| SqlError::Invalid("schema version too large".into()))?,
                statements: step.postgres,
            })
        })
        .collect()
}

fn component(schema: SqlSchema) -> Result<SchemaComponent, SqlError> {
    Ok(SchemaComponent {
        name: schema.name,
        version: stated(schema)?,
        create: schema.postgres,
    })
}

pub fn postgres_layout(name: String, schema: SqlSchema) -> Result<SchemaLayout, SqlError> {
    let fence = FenceCell {
        table: FENCE_TABLE,
        column: "epoch",
    };
    SchemaLayout::store_with_steps(
        name,
        vec![(FENCE, Vec::new()), (component(schema)?, steps(schema)?)],
        vec![fence],
    )
    .map_err(|error| SqlError::Invalid(error.to_string()))
}

impl PostgresEngine {
    pub(crate) fn reader(target: &PostgresTarget, schema: SqlSchema) -> Result<Self, SqlError> {
        if !nessa_postgres::valid_identifier(&target.schema) {
            return Err(SqlError::Invalid(format!(
                "schema name {:?}",
                target.schema
            )));
        }
        Ok(Self::reading(
            target.database.clone(),
            target.schema.clone(),
            schema.name,
            stated(schema)?,
        ))
    }

    fn reading(
        database: BlockingDatabase,
        schema: String,
        component: &'static str,
        version: i32,
    ) -> Self {
        Self {
            search_path: format!(
                "SET TRANSACTION READ ONLY; SET LOCAL search_path TO \"{schema}\""
            ),
            database,
            schema,
            fence: Fence::new(FENCE_TABLE),
            component,
            version,
            read_only: true,
        }
    }
}

fn admitted(answer: Fenced) -> Result<(), SqlError> {
    match answer {
        Fenced::Holds => Ok(()),
        Fenced::Deposed => Err(SqlError::Deposed),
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
    fn transaction(&self, access: Access, body: Body<'_>) -> Result<(), SqlError> {
        if self.read_only && matches!(access, Access::Fenced { .. }) {
            return Err(SqlError::Invalid(READ_ONLY.into()));
        }
        let (commands, mut receiver) = tokio::sync::mpsc::unbounded_channel::<Command>();
        let (started, start) = mpsc::sync_channel::<Result<(), SqlError>>(1);
        let pool = self.database.pool().clone();
        let search_path = self.search_path.clone();
        let fence = self.fence.clone();
        let read_only = self.read_only;
        let (schema, component, version) = (self.schema.clone(), self.component, self.version);
        self.database.spawn(async move {
            let mut client = match pool.get().await {
                Ok(client) => client,
                Err(error) => {
                    let _ = started.send(Err(error.into()));
                    return;
                }
            };
            let mut transaction = client.build_transaction();
            if access == Access::Snapshot {
                transaction = transaction.isolation_level(IsolationLevel::RepeatableRead);
            }
            let transaction = match transaction.start().await {
                Ok(transaction) => transaction,
                Err(error) => {
                    let _ = started.send(Err(error.into()));
                    return;
                }
            };
            let opened = async {
                if read_only {
                    opened(&transaction, &schema, component, version).await?;
                }
                transaction.batch_execute(&search_path).await?;
                if let Access::Fenced { epoch, fence_off } = access {
                    let answer = fence.check(&transaction, epoch).await?;
                    if !fence_off {
                        admitted(answer)?;
                    }
                }
                Ok::<_, SqlError>(())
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
            read_only: self.read_only,
        };
        let outcome = body(&mut tx);
        let commit = matches!(outcome, Ok(true)) && !tx.failed && !self.read_only;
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
        if self.read_only {
            return Err(SqlError::Invalid(READ_ONLY.into()));
        }
        let pool = self.database.pool().clone();
        let search_path = self.search_path.clone();
        let fence = self.fence.clone();
        self.database.run(async move {
            let mut client = pool.get().await?;
            let transaction = client.transaction().await?;
            transaction.batch_execute(&search_path).await?;
            admitted(fence.raise(&transaction, epoch).await?)?;
            transaction.commit().await?;
            Ok(())
        })?
    }

    fn dialect(&self) -> Dialect {
        Dialect::Postgres
    }

    fn reader(&self) -> Arc<dyn Engine> {
        Arc::new(Self::reading(
            self.database.clone(),
            self.schema.clone(),
            self.component,
            self.version,
        ))
    }
}

struct PostgresTx {
    commands: tokio::sync::mpsc::UnboundedSender<Command>,
    failed: bool,
    read_only: bool,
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
        if self.read_only {
            return Err(SqlError::Invalid(READ_ONLY.into()));
        }
        let params = values(params)?;
        let sql = numbered(sql);
        self.ask(|reply| Command::Execute(sql, params, reply))
    }

    fn query(&mut self, sql: &str, params: &[&dyn ToSql]) -> Result<Vec<Row>, SqlError> {
        if self.read_only {
            super::selects(sql)?;
        }
        let params = values(params)?;
        let sql = numbered(sql);
        self.ask(|reply| Command::Query(sql, params, reply))
    }

    fn execute_batch(&mut self, sql: &str) -> Result<(), SqlError> {
        if self.read_only {
            return Err(SqlError::Invalid(READ_ONLY.into()));
        }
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
