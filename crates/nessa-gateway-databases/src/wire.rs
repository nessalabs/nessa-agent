use nessa_contract_databases::shapes;
use nessa_databases_talk::{
    Asked, Column, Database, Engine, Field, Filter, Order, Rows, Sort, TableName, Test,
};
use nessa_product_values::SharedRefusal;

pub(crate) fn database(found: Database) -> shapes::Database {
    shapes::Database {
        source: found.source,
        engine: match found.engine {
            Engine::Postgres => shapes::DatabaseEngine::Postgres,
            Engine::Sqlite => shapes::DatabaseEngine::Sqlite,
        },
        name: found.name,
        host: found.host,
        port: found.port.map(Into::into),
        is_here: found.is_here,
    }
}

pub(crate) fn asked_database(asked: shapes::Database) -> Result<Database, SharedRefusal> {
    let port = asked.port.map(u16::try_from).transpose();
    Ok(Database {
        source: asked.source,
        engine: match asked.engine {
            shapes::DatabaseEngine::Postgres => Engine::Postgres,
            shapes::DatabaseEngine::Sqlite => Engine::Sqlite,
        },
        name: asked.name,
        host: asked.host,
        port: port.map_err(|_| SharedRefusal::InvalidRequest)?,
        is_here: asked.is_here,
    })
}

pub(crate) fn table(TableName { schema, name }: TableName) -> shapes::DatabaseTable {
    shapes::DatabaseTable { schema, name }
}

pub(crate) fn asked_rows(
    asked: shapes::DatabasesListRowsParams,
) -> Result<(Database, (Asked, usize)), SharedRefusal> {
    let invalid = SharedRefusal::InvalidRequest;
    let from = usize::try_from(asked.from).map_err(|_| invalid)?;
    let query = match (asked.table, asked.sql) {
        (Some(table), None) => Asked::Table {
            schema: table.schema,
            table: table.name,
            filters: asked
                .filters
                .unwrap_or_default()
                .into_iter()
                .map(filter)
                .collect(),
            order: asked.order.map(|order| Order {
                column: order.column,
                sort: if order.is_down { Sort::Down } else { Sort::Up },
            }),
        },
        (None, Some(sql)) if asked.filters.is_none() && asked.order.is_none() && from == 0 => {
            Asked::Sql { sql }
        }
        _ => return Err(invalid),
    };
    Ok((asked_database(asked.database)?, (query, from)))
}

fn filter(asked: shapes::DatabaseFilter) -> Filter {
    use shapes::DatabaseTest as Wire;
    Filter {
        column: asked.column,
        test: match asked.test {
            Wire::Is => Test::Is,
            Wire::IsNot => Test::IsNot,
            Wire::Contains => Test::Contains,
            Wire::More => Test::More,
            Wire::Less => Test::Less,
            Wire::Null => Test::Null,
            Wire::NotNull => Test::NotNull,
        },
        value: asked.value,
    }
}

pub(crate) fn rows(read: Rows) -> shapes::DatabasesListRowsResult {
    shapes::DatabasesListRowsResult {
        columns: read.columns.into_iter().map(column).collect(),
        items: read
            .rows
            .into_iter()
            .map(|row| row.into_iter().map(cell).collect())
            .collect(),
        has_more: read.has_more,
        can_go_on: read.can_go_on,
        sql: read.sql,
    }
}

fn column(read: Column) -> shapes::DatabaseColumn {
    shapes::DatabaseColumn {
        name: read.name,
        kind: read.kind,
        is_key: read.is_key,
        points_to: read.points_to.map(|to| shapes::DatabaseColumnTarget {
            schema: to.schema,
            table: to.table,
            column: to.column,
        }),
    }
}

fn cell(Field { text, is_cut }: Field) -> shapes::DatabaseCell {
    shapes::DatabaseCell {
        text,
        is_cut: is_cut.then_some(true),
    }
}
