import { execFileSync } from "node:child_process"
import { existsSync, readFileSync, readdirSync } from "node:fs"
import { dirname, join } from "node:path"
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
]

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
    REVIEW_EVIDENCE.some((folder) => file.startsWith(folder))
  )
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
  const guardedDirs = new Set()
  for (const { list, place } of places) {
    if (isFolder(place.path)) continue
    const dir = dirname(place.path)
    if (!Object.hasOwn(MIXED_DIRECTORIES, dir)) guardedDirs.add(dir)
    else if (family(place.path) === undefined)
      failures.push(
        `${list}: ${place.path} is in ${dir}/, which holds other files too; add its name's prefix to MIXED_DIRECTORIES in scripts/architecture/eval-old-places.mjs`,
      )
  }
  for (const file of files) {
    if (unguarded(file) || places.some(({ place }) => covers(place, file))) continue
    const guarded =
      RECURSIVE_ROOTS.some((root) => file.startsWith(root)) ||
      guardedDirs.has(dirname(file)) ||
      family(file) !== undefined
    if (guarded) failures.push(`${file}: is new in an old test place; ${NEW_CHECKS}`)
  }
  return failures
}

function additionFailures(places, basePaths, stepsOpen) {
  if (basePaths === null) return []
  const failures = []
  for (const { list, place } of places) {
    if (basePaths.has(place.path)) continue
    if (stepsOpen && isStepFile(place.path)) continue
    failures.push(
      `${list}: ${place.path} is added to the old places; old places only shrink, and ${NEW_CHECKS}`,
    )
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
  basePaths,
  present,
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
  failures.push(...additionFailures(places, basePaths, stepsStillOpen(present)))
  failures.push(...legacyFailures(places, files, legacyLists, bridgeExists))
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

export function baseRef(variables) {
  return variables.GITHUB_BASE_REF ? `origin/${variables.GITHUB_BASE_REF}` : "origin/main"
}

export function readBasePaths(root, variables) {
  const base = git(root, ["merge-base", "HEAD", baseRef(variables)])?.trim()
  if (!base) return null
  const paths = new Set()
  let found = false
  for (const path of OLD_PLACE_LISTS) {
    const text = git(root, ["show", `${base}:${path}`])
    if (text === undefined) continue
    found = true
    for (const place of JSON.parse(text)) paths.add(place.path)
  }
  return found ? paths : null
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
  return {
    lists,
    files,
    legacyLists,
    bridgeExists,
    basePaths: readBasePaths(root, process.env),
    present: detect(systemCapabilityEnv()),
  }
}
