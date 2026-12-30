pub const ROWS_IN_A_PART: usize = 200;
pub const MAX_CELL_CHARS: usize = 2_000;
pub const MAX_FILTERS: usize = 20;
pub const MAX_SQL_BYTES: usize = 16 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Postgres,
    Sqlite,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Compare {
    Is(String),
    IsNot(String),
    Contains(String),
    More(String),
    Less(String),
    Null,
    NotNull,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Filter {
    pub column: String,
    pub compare: Compare,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Order {
    pub column: String,
    pub down: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TableQuery {
    pub schema: Option<String>,
    pub table: String,
    pub columns: Vec<String>,
    pub key: Vec<String>,
    pub filters: Vec<Filter>,
    pub order: Option<Order>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Written {
    pub shown: String,
    pub run: String,
}

impl TableQuery {
    pub fn written(&self, kind: Kind, from: usize) -> Option<Written> {
        if self.columns.is_empty() || self.filters.len() > MAX_FILTERS {
            return None;
        }
        let table = match &self.schema {
            Some(schema) => format!("{}.{}", name(schema)?, name(&self.table)?),
            None => name(&self.table)?,
        };
        let cells: Option<Vec<_>> = self.columns.iter().map(|one| cell(kind, one)).collect();
        let wheres = |of: &str| -> Option<String> {
            let tests: Option<Vec<_>> = self
                .filters
                .iter()
                .map(|filter| test(kind, &format!("{of}{}", name(&filter.column)?), filter))
                .collect();
            let tests = tests?;
            Some(match tests.is_empty() {
                true => String::new(),
                false => format!("\nWHERE {}", tests.join("\n  AND ")),
            })
        };
        let orders = |of: &str, with_key: bool| -> Option<String> {
            let picked = self.order.iter().map(|order| (&order.column, order.down));
            let is_picked =
                |key: &&String| self.order.as_ref().is_none_or(|one| one.column != **key);
            let key = self.key.iter().filter(is_picked).map(|key| (key, false));
            let all: Option<Vec<_>> = picked
                .chain(key.filter(|_| with_key))
                .map(|(column, down)| {
                    let way = if down { " DESC" } else { "" };
                    Some(format!("{of}{}{way}", name(column)?))
                })
                .collect();
            let all = all?;
            Some(match all.is_empty() {
                true => String::new(),
                false => format!("\nORDER BY {}", all.join(", ")),
            })
        };
        let shown = format!("SELECT * FROM {table}{}{}", wheres("")?, orders("", false)?);
        if shown.len() > MAX_SQL_BYTES {
            return None;
        }
        Some(Written {
            shown,
            run: format!(
                "SELECT {} FROM {table} AS t{}{}\nLIMIT {} OFFSET {from}",
                cells?.join(", "),
                wheres("t.")?,
                orders("t.", true)?,
                ROWS_IN_A_PART + 1,
            ),
        })
    }

    pub fn goes_on(&self) -> bool {
        !self.key.is_empty()
    }
}

pub fn typed(kind: Kind, sql: &str) -> Option<Written> {
    let sql = sql.trim();
    let sql = sql.strip_suffix(';').unwrap_or(sql).trim_end();
    if sql.is_empty() || sql.len() > MAX_SQL_BYTES || sql.contains('\0') {
        return None;
    }
    Some(Written {
        shown: sql.into(),
        run: match kind {
            Kind::Postgres => {
                format!(
                    "SELECT * FROM (\n{sql}\n) AS r\nLIMIT {}",
                    ROWS_IN_A_PART + 1
                )
            }
            Kind::Sqlite => sql.into(),
        },
    })
}

fn cell(kind: Kind, column: &str) -> Option<String> {
    let column = name(column)?;
    let most = MAX_CELL_CHARS + 1;
    Some(match kind {
        Kind::Postgres => format!("left(CAST(t.{column} AS text), {most}) AS {column}"),
        Kind::Sqlite => format!(
            "CASE typeof(t.{column}) WHEN 'blob' THEN hex(substr(t.{column}, 1, {MAX_CELL_CHARS})) ELSE substr(CAST(t.{column} AS TEXT), 1, {most}) END AS {column}"
        ),
    })
}

fn test(kind: Kind, column: &str, filter: &Filter) -> Option<String> {
    let text = format!("CAST({column} AS text)");
    let finds = match kind {
        Kind::Postgres => "strpos",
        Kind::Sqlite => "instr",
    };
    let bound = |bound: &str| {
        let quoted = value(bound)?;
        let is_number = bound.parse::<f64>().is_ok_and(f64::is_finite);
        Some(match kind {
            Kind::Sqlite if is_number => format!("CAST({quoted} AS NUMERIC)"),
            _ => quoted,
        })
    };
    Some(match &filter.compare {
        Compare::Is(is) => format!("{text} = {}", value(is)?),
        Compare::IsNot(not) => match kind {
            Kind::Postgres => format!("{text} IS DISTINCT FROM {}", value(not)?),
            Kind::Sqlite => format!("{text} IS NOT {}", value(not)?),
        },
        Compare::Contains(part) => {
            format!("{finds}(lower({text}), lower({})) > 0", value(part)?)
        }
        Compare::More(than) => format!("{column} > {}", bound(than)?),
        Compare::Less(than) => format!("{column} < {}", bound(than)?),
        Compare::Null => format!("{column} IS NULL"),
        Compare::NotNull => format!("{column} IS NOT NULL"),
    })
}

fn name(name: &str) -> Option<String> {
    let fits = !name.is_empty() && !name.contains('\0');
    fits.then(|| format!("\"{}\"", name.replace('"', "\"\"")))
}

fn value(value: &str) -> Option<String> {
    (!value.contains('\0')).then(|| format!("'{}'", value.replace('\'', "''")))
}
