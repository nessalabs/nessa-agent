use super::SCHEMA;
use nessa_data::{params, SqlError, SqlStore};

pub struct PrivateDirectory {
    _root: tempfile::TempDir,
    path: std::path::PathBuf,
}

impl PrivateDirectory {
    pub fn path(&self) -> &std::path::Path {
        &self.path
    }
}

pub fn private_directory() -> PrivateDirectory {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("private");
    nessa_local_storage::create_directory(&path).unwrap();
    PrivateDirectory { _root: root, path }
}

pub fn journal(path: impl AsRef<std::path::Path>) -> SqlStore {
    SqlStore::sqlite(path.as_ref(), SCHEMA, nessa_data::Epoch::new(1).unwrap()).unwrap()
}
pub fn opened_at(
    path: impl AsRef<std::path::Path>,
    epoch: u64,
) -> Result<SqlStore, super::JournalOpenError> {
    Ok(SqlStore::sqlite(
        path.as_ref(),
        SCHEMA,
        nessa_data::Epoch::new(epoch).unwrap(),
    )?)
}
pub fn schema_mismatch() -> super::JournalOpenError {
    SqlError::SchemaMismatch {
        found: 9,
        expected: 1,
    }
    .into()
}
pub fn journal_text(path: impl AsRef<std::path::Path>) -> Result<String, SqlError> {
    journal(path.as_ref()).read(|tx| {
        let mut text = String::new();
        for row in tx.query("SELECT record FROM records ORDER BY sequence", params![])? {
            text.push_str(&row.get::<String>(0)?);
            text.push('\n');
        }
        Ok(text)
    })
}
pub fn write_journal(
    path: impl AsRef<std::path::Path>,
    text: impl AsRef<str>,
) -> Result<(), SqlError> {
    let rows: Vec<(u64, &str)> = text
        .as_ref()
        .lines()
        .enumerate()
        .map(|(index, line)| (index as u64 + 1, line))
        .collect();
    write_rows(path, &rows)
}
pub fn write_rows(path: impl AsRef<std::path::Path>, rows: &[(u64, &str)]) -> Result<(), SqlError> {
    journal(path.as_ref()).write(|tx| {
        tx.execute("DELETE FROM records", params![])?;
        for (sequence, line) in rows {
            tx.execute(
                "INSERT INTO records(sequence, record) VALUES(?1, ?2)",
                params![*sequence, *line],
            )?;
        }
        Ok(())
    })
}
pub fn journal_len(path: impl AsRef<std::path::Path>) -> u64 {
    journal_text(path.as_ref()).unwrap().len() as u64
}
