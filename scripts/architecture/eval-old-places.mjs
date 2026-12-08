import { execFileSync } from "node:child_process"
import { existsSync, readFileSync, readdirSync } from "node:fs"
import { dirname, join, posix } from "node:path"
import { detect, systemCapabilityEnv } from "../../verification/eval/src/capabilities.ts"
import {
  AREA_PHASE,
  AREAS,
  areaLegacyList,
  areaOldPlaces,
  CENSUS_OLD_PLACES,
  CORE,
  EVAL_ROOT,
  FINAL_PHASE,
  isLegacyEmpty,
  LEGACY_BRIDGE,
  LEGACY_FIELDS,
  legacyPaths,
  STEP_DIR,
  STEP_FIELDS,
} from "../../verification/eval/src/layout.ts"
import { importedPaths } from "./imported-paths.mjs"
import { withoutComments } from "./without-comments.mjs"

export const OLD_PLACE_LISTS = [CENSUS_OLD_PLACES, ...AREAS.map(areaOldPlaces)]

export const RECURSIVE_ROOTS = [
  "verification/",
  "scripts/mcp-test-server/",
  "scripts/conversation-smoke/",
  "scripts/agent-launch/",
  "scripts/scale/",
]

export const REVIEW_EVIDENCE = [
  "verification/bounded-persistence/",
  "verification/external-events/",
  "verification/state-models/",
  "verification/hook-behavior/evidence/",
]

export const PRODUCT_TEST_FIXTURES = [
  "verification/agents/golden/",
  "verification/agents/recordings/",
  "verification/agents/golden.rs",
]

export const WORKFLOWS = ".github/workflows"

export const STRESS_PLAN = "verification/desktop/scripts/lib/stress-plan.mjs"

const STRESS_RUNNERS = ["conversation-stress.mjs", "test:e2e:stress", "two-replica.mjs"]

const STRESS_KIND_FIELDS = ["stress", "pair"]

export const MIXED_DIRECTORIES = {
  scripts: ["smoke-", "e2e-", "measure-", "chaos-"],
  "scripts/agents": ["smoke-"],
  "scripts/desktop": ["native-smoke-", "native-window-", "updater-harness"],
}

export const STEP_GATE = ["agent.mock", "world.window.chromium"]

const NEW_CHECKS = `new checks go under ${EVAL_ROOT}/<area>/ (docs/design/eval-suite.md)`

function listOwner(path) {
  if (path === CENSUS_OLD_PLACES) return CORE
  return AREAS.find((area) => areaOldPlaces(area) === path)
}

function isFolder(path) {
  return path.endsWith("/**")
}

function covers(place, file) {
  return isFolder(place.path)
    ? file.startsWith(place.path.slice(0, -2))
    : place.path === file
}

function unguarded(file) {
  return (
    file.startsWith(`${EVAL_ROOT}/`) ||
    [...REVIEW_EVIDENCE, ...PRODUCT_TEST_FIXTURES].some((kept) => file.startsWith(kept))
  )
}

function oldPlaceFile(file, places, guardedDirs) {
  if (unguarded(file)) return false
  return (
    places.some(({ place }) => covers(place, file)) ||
    RECURSIVE_ROOTS.some((root) => file.startsWith(root)) ||
    guardedDirs.has(dirname(file)) ||
    family(file) !== undefined
  )
}

function guardedDirectories(places) {
  const dirs = new Set()
  for (const { place } of places)
    if (!isFolder(place.path) && !Object.hasOwn(MIXED_DIRECTORIES, dirname(place.path)))
      dirs.add(dirname(place.path))
  return dirs
}

function family(file) {
  const dir = dirname(file)
  if (!Object.hasOwn(MIXED_DIRECTORIES, dir)) return undefined
  const name = file.slice(dir.length + 1)
  return MIXED_DIRECTORIES[dir].find((prefix) => name.startsWith(prefix))
}

export function stepsStillOpen(present) {
  return STEP_GATE.some((capability) => !present(capability))
}

function isStepFile(file) {
  return dirname(file) === STEP_DIR && file.endsWith(".mjs")
}

function entryFailures(path, owner, places) {
  const failures = []
  if (!Array.isArray(places)) return [`${path}: must be a list of old places`]
  for (const place of places) {
    if (typeof place?.path !== "string" || place.path === "") {
      failures.push(`${path}: every entry needs a path`)
      continue
    }
    const where = `${path}: ${place.path}`
    if (owner === CORE) {
      if (place.area !== CORE && !AREAS.includes(place.area))
        failures.push(
          `${where} has area ${place.area}, not one of ${[...AREAS, CORE].join(", ")}`,
        )
      if (place.phase !== FINAL_PHASE)
        failures.push(
          `${where} has phase ${place.phase}; the shared list holds only phase ${FINAL_PHASE}`,
        )
    } else {
      if (place.area !== owner)
        failures.push(`${where} has area ${place.area}, but this is ${owner}'s list`)
      if (place.phase !== AREA_PHASE[owner])
        failures.push(
          `${where} has phase ${place.phase}; ${owner} deletes its places in ${AREA_PHASE[owner]}`,
        )
    }
    if (isFolder(place.path) && place.open !== true)
      failures.push(
        `${where} names a folder; list its files, so a new file below it is refused`,
      )
    if (place.open === true && !isFolder(place.path))
      failures.push(`${where} is open but names a file`)
  }
  return failures
}

function guardFailures(places, files) {
  const failures = []
  for (const { list, place } of places) {
    if (isFolder(place.path)) continue
    const dir = dirname(place.path)
    if (Object.hasOwn(MIXED_DIRECTORIES, dir) && family(place.path) === undefined)
      failures.push(
        `${list}: ${place.path} is in ${dir}/, which holds other files too; add its name's prefix to MIXED_DIRECTORIES in scripts/architecture/eval-old-places.mjs`,
      )
    if (unguarded(place.path))
      failures.push(
        `${list}: ${place.path} is kept outside the old places (REVIEW_EVIDENCE, PRODUCT_TEST_FIXTURES); take it off the list`,
      )
  }
  const guardedDirs = guardedDirectories(places)
  for (const file of files) {
    if (places.some(({ place }) => covers(place, file))) continue
    if (oldPlaceFile(file, places, guardedDirs))
      failures.push(`${file}: is new in an old test place; ${NEW_CHECKS}`)
  }
  return failures
}

function additionFailures(places, base, stepsOpen) {
  if (base === null) return []
  if (base.paths === null)
    return [
      `${EVAL_ROOT}/*/old-places.json: could not read the base lists at ${base.ref}; fetch it before this check`,
    ]
  const failures = []
  for (const { list, place } of places) {
    if (base.paths.has(place.path)) continue
    if (stepsOpen && isStepFile(place.path)) continue
    failures.push(
      `${list}: ${place.path} is added to the old places against ${base.ref}; old places only shrink, and ${NEW_CHECKS} (if this branch is behind ${base.ref}, merge main first)`,
    )
  }
  return failures
}

const SOURCE = /\.(?:mjs|cjs|js|ts|tsx)$/

const URL_FORM = /\bnew\s+URL\s*\(\s*["']([^"']+)["']\s*,\s*import\.meta\.url\s*\)/g

export function relativeImports(file, text) {
  const specifiers = [
    ...importedPaths(text),
    ...[...withoutComments(text).matchAll(URL_FORM)].map((match) => match[1]),
  ]
  return [
    ...new Set(
      specifiers
        .filter((specifier) => specifier.startsWith("./") || specifier.startsWith("../"))
        .map((specifier) => posix.normalize(posix.join(posix.dirname(file), specifier))),
    ),
  ]
}

function importFailures(places, sources) {
  const failures = []
  const byPath = new Map()
  for (const { list, place } of places)
    if (!isFolder(place.path)) byPath.set(place.path, { list, place })
  for (const [importer, { place: outer }] of byPath) {
    if (!SOURCE.test(importer) || !Object.hasOwn(sources, importer)) continue
    for (const imported of relativeImports(importer, sources[importer])) {
      const inner = byPath.get(imported)
      if (inner === undefined) continue
      const { list, place } = inner
      if (place.phase === FINAL_PHASE || place.phase === outer.phase) continue
      failures.push(
        `${list}: ${imported} (phase ${place.phase}) is imported by ${importer} (phase ${outer.phase}); move it to ${CENSUS_OLD_PLACES} as phase ${FINAL_PHASE}, keeping its area`,
      )
    }
  }
  return failures
}

function runKnobs(sources) {
  if (!Object.hasOwn(sources, STRESS_PLAN)) return []
  const block = /const RUN_KNOBS = \{\n([\s\S]*?)\n\}/.exec(sources[STRESS_PLAN])
  return block ? [...block[1].matchAll(/^ {2}(\w+):/gm)].map((match) => match[1]) : []
}

function stepKnobs(files, sources) {
  const knobs = []
  for (const file of files.filter(isStepFile))
    if (Object.hasOwn(sources, file))
      for (const match of sources[file].matchAll(/\bknob:\s*["'](\w+)["']/g))
        knobs.push(match[1])
  return knobs
}

const WORKFLOW_PATH =
  /(?<![\w.-])(?:\.\/|\/)?((?:verification|scripts)\/[^\s"'`;|&()<>]*)/g

function workflowPath(named) {
  const path = named.replace(/[.,:]+$/, "")
  return /[*${}]/.test(path) || path.endsWith("/") ? undefined : path
}

function workflowFailures(places, files, sources, workflows, legacyLists) {
  const failures = []
  const fileSet = new Set(files)
  const guardedDirs = guardedDirectories(places)
  const kinds = new Set(
    legacyLists.flatMap(({ list }) =>
      STEP_FIELDS.filter((field) => STRESS_KIND_FIELDS.includes(field)).flatMap(
        (field) =>
          Array.isArray(list?.[field])
            ? list[field].filter((name) => typeof name === "string")
            : [],
      ),
    ),
  )
  const knobs = new Set([...runKnobs(sources), ...stepKnobs(files, sources)])
  const folders = new Set()
  for (const file of files) {
    const parts = file.split("/")
    for (let end = 1; end < parts.length; end++)
      folders.add(parts.slice(0, end).join("/"))
  }
  for (const { path, text } of workflows) {
    text.split("\n").forEach((line, index) => {
      if (line.trimStart().startsWith("#")) return
      const where = `${path}:${index + 1}`
      for (const [, match] of line.matchAll(WORKFLOW_PATH)) {
        const named = workflowPath(match)
        if (named === undefined || folders.has(named)) continue
        if (!oldPlaceFile(named, places, guardedDirs)) continue
        const listed = places.some(({ place }) => covers(place, named))
        if (!fileSet.has(named) || !listed)
          failures.push(
            `${where}: names ${named}, an old place that ${fileSet.has(named) ? "is not listed" : "does not exist"}; the change that deletes it also deletes this line`,
          )
      }
      if (!STRESS_RUNNERS.some((runner) => line.includes(runner))) return
      for (const [, value] of line.matchAll(/--only[\s=]+([\w,-]+)/g))
        for (const kind of value.split(",").filter(Boolean))
          if (!kinds.has(kind))
            failures.push(
              `${where}: --only ${kind} is not a stress or pair step of any legacy.json; the change that deletes it also deletes this line`,
            )
      if (knobs.size === 0) return
      for (const [, knob] of line.matchAll(/--(\w+)[\s=]+\d/g))
        if (!knobs.has(knob))
          failures.push(
            `${where}: --${knob} is not a number the stress plan or a listed stress step takes; the change that deletes its step also deletes this line`,
          )
    })
  }
  return failures
}

function legacyFailures(places, files, legacyLists, bridgeExists) {
  const failures = []
  const fileSet = new Set(files)
  const areaOf = new Map()
  for (const { place } of places)
    if (!isFolder(place.path)) areaOf.set(place.path, place.area)
  const stepOwners = new Map()
  for (const { path, list } of legacyLists) {
    const named = Object.fromEntries(
      LEGACY_FIELDS.map((field) => [
        field,
        Array.isArray(list?.[field])
          ? list[field].filter((name) => typeof name === "string")
          : [],
      ]),
    )
    for (const { field, path: file } of legacyPaths(named)) {
      if (!fileSet.has(file))
        failures.push(`${path}: ${field} names ${file}, which does not exist`)
      if (areaOf.get(file) !== list.area)
        failures.push(
          `${path}: ${field} names ${file}, which is not an old place of ${list.area}`,
        )
    }
    for (const field of STEP_FIELDS)
      for (const name of named[field]) {
        const file = `${STEP_DIR}/${name}.mjs`
        stepOwners.set(file, [...(stepOwners.get(file) ?? []), `${path} ${field}`])
      }
    if (!bridgeExists && !isLegacyEmpty(named))
      failures.push(
        `${path}: lists old steps or checks, but ${LEGACY_BRIDGE} that runs them is gone`,
      )
  }
  for (const file of files.filter(isStepFile)) {
    const owners = stepOwners.get(file) ?? []
    if (owners.length !== 1)
      failures.push(
        `${file}: must be named by exactly one legacy.json step field, found ${owners.length === 0 ? "none" : owners.join(", ")}`,
      )
  }
  return failures
}

export function oldPlaceFailures({
  lists,
  files,
  legacyLists,
  bridgeExists,
  base,
  present,
  sources = {},
  workflows = [],
}) {
  const failures = []
  const places = []
  const seen = new Set()
  for (const { path, places: entries } of lists) {
    const owner = listOwner(path)
    failures.push(...entryFailures(path, owner, entries))
    if (!Array.isArray(entries)) continue
    for (const place of entries) {
      if (typeof place?.path !== "string" || place.path === "") continue
      if (seen.has(place.path))
        failures.push(`${path}: ${place.path} is listed twice across the old-place lists`)
      seen.add(place.path)
      places.push({ list: path, place })
      if (!files.some((file) => covers(place, file)))
        failures.push(
          `${path}: ${place.path} no longer exists; take it off the list in the change that deletes it`,
        )
    }
  }
  failures.push(...guardFailures(places, files))
  failures.push(...additionFailures(places, base, stepsStillOpen(present)))
  failures.push(...legacyFailures(places, files, legacyLists, bridgeExists))
  failures.push(...importFailures(places, sources))
  failures.push(...workflowFailures(places, files, sources, workflows, legacyLists))
  return failures
}

function git(root, args) {
  try {
    return execFileSync("git", args, {
      cwd: root,
      encoding: "utf8",
      stdio: ["ignore", "pipe", "ignore"],
      maxBuffer: 64 * 1024 * 1024,
    })
  } catch {
    return undefined
  }
}

const COMPARED_EVENTS = ["pull_request", "pull_request_target", "merge_group"]

export function baseRef(variables) {
  return `origin/${variables.GITHUB_BASE_REF || "main"}`
}

export function comparesBase(variables) {
  return (
    !variables.GITHUB_ACTIONS || COMPARED_EVENTS.includes(variables.GITHUB_EVENT_NAME)
  )
}

export function baseLists(variables, show) {
  if (!comparesBase(variables)) return null
  const ref = baseRef(variables)
  if (show(["rev-parse", "--verify", "--quiet", `${ref}^{commit}`]) === undefined)
    return variables.GITHUB_ACTIONS ? { ref, paths: null } : null
  const paths = new Set()
  let found = false
  for (const path of OLD_PLACE_LISTS) {
    const text = show(["show", `${ref}:${path}`])
    if (text === undefined) continue
    found = true
    for (const place of JSON.parse(text)) paths.add(place.path)
  }
  return found ? { ref, paths } : null
}

function workflowTexts(root) {
  const dir = join(root, WORKFLOWS)
  if (!existsSync(dir)) return []
  return readdirSync(dir)
    .filter((name) => /\.ya?ml$/.test(name))
    .sort()
    .map((name) => ({
      path: `${WORKFLOWS}/${name}`,
      text: readFileSync(join(dir, name), "utf8"),
    }))
}

export function readOldPlaceInputs(root, files) {
  const lists = OLD_PLACE_LISTS.filter((path) => existsSync(join(root, path))).map(
    (path) => ({ path, places: JSON.parse(readFileSync(join(root, path), "utf8")) }),
  )
  const legacyLists = AREAS.map(areaLegacyList)
    .filter((path) => existsSync(join(root, path)))
    .map((path) => ({ path, list: JSON.parse(readFileSync(join(root, path), "utf8")) }))
  const bridge = join(root, LEGACY_BRIDGE)
  const bridgeExists = existsSync(bridge) && readdirSync(bridge).length > 0
  const listed = new Set(
    lists.flatMap(({ places }) =>
      Array.isArray(places) ? places.map((place) => place?.path) : [],
    ),
  )
  const sources = {}
  for (const file of files)
    if (SOURCE.test(file) && (listed.has(file) || file === STRESS_PLAN))
      sources[file] = readFileSync(join(root, file), "utf8")
  return {
    lists,
    files,
    legacyLists,
    bridgeExists,
    base: baseLists(process.env, (args) => git(root, args)),
    present: detect(systemCapabilityEnv()),
    sources,
    workflows: workflowTexts(root),
  }
}
