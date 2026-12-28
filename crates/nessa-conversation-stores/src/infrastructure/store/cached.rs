use nessa_data::local::rusqlite::{Connection, Params, Result, Row};

pub(super) trait CachedSql {
    fn cached_row<T, P: Params, F: FnOnce(&Row<'_>) -> Result<T>>(
        &self,
        sql: &str,
        params: P,
        row: F,
    ) -> Result<T>;
    fn cached_execute<P: Params>(&self, sql: &str, params: P) -> Result<usize>;
}

impl CachedSql for Connection {
    fn cached_row<T, P: Params, F: FnOnce(&Row<'_>) -> Result<T>>(
        &self,
        sql: &str,
        params: P,
        row: F,
    ) -> Result<T> {
        self.prepare_cached(sql)?.query_row(params, row)
    }
    fn cached_execute<P: Params>(&self, sql: &str, params: P) -> Result<usize> {
        self.prepare_cached(sql)?.execute(params)
    }
}

pub(super) const STATEMENTS: usize = 256;
