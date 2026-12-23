export const DATABASE_FREE_CRATES = Object.freeze(["nessa-session-records"])

const DATABASES = new Set([
  "rusqlite",
  "libsqlite3-sys",
  "sqlx",
  "postgres",
  "tokio-postgres",
  "nessa-local-database",
  "nessa-local-storage",
])

export const databaseTreeArguments = (name, extra = []) => [
  "tree",
  "--locked",
  "--package",
  name,
  "--edges",
  "normal,build",
  "--target",
  "all",
  "--prefix",
  "none",
  "--format",
  "{p}",
  ...extra,
]

export function databaseViolations(name, tree) {
  const packages = tree
    .split("\n")
    .map((line) => line.trim().split(" ")[0])
    .filter(Boolean)
  if (packages[0] !== name)
    return [`"${name}": cargo tree began with "${packages[0] ?? ""}", not the crate`]
  return [...new Set(packages)]
    .filter((dependency) => DATABASES.has(dependency))
    .map(
      (dependency) =>
        `"${name}" links ${dependency}. It holds formats and rules only: keep the database in an adapter crate, and leave a dependency's database feature off (cargo tree -p ${name} -e normal,features -i ${dependency})`,
    )
}
