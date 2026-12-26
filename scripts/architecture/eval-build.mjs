export const EVAL_ACTION = ".github/actions/eval-world/action.yml"

const CONTROL_CRATE = "crates/nessa-eval-control/Cargo.toml"

const EVAL_ONLY = [
  "nessa-eval-control/active",
  "nessa-timer/sim-clock",
  "nessa-server/eval",
  "nessa-data/eval",
  "nessa-model-egress/eval",
  "nessa-enterprise/eval",
]

function featureTable(text) {
  const start = text.search(/^\[features\]\s*$/m)
  if (start < 0) return ""
  const rest = text.slice(start).replace(/^\[features\]\s*$/m, "")
  const next = rest.search(/^\[/m)
  return next < 0 ? rest : rest.slice(0, next)
}

export function cargoFailures(path, text) {
  const failures = []
  const features = new Map(
    [...featureTable(text).matchAll(/^([A-Za-z0-9_-]+)\s*=\s*\[([^\]]*)\]/gm)].map(
      ([, name, list]) => [name, [...list.matchAll(/"([^"]+)"/g)].map((item) => item[1])],
    ),
  )
  const allowed = (name) =>
    name === "eval" || (path === CONTROL_CRATE && name === "active")
  const reached = (name, seen = new Set()) => {
    if (seen.has(name)) return undefined
    seen.add(name)
    for (const item of features.get(name) ?? []) {
      if (EVAL_ONLY.includes(item)) return item
      if (features.has(item) && allowed(item)) return item
      const deeper = features.has(item) ? reached(item, seen) : undefined
      if (deeper !== undefined) return deeper
    }
    return undefined
  }
  for (const name of features.keys()) {
    if (allowed(name)) continue
    const enabled = reached(name)
    if (enabled !== undefined)
      failures.push(
        `${path}: feature ${name} enables ${enabled}; only a feature named eval may (docs/design/eval-suite.md, Eval binary)`,
      )
  }
  for (const [crate, feature] of EVAL_ONLY.map((entry) => entry.split("/")))
    for (const match of [
      ...text.matchAll(
        new RegExp(`^${crate}\\s*=\\s*\\{[^}]*features\\s*=\\s*\\[([^\\]]*)\\]`, "gm"),
      ),
      ...text.matchAll(
        new RegExp(
          `^\\[(?:[a-z-]+\\.)?dependencies\\.${crate}\\][^[]*?^features\\s*=\\s*\\[([^\\]]*)\\]`,
          "gms",
        ),
      ),
    ])
      if (match[1].includes(`"${feature}"`))
        failures.push(
          `${path}: depends on ${crate} with ${feature} always on; only a feature named eval may turn it on`,
        )
  return failures
}

export function workflowFailures(path, text) {
  if (path === EVAL_ACTION) return []
  const failures = /nessa-server\/eval\b/.test(text)
    ? [`${path}: builds nessa-server/eval; only ${EVAL_ACTION} builds the eval binary`]
    : []
  for (const line of text.split("\n"))
    if (
      /--all-features\b/.test(line) &&
      /(?:-p|--package)\s+nessa-server\b|--workspace\b/.test(line)
    )
      failures.push(
        `${path}: builds nessa-server with --all-features, which turns on eval; only ${EVAL_ACTION} builds the eval binary`,
      )
  return failures
}

const SIM_OWNERS = ["crates/nessa-timer/", "crates/nessa-eval-control/"]

export function simWriterFailures(path, text) {
  if (SIM_OWNERS.some((owner) => path.startsWith(owner))) return []
  return /\bclock::(?:sim\b|\{[^}]*\bsim\b)/.test(text)
    ? [
        `${path}: names nessa_timer::clock::sim; only nessa-eval-control moves the sim clock`,
      ]
    : []
}

export function evalBuildFailures(files, read) {
  return files.flatMap((path) => {
    if (path.endsWith(".rs")) return simWriterFailures(path, read(path))
    if (path === "Cargo.toml" || path.endsWith("/Cargo.toml"))
      return cargoFailures(path, read(path))
    if (path.startsWith(".github/") && /\.ya?ml$/.test(path))
      return workflowFailures(path, read(path))
    return []
  })
}
