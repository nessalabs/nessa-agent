import { dirname } from "node:path"
import { baseRef, comparesBase } from "./eval-old-places.mjs"
import { featuresLent, isForTests } from "./test-features.mjs"

export const CRATE_LAYERS = "scripts/architecture/crate-layers.json"

const IO_TOOLS = "I/O tools"

const GATEWAY = "nessa-gateway"

const PLACE_IT = `the lead of issue 2634 owns ${CRATE_LAYERS}`

const edgeKey = ({ from, to }) => `${from} -> ${to}`

const own = (table, name) => (Object.hasOwn(table, name) ? table[name] : undefined)

const outsideOf = (table) => new Set(table.outside ?? [])

function outsideNames(pkg, dep, outside) {
  const asked = [...(dep.features ?? []), ...featuresLent(pkg, dep)]
  return [...outside].filter((entry) => {
    const [name, part] = entry.split("/")
    if (name !== dep.name) return false
    return !part || asked.includes(part) || asked.includes("full")
  })
}

function needsOf(packages, outside) {
  const names = new Set(packages.map((pkg) => pkg.name))
  return new Map(
    packages.map((pkg) => [
      pkg.name,
      new Set(
        (pkg.dependencies ?? [])
          .filter((dep) => !isForTests(pkg, dep))
          .flatMap((dep) =>
            names.has(dep.name) ? [dep.name] : outsideNames(pkg, dep, outside),
          ),
      ),
    ]),
  )
}

function refusal(from, to, table) {
  const user = own(table.crates, from)
  const used = own(table.crates, to)
  const rank = (crate) => table.layers.indexOf(crate.layer)
  if (!used) {
    if (user.whole || rank(user) >= table.layers.indexOf(IO_TOOLS)) return null
    return `${user.layer} do no I/O. Say what ${from} needs as a port in its own words, let an adapter answer it with ${to}, and wire the two in composition`
  }
  if (user.area && used.area && user.area !== used.area)
    return `an area's crate names no other area's. Move what both need into a use case or domain crate`
  if (user.only) {
    if (user.only.includes(to)) return null
    const allowed = user.only.length > 0 ? user.only.join(", ") : "none of our crates"
    return `${from} may name only: ${allowed}. Say what it needs as a port it owns, and wire ${to} in where the program is composed`
  }
  if (user.whole && used.layer === IO_TOOLS) return null
  if (rank(used) > rank(user))
    return `${user.layer} never name ${used.layer}. Say what ${from} needs as a port in its own words, let an adapter answer it with ${to}, and wire the two in composition`
  if (rank(used) < rank(user) || user.beside?.includes(to)) return null
  if (user.layer === "adapters")
    return `only the front and composition name an adapter. Take ${to} through a port, wired in nessa-server; a test may name it in [dev-dependencies]`
  return `both are in "${user.layer}" and ${to} is not listed beside ${from}. Move the shared part to a lower layer, or take it through a port`
}

export function crateLayerFindings(packages, table) {
  const edges = []
  const unplaced = []
  const outside = outsideOf(table)
  for (const [from, needs] of needsOf(packages, outside)) {
    if (!own(table.crates, from)) {
      unplaced.push(from)
      continue
    }
    for (const to of needs) {
      if (!own(table.crates, to) && !outside.has(to)) continue
      const why = refusal(from, to, table)
      if (why !== null) edges.push({ from, to, why })
    }
  }
  edges.sort((a, b) => (edgeKey(a) < edgeKey(b) ? -1 : 1))
  return { edges, unplaced: unplaced.sort() }
}

function tableFailures(names, table) {
  const failures = []
  const rank = (name) => table.layers.indexOf(own(table.crates, name)?.layer)
  for (const [name, crate] of Object.entries(table.crates)) {
    if (rank(name) < 0)
      failures.push(`${name} has the layer "${crate.layer}", which is not one of ours`)
    if (crate.only && (crate.beside || crate.whole))
      failures.push(`${name} has "only" and more; "only" is already everything`)
    if (crate.whole && crate.layer !== "use cases")
      failures.push(`${name} is "whole", which only a crate in "use cases" can be`)
    for (const other of [...(crate.only ?? []), ...(crate.beside ?? [])]) {
      if (!own(table.crates, other))
        failures.push(`${name} lists ${other}, which has no layer here`)
      else if (rank(other) > rank(name))
        failures.push(`${name} lists ${other}, which is in a layer above it`)
    }
    if (crate.layer === "adapters")
      for (const other of [...(crate.only ?? []), ...(crate.beside ?? [])])
        if (own(table.crates, other)?.layer === "adapters")
          failures.push(`${name} lists ${other}, and no adapter names another`)
    if (names.has(name) && own(table.expected, name))
      failures.push(`${name} has arrived; take it off "expected"`)
    if (!names.has(name) && !own(table.expected, name))
      failures.push(`${name} is no longer a crate of the workspace; take it off "crates"`)
  }
  for (const [name, piece] of Object.entries(table.expected)) {
    if (!own(table.crates, name))
      failures.push(`${name} is expected but has no layer in "crates"`)
    if (!table.pieces.includes(piece))
      failures.push(`${name} waits for piece "${piece}", which is not in "pieces"`)
  }
  for (const name of outsideOf(table))
    if (names.has(name) || own(table.crates, name))
      failures.push(`${name} is ours, so it has a layer and is not "outside"`)
  return failures.map((failure) => `${CRATE_LAYERS}: ${failure}`)
}

function listFailures(edges, table) {
  const failures = []
  const found = new Set(edges.map(edgeKey))
  const listed = new Set()
  for (const entry of table.toRemove) {
    const key = edgeKey(entry)
    if (listed.has(key)) failures.push(`${key} is in "toRemove" twice`)
    listed.add(key)
    if (!table.pieces.includes(entry.piece))
      failures.push(`${key} must name the piece that removes it, one of "pieces"`)
    if (!found.has(key))
      failures.push(`${key} is gone or allowed now; take it off "toRemove"`)
  }
  return failures.map((failure) => `${CRATE_LAYERS}: ${failure}`)
}

export function crateLayerBase(variables, show, localBase, file = CRATE_LAYERS) {
  if (!comparesBase(variables)) return null
  const ref = variables.GITHUB_ACTIONS ? baseRef(variables) : localBase()
  if (ref === null) return null
  if (show(["rev-parse", "--verify", "--quiet", `${ref}^{commit}`]) === undefined)
    return { ref, missing: true }
  const text = show(["show", `${ref}:${file}`])
  return text === undefined ? null : { ref, table: JSON.parse(text) }
}

function dependsOnNothing(manifest) {
  const text = manifest.replace(/#.*$/gmu, "")
  return (
    /^\[dependencies\]\s*(\[|$(?![^]))/mu.test(text) &&
    text.split("dependencies").length === 2
  )
}

export function withEmptyAreas(base, show) {
  if (!base?.table) return base
  const empty = Object.entries(base.table.crates)
    .filter(([, crate]) => crate.area && crate.layer === "adapters")
    .map(([name]) => name)
    .filter((name) => {
      const manifest = show(["show", `${base.ref}:crates/${name}/Cargo.toml`])
      return manifest !== undefined && dependsOnNothing(manifest)
    })
  return { ...base, empty }
}

function grownFailures(base, table, packages) {
  if (base === null) return []
  if (base.missing)
    return [
      `${CRATE_LAYERS}: ${base.ref} is not fetched, so "toRemove" cannot be compared with it; fetch the base branch before this check`,
    ]
  return [...wholeFailures(base, table), ...listGrowthFailures(base, table, packages)]
}

function wholeFailures(base, table) {
  const wasWhole = (name) => own(base.table.crates, name)?.whole
  const renamed = new Set()
  return Object.entries(table.crates)
    .filter(([name, crate]) => {
      if (!crate.whole || wasWhole(name)) return false
      const former = crate.movedFrom
      if (!wasWhole(former) || own(table.crates, former)?.whole || renamed.has(former))
        return true
      renamed.add(former)
      return false
    })
    .map(
      ([name]) =>
        `${CRATE_LAYERS}: ${name} became "whole", which no crate may any more. Keep its files, database and network in an adapter crate, behind ports it owns. If it is the new name of a "whole" crate, name the old one in "movedFrom"`,
    )
}

function listGrowthFailures(base, table, packages) {
  const before = new Set(base.table.toRemove.map(edgeKey))
  const now = new Set(table.toRemove.map(edgeKey))
  const outsideBefore = outsideOf(base.table)
  const outsideNow = outsideOf(table)
  const newlyNamed = new Set([...outsideNow].filter((name) => !outsideBefore.has(name)))
  const wasThere = (name) =>
    own(base.table.crates, name) !== undefined &&
    own(base.table.expected, name) === undefined
  const unnamed = ({ to }) => outsideBefore.has(to) && !outsideNow.has(to)
  let free = base.table.toRemove.filter(
    (entry) => !now.has(edgeKey(entry)) && !unnamed(entry),
  ).length
  const copied = new Set()
  const filled = new Set(
    (base.empty ?? []).filter((name) =>
      packages.some((pkg) => pkg.name === name && pkg.dependencies?.length > 0),
    ),
  )
  const unexplained = []
  for (const entry of table.toRemove) {
    if (before.has(edgeKey(entry)) || newlyNamed.has(entry.to)) continue
    const source = entry.movedFrom && edgeKey({ from: entry.movedFrom, to: entry.to })
    if (!wasThere(entry.from)) free -= 1
    else if (entry.from === GATEWAY && entry.piece === "P" && filled.delete(entry.to))
      continue
    else if (before.has(source) && !copied.has(source)) {
      copied.add(source)
      if (!now.has(source)) free -= 1
    } else unexplained.push(entry)
  }
  if (unexplained.length <= free) return []
  return unexplained.map(
    (entry) =>
      `${CRATE_LAYERS}: ${edgeKey(entry)} was added to "toRemove", which only shrinks. Remove the dependency instead. If the code came from another crate that has this entry, name that crate in "movedFrom"`,
  )
}

export function namesNoCrate(manifest) {
  return !/^\s*\[(?:.*\.)?(?:(?:dev|build)-)?dependencies\b/m.test(manifest)
}

function outsideFailures(packages, vendored) {
  const members = new Set(packages.map((pkg) => dirname(pkg.manifest_path)))
  return packages.flatMap((pkg) =>
    (pkg.dependencies ?? [])
      .filter((dep) => dep.path && !members.has(dep.path) && !vendored.has(dep.path))
      .map(
        (dep) =>
          `${pkg.manifest}: ${dep.name} is a folder here but no crate of the workspace, so nothing checks what it names. Add it to "members" in Cargo.toml`,
      ),
  )
}

export function crateLayerFailures(packages, table, base = null, vendored = new Set()) {
  const { edges, unplaced } = crateLayerFindings(packages, table)
  const listed = new Set(table.toRemove.map(edgeKey))
  const manifests = new Map(packages.map((pkg) => [pkg.name, pkg.manifest]))
  return [
    ...outsideFailures(packages, vendored),
    ...unplaced.map(
      (name) =>
        `${manifests.get(name)}: ${name} has no layer. Add it to "crates" in ${CRATE_LAYERS} with the lowest layer that fits; ${PLACE_IT}`,
    ),
    ...edges
      .filter((edge) => !listed.has(edgeKey(edge)))
      .map(
        (edge) =>
          `${manifests.get(edge.from)}: must not depend on ${edge.to}: ${edge.why}. If the border itself is wrong, ${PLACE_IT}`,
      ),
    ...tableFailures(new Set(packages.map((pkg) => pkg.name)), table),
    ...listFailures(edges, table),
    ...grownFailures(base, table, packages),
  ]
}
