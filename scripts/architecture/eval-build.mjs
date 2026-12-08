export const EVAL_ACTION = ".github/actions/eval-world/action.yml"

const CONTROL_CRATE = "crates/nessa-eval-control/Cargo.toml"

const EVAL_ONLY = [
  "nessa-eval-control/active",
  "nessa-timer/sim-clock",
  "nessa-server/eval",
  "nessa-sql/eval",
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
  for (const match of featureTable(text).matchAll(
    /^([A-Za-z0-9_-]+)\s*=\s*\[([^\]]*)\]/gm,
  )) {
    const [, name, list] = match
    const allowed = name === "eval" || (path === CONTROL_CRATE && name === "active")
    for (const enabled of EVAL_ONLY)
      if (!allowed && list.includes(`"${enabled}"`))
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
  return /nessa-server\/eval\b/.test(text)
    ? [`${path}: builds nessa-server/eval; only ${EVAL_ACTION} builds the eval binary`]
    : []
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
