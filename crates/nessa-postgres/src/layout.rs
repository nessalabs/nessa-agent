use crate::{
    lease::{LEASE, LIVENESS, ROUTE},
    records,
    registry::{self, REGISTRY},
    schema::valid_identifier,
    DeploymentSchemas, PostgresError, SchemaComponent, SchemaStep,
};

const RECORDS: &str = "event_stream";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FenceCell {
    pub table: &'static str,
    pub column: &'static str,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Stamp {
    pub(crate) component: &'static str,
    pub(crate) table: &'static str,
    pub(crate) column: &'static str,
    pub(crate) expected: i32,
}

#[derive(Clone, Debug)]
pub(crate) struct ComponentLayout {
    pub(crate) component: SchemaComponent,
    pub(crate) steps: Vec<SchemaStep>,
}

#[derive(Clone, Debug)]
pub struct SchemaLayout {
    pub(crate) schema: String,
    pub(crate) components: Vec<ComponentLayout>,
    pub(crate) fences: Vec<FenceCell>,
    pub(crate) liveness: &'static [&'static str],
    pub(crate) stamp: Option<Stamp>,
}

impl SchemaLayout {
    pub fn store(
        schema: String,
        components: Vec<SchemaComponent>,
        fences: Vec<FenceCell>,
    ) -> Result<Self, PostgresError> {
        Self::store_with_steps(
            schema,
            components
                .into_iter()
                .map(|component| (component, Vec::new()))
                .collect(),
            fences,
        )
    }

    pub fn store_with_steps(
        schema: String,
        components: Vec<(SchemaComponent, Vec<SchemaStep>)>,
        fences: Vec<FenceCell>,
    ) -> Result<Self, PostgresError> {
        if !valid_identifier(&schema) {
            return Err(PostgresError::Invalid(format!("schema name {schema:?}")));
        }
        Ok(Self {
            schema,
            components: components
                .into_iter()
                .map(|(component, steps)| ComponentLayout { component, steps })
                .collect(),
            fences,
            liveness: &[],
            stamp: None,
        })
    }

    pub(crate) fn deployment(schemas: &DeploymentSchemas) -> Self {
        Self {
            schema: schemas.deployment.clone(),
            components: [LEASE, ROUTE, REGISTRY]
                .into_iter()
                .map(|component| ComponentLayout {
                    component,
                    steps: Vec::new(),
                })
                .collect(),
            fences: vec![registry::FENCE],
            liveness: &LIVENESS,
            stamp: None,
        }
    }

    pub(crate) fn records(schemas: &DeploymentSchemas) -> Self {
        Self {
            schema: schemas.records.clone(),
            components: Vec::new(),
            fences: vec![records::FENCE],
            liveness: &[],
            stamp: Some(Stamp {
                component: RECORDS,
                table: records::STORE_TABLE,
                column: records::VERSION_COLUMN,
                expected: records::FORMAT,
            }),
        }
    }

    pub(crate) fn fence(&self, cell: &FenceCell) -> (String, String) {
        (quoted(&self.schema, cell.table), name(cell.column))
    }

    pub fn schema(&self) -> &str {
        &self.schema
    }
}

pub(crate) fn name(identifier: &str) -> String {
    format!("\"{}\"", identifier.replace('"', "\"\""))
}

pub(crate) fn quoted(schema: &str, table: &str) -> String {
    format!("{}.{}", name(schema), name(table))
}
