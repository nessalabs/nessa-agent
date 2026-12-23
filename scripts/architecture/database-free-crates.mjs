export const DATABASE_FREE_CRATES = Object.freeze(["nessa-session-records"])

export const STORE_FREE_CRATES = Object.freeze({
  "nessa-client-core": Object.freeze(["nessa-session-store", "nessa-sdk"]),
})

const DATABASES = new Set([
  "rusqlite",
  "libsqlite3-sys",
  "sqlx",
  "postgres",
  "tokio-postgres",
])
const OUTSIDE_LAYERS = new Set(["I/O tools", "adapters"])

const isOurOutside = (name, crates) =>
  Object.hasOwn(crates, name) && OUTSIDE_LAYERS.has(crates[name].layer)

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

const packagesIn = (tree) =>
  tree
    .split("\n")
    .map((line) => line.trim().split(" ")[0])
    .filter(Boolean)

const wrongTree = (name, packages) =>
  packages[0] === name
    ? []
    : [`"${name}": cargo tree began with "${packages[0] ?? ""}", not the crate`]

export function storeViolations(name, tree, refused) {
  const packages = packagesIn(tree)
  return [
    ...wrongTree(name, packages),
    ...refused
      .filter((dependency) => packages.includes(dependency))
      .map(
        (dependency) =>
          `"${name}" links ${dependency}. It reads records it is sent: take what you need from nessa-session-records (cargo tree -p ${name} -e normal -i ${dependency})`,
      ),
  ]
}

export function databaseViolations(name, tree, crates) {
  const packages = packagesIn(tree)
  const wrong = wrongTree(name, packages)
  if (wrong.length > 0) return wrong
  return [...new Set(packages)]
    .filter((dependency) => DATABASES.has(dependency) || isOurOutside(dependency, crates))
    .map(
      (dependency) =>
        `"${name}" links ${dependency}. It holds formats and rules only: keep the database in an adapter crate, and leave a dependency's database feature off (cargo tree -p ${name} -e normal,features -i ${dependency})`,
    )
}
