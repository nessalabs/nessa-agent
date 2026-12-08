import { execFileSync } from "node:child_process"
import { existsSync, readFileSync, readdirSync, statSync } from "node:fs"
import { dirname, join, posix } from "node:path"
import { AGENT_HANDLES } from "../../verification/eval/src/agents.ts"
import { marksShipped, registry } from "../../verification/eval/src/capabilities.ts"
import { parseReplaced } from "../../verification/eval/src/replaced.ts"
import {
  AREA_PHASE,
  AREAS,
  areaLegacyList,
  CHAOS_RUNNERS,
  areaOldPlaces,
  CENSUS_OLD_PLACES,
  CHAOS_ACTION_DIR,
  CORE,
  EVAL_ROOT,
  FINAL_PHASE,
  isLegacyEmpty,
  LEGACY_BRIDGE,
  LEGACY_FIELDS,
  legacyPaths,
  PAIR_RUNNER,
  RUN_ALL_DIR,
  SCRIPTED_RUNNER,
  STEP_DIR,
  STEP_FIELDS,
  STRESS_RUNNER,
} from "../../verification/eval/src/layout.ts"
import { importedPaths } from "./imported-paths.mjs"
import { withoutComments, withoutRustComments } from "./without-comments.mjs"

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

const STRESS_KIND_FIELDS = ["stress", "pair"]

export const MIXED_DIRECTORIES = {
  scripts: ["smoke-", "e2e-", "measure-", "chaos-"],
  "scripts/agents": ["smoke-"],
  "scripts/desktop": ["native-smoke-", "native-window-", "updater-harness"],
  "scripts/workspaces": ["boat-", "approvals.", "cleanup.", "evidence."],
}

export const STEP_GATE = ["agent.mock", "world.window.chromium"]

const HANDLED_BY_AGENTS = new Set(["agent.mock"])

export const EVAL_PACKAGE = `${EVAL_ROOT}/package.json`

export const MOCK_AGENTS = "@nessalabs/mock-agents"

export const SEAM_COMMIT = "20848bd829da149ce973a1e9007b0dfd569d1490"

export const BEFORE_SEAM = [
  "1bbd2c0df203",
  "baed514b353d",
  "0df090ece9ea",
  "15580dc2ed3d",
  "aa851af2d2cb",
  "df5add3245f4",
  "6c7a64a82140",
  "4a6a598fdf51",
  "91e537185fd6",
  "81b395653dfc",
  "b1382756a1d0",
  "55d2f952af7b",
  "7a6dc4616957",
  "dfc23ca8f948",
  "4c794bfae023",
  "d6fd59c43106",
  "b16029e1e5b9",
  "74d0522f485e",
  "5cf69c315412",
  "3c9dbc198395",
  "412705c30dd7",
  "bd0871f29525",
]

export function mockAgentsPin(manifest) {
  const pins = JSON.parse(manifest)?.devDependencies
  if (typeof pins !== "object" || pins === null || !Object.hasOwn(pins, MOCK_AGENTS))
    return undefined
  return typeof pins[MOCK_AGENTS] === "string" ? pins[MOCK_AGENTS] : undefined
}

export function pinnedAtSeam(pin) {
  const commit =
    /^git\+https:\/\/github\.com\/nessalabs\/mock-agents\.git#([0-9a-f]{40})$/.exec(
      pin ?? "",
    )?.[1]
  return (
    commit !== undefined &&
    (commit === SEAM_COMMIT || !BEFORE_SEAM.some((before) => commit.startsWith(before)))
  )
}

export function shippedByRepo({ entries = registry, handles = AGENT_HANDLES, pin } = {}) {
  return (capability) =>
    Object.hasOwn(entries, capability) &&
    (HANDLED_BY_AGENTS.has(capability)
      ? handles && pinnedAtSeam(pin)
      : marksShipped(entries[capability]))
}

export function areaReplacedList(area) {
  return `${EVAL_ROOT}/${area}/replaced.json`
}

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

function isTransitionFile(file) {
  return (isStepFile(file) || dirname(file) === CHAOS_ACTION_DIR) && file.endsWith(".mjs")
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
    if (Object.hasOwn(place, "importers"))
      failures.push(
        `${where} has an importers field; importers are derived from the tree, not stored, so leave it out`,
      )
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
    if (stepsOpen && isTransitionFile(place.path)) continue
    failures.push(
      `${list}: ${place.path} is added to the old places against ${base.ref}; old places only shrink, and ${NEW_CHECKS} (if this branch is behind ${base.ref}, merge main first)`,
    )
  }
  return failures
}

const SOURCE = /\.(?:mjs|cjs|js|ts|tsx|mts)$/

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

export const PACKAGE = "package.json"

const UNREAD_SEGMENTS = new Set(["node_modules", "target"])

const BINARY =
  /\.(?:png|jpe?g|gif|webp|ico|icns|gz|tgz|zip|wasm|m4a|mp3|mp4|mov|webm|ogg|wav|woff2?|ttf|otf|pdf|enc|sqlite|db)$/

const HASH_COMMENTS =
  /\.(?:ya?ml|sh|toml|py|cfg)$|(?:^|\/)(?:justfile|\.gitattributes|\.gitignore)$/

export function isRecord(file) {
  return (
    file.endsWith(".md") ||
    file.endsWith(".log") ||
    file.startsWith("docs/") ||
    file.split("/").includes("evidence") ||
    REVIEW_EVIDENCE.some((kept) => file.startsWith(kept))
  )
}

export function readsReferences(file) {
  return (
    !file.split("/").some((segment) => UNREAD_SEGMENTS.has(segment)) &&
    !BINARY.test(file) &&
    !isRecord(file) &&
    !OLD_PLACE_LISTS.includes(file) &&
    !AREAS.map(areaLegacyList).includes(file) &&
    !AREAS.map(areaReplacedList).includes(file) &&
    file !== PACKAGE
  )
}

const REPO_PATH =
  /(?<![\w.\/-])(?:\.\/|\/)?((?:verification|scripts)\/[^\s"'`;|&()<>\[\]\\]*)/g

function repoPath(named) {
  const path = named.replace(/[.,:]+$/, "")
  return /[*${}]/.test(path) || path.endsWith("/") ? undefined : posix.normalize(path)
}

export function repoPaths(text) {
  return [...text.matchAll(REPO_PATH)].map(([, named]) => repoPath(named)).filter(Boolean)
}

function withoutHashComments(text) {
  return text
    .split("\n")
    .map((line) => (line.trimStart().startsWith("#") ? "" : line))
    .join("\n")
}

const HTML = /\.html?$/

function withoutHtmlComments(text) {
  return text.replace(/<!--[\s\S]*?-->/g, (comment) => comment.replace(/[^\n]/g, " "))
}

export function readableText(file, text) {
  if (SOURCE.test(file)) return withoutComments(text)
  if (file.endsWith(".rs")) return withoutRustComments(text)
  if (HTML.test(file)) return withoutHtmlComments(text)
  if (HASH_COMMENTS.test(file)) return withoutHashComments(text)
  return text
}

const RELATIVE_STRING = /(["'`])(\.\.?\/[^"'`\s]*)\1/g

const HTML_ATTRIBUTE = /\b(?:src|href)\s*=\s*["']([^"'#?]+)/g

const MANIFEST_DIR = /env!\(\s*"CARGO_MANIFEST_DIR"\s*\)/g

const CHAIN_STEP =
  /^\s*\)?\s*\.(?:join\(\s*"([^"]*)"\s*\)|(parent)\(\)|(?:unwrap|to_path_buf|to_owned)\(\)|expect\(\s*"[^"]*"\s*\))/

const CONCATENATED = /^\s*,\s*"(\/[^"]*)"/

const JOINED = /\.join\(\s*"([^"]+)"\s*\)/g

function plainPath(path) {
  return !/[*${}%]/.test(path) && path !== ""
}

function joined(folder, path) {
  return posix.normalize(posix.join(folder, path))
}

function manifestFolders(text, crateRoot) {
  const folders = new Set([crateRoot])
  const named = []
  for (const match of text.matchAll(MANIFEST_DIR)) {
    let rest = text.slice(match.index + match[0].length)
    const concatenated = CONCATENATED.exec(rest)
    if (concatenated) {
      named.push(joined(crateRoot, `.${concatenated[1]}`))
      continue
    }
    let path = crateRoot
    for (let step = CHAIN_STEP.exec(rest); step; step = CHAIN_STEP.exec(rest)) {
      if (step[1] !== undefined) path = joined(path, step[1])
      else if (step[2] !== undefined) path = posix.dirname(path)
      folders.add(path)
      named.push(path)
      rest = rest.slice(step[0].length)
    }
  }
  return { folders: [...folders], named }
}

function manifestPaths(text, crateRoot) {
  if (crateRoot === undefined || !text.includes("CARGO_MANIFEST_DIR")) return []
  const { folders, named } = manifestFolders(text, crateRoot)
  const paths = [...named]
  for (const [, path] of text.matchAll(JOINED))
    if (plainPath(path) && !path.startsWith("/"))
      for (const folder of folders) paths.push(joined(folder, path))
  return paths
}

function within(path, folder) {
  return folder === path || folder.startsWith(`${path}/`)
}

function relativeCandidates(file, text) {
  const folder = posix.dirname(file)
  const candidates = [...text.matchAll(RELATIVE_STRING)]
    .map((match) => match[2])
    .filter(plainPath)
    .map((path) => joined(folder, path))
  if (HTML.test(file))
    for (const [, value] of text.matchAll(HTML_ATTRIBUTE))
      if (plainPath(value) && !/^(?:[a-z][\w+.-]*:|\/)/i.test(value))
        candidates.push(joined(folder, value))
  return candidates.filter((path) => path !== "." && !path.startsWith("../"))
}

export function namedPaths(
  file,
  text,
  { known = () => false, folder = () => false, crateRoot } = {},
) {
  const readable = readableText(file, text)
  const here = posix.dirname(file)
  return [
    ...new Set([
      ...(SOURCE.test(file) ? relativeImports(file, text) : []),
      ...repoPaths(readable),
      ...relativeCandidates(file, readable).filter(
        (path) => known(path) || (folder(path) && !within(path, here)),
      ),
      ...(file.endsWith(".rs") ? manifestPaths(readable, crateRoot).filter(known) : []),
    ]),
  ]
}

export function packageScripts(text) {
  const scripts = JSON.parse(text)?.scripts
  if (typeof scripts !== "object" || scripts === null || Array.isArray(scripts)) return {}
  return Object.fromEntries(
    Object.entries(scripts).filter(([, command]) => typeof command === "string"),
  )
}

export const SOURCE_COMMENTS = "scripts/source-comments.mjs"

export const POINTER_FILES = [
  `${WORKFLOWS}/`,
  PACKAGE,
  SOURCE_COMMENTS,
  ".gitattributes",
  "eslint.config.js",
  "justfile",
  "tsconfig.json",
]

export function isPointer(file) {
  return POINTER_FILES.some((pointer) =>
    pointer.endsWith("/") ? file.startsWith(pointer) : file === pointer,
  )
}

export function scriptReferrer(name) {
  return `${PACKAGE}#scripts.${name}`
}

export function crateRootOf(files) {
  const manifests = new Set(
    files.filter((file) => posix.basename(file) === "Cargo.toml").map(posix.dirname),
  )
  return (file) => {
    for (let folder = posix.dirname(file); folder !== "."; folder = posix.dirname(folder))
      if (manifests.has(folder)) return folder
    return manifests.has(".") ? "." : undefined
  }
}

function referrers(sources, scripts, { files = [], places = [] } = {}) {
  const fileSet = new Set(files)
  const { placeOf, under } = placeLookup(places)
  const known = (path) => fileSet.has(path) || placeOf(path) !== undefined
  const folder = (path) => under(path).length > 0
  const crateRoot = crateRootOf(files)
  const found = []
  for (const [file, text] of Object.entries(sources))
    if (readsReferences(file))
      found.push({
        referrer: file,
        file,
        named: namedPaths(file, text, { known, folder, crateRoot: crateRoot(file) }),
      })
  for (const [name, command] of Object.entries(scripts))
    found.push({
      referrer: scriptReferrer(name),
      file: PACKAGE,
      named: repoPaths(command),
    })
  return found
}

function placeLookup(places) {
  const byPath = new Map()
  const folders = []
  const inside = new Map()
  for (const entry of places) {
    const open = isFolder(entry.place.path)
    if (open) folders.push(entry)
    else byPath.set(entry.place.path, entry)
    const start = open ? entry.place.path.slice(0, -3) : posix.dirname(entry.place.path)
    for (let folder = start; folder !== "."; folder = posix.dirname(folder))
      inside.set(folder, [...(inside.get(folder) ?? []), entry])
  }
  const placeOf = (file) =>
    byPath.get(file) ?? folders.find(({ place }) => covers(place, file))
  const under = (path) => inside.get(path) ?? []
  return {
    placeOf,
    under,
    targetsOf: (path) => {
      const found = placeOf(path)
      return found === undefined ? under(path) : [found]
    },
  }
}

export const FOLDER_POINTERS = {
  "scripts/architecture/eval-old-places.mjs": [
    "scripts/agents",
    "scripts/desktop",
    "scripts/mcp-test-server",
    "scripts/workspaces",
    "verification/desktop/scripts",
    "verification/desktop/scripts/chaos-actions",
    "verification/desktop/scripts/lib",
    "verification/desktop/scripts/stress-steps",
  ],
  "scripts/architecture/eval-old-places.test.mjs": [
    "scripts/mcp-test-server",
    "verification/desktop/scripts",
    "verification/desktop/scripts/stress-steps",
  ],
  "scripts/check-desktop.mjs": ["scripts/desktop"],
  "scripts/cloud/startup.test.mjs": ["scripts/desktop"],
  "src/desktop/styles.test.ts": ["verification/desktop/scripts"],
  "verification/desktop/scripts/lib/server-cache.test.mjs": [
    "verification/desktop/scripts/lib",
  ],
  "verification/desktop/scripts/scripted-e2e.mjs": ["verification/desktop/scripts"],
  "verification/eval/rule-coverage/stress-junit.mjs": [
    "verification/desktop/scripts/stress-steps",
  ],
  "verification/eval/src/layout.ts": [
    "verification/desktop/scripts",
    "verification/desktop/scripts/chaos-actions",
    "verification/desktop/scripts/stress-steps",
  ],
}

function folderPointer(file, path) {
  return Object.hasOwn(FOLDER_POINTERS, file) && FOLDER_POINTERS[file].includes(path)
}

export function computedImporters(places, sources, scripts = {}, files = []) {
  const { placeOf, targetsOf } = placeLookup(places)
  const importers = new Map()
  for (const { referrer, file, named } of referrers(sources, scripts, {
    files,
    places,
  })) {
    if (isPointer(file)) continue
    const own = placeOf(file)?.place
    for (const target of named) {
      if (target === file || folderPointer(file, target)) continue
      const through = placeOf(target) === undefined ? target : undefined
      for (const { place } of targetsOf(target)) {
        if (place === own || own?.phase === place.phase) continue
        if (!importers.has(place.path)) importers.set(place.path, new Map())
        const found = importers.get(place.path)
        if (!found.has(referrer))
          found.set(referrer, { referrer, phase: own?.phase, through })
      }
    }
  }
  return new Map(
    [...importers].map(([path, found]) => [
      path,
      [...found.values()].sort((left, right) =>
        left.referrer.localeCompare(right.referrer),
      ),
    ]),
  )
}

function importerText({ referrer, phase, through }) {
  const where = phase === undefined ? "on no old-place list" : `phase ${phase}`
  return through === undefined
    ? `${referrer} (${where})`
    : `${referrer} (${where}, through the folder ${through})`
}

function referenceFailures(places, files, sources, scripts) {
  const importers = computedImporters(places, sources, scripts, files)
  const failures = []
  for (const { list, place } of places) {
    if (place.phase === FINAL_PHASE || !importers.has(place.path)) continue
    failures.push(
      `${list}: ${place.path} (phase ${place.phase}) is named by ${importers.get(place.path).map(importerText).join(", ")}; move it to ${CENSUS_OLD_PLACES} as phase ${FINAL_PHASE}, keeping its area`,
    )
  }
  return failures
}

function folderSet(files) {
  const folders = new Set()
  for (const file of files) {
    const parts = file.split("/")
    for (let end = 1; end < parts.length; end++)
      folders.add(parts.slice(0, end).join("/"))
  }
  return folders
}

function pointerFailures(places, files, sources, scripts) {
  const present = new Set([...files, ...folderSet(files)])
  const failures = []
  for (const { referrer, file, named } of referrers(sources, scripts, {
    files,
    places,
  })) {
    if (file.startsWith(`${WORKFLOWS}/`)) continue
    const pointer = isPointer(file)
    for (const target of named)
      if ((pointer || folderPointer(file, target)) && !present.has(target))
        failures.push(
          `${referrer} names ${target}, which no longer exists; the pull request that deleted it removes this line`,
        )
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

const PNPM_SCRIPT = /\bpnpm\s+(?:run\s+)?([\w:.-]+)/g

export function resolvedCommand(line, scripts, seen = new Set()) {
  const parts = [line]
  for (const [, name] of line.matchAll(PNPM_SCRIPT)) {
    if (!Object.hasOwn(scripts, name) || seen.has(name)) continue
    seen.add(name)
    parts.push(resolvedCommand(scripts[name], scripts, seen))
  }
  return parts.join("\n")
}

export function stressRunners(scripts) {
  const runners = [STRESS_RUNNER, PAIR_RUNNER]
  return [
    ...runners,
    ...Object.keys(scripts).filter((name) =>
      runners.some((runner) =>
        repoPaths(resolvedCommand(scripts[name], scripts)).includes(runner),
      ),
    ),
  ]
}

function runsStress(command, runners) {
  return (
    repoPaths(command).some((path) => runners.includes(path)) ||
    [...command.matchAll(PNPM_SCRIPT)].some(([, name]) => runners.includes(name))
  )
}

const RUN =
  /\b(?:node|tsx|python3?|bash|sh|swift)(?:\s+-[-\w]+)*\s+(?:\.\/)?((?:verification|scripts)\/[^\s"'`;|&()<>\\]+)/g

export function runPaths(command) {
  return [
    ...new Set(
      [...command.matchAll(RUN)].map(([, named]) => repoPath(named)).filter(Boolean),
    ),
  ]
}

export function scriptedChecks(text) {
  const block = /^const checks = \[([\s\S]*?)^\]/m.exec(text ?? "")?.[1] ?? ""
  return [...block.matchAll(/\bname: "([^"]+)"/g)].map(
    (match) => `${RUN_ALL_DIR}/${match[1]}.mjs`,
  )
}

function legacyNames(legacyLists, field) {
  return new Set(
    legacyLists.flatMap(({ list }) =>
      Array.isArray(list?.[field])
        ? list[field].filter((name) => typeof name === "string")
        : [],
    ),
  )
}

function unlistedRuns(command, placeOf, legacyLists, sources) {
  const checks = legacyNames(legacyLists, "checks")
  const chaos = legacyNames(legacyLists, "chaos")
  const chaosByPath = new Map(
    Object.entries(CHAOS_RUNNERS).map(([name, runner]) => [runner.path, name]),
  )
  const problems = []
  for (const path of runPaths(command)) {
    if (placeOf(path) === undefined) continue
    if (path === STRESS_RUNNER || path === PAIR_RUNNER) continue
    if (chaosByPath.has(path)) {
      if (!chaos.has(chaosByPath.get(path)))
        problems.push(`runs ${path}, a chaos runner no legacy.json chaos lists`)
    } else if (path === SCRIPTED_RUNNER) {
      for (const check of scriptedChecks(sources[SCRIPTED_RUNNER]))
        if (!checks.has(check))
          problems.push(
            `runs ${path}, which runs ${check}, which no legacy.json checks lists`,
          )
    } else if (!checks.has(path))
      problems.push(`runs ${path}, an old check no legacy.json checks lists`)
  }
  return problems
}

function workflowFailures(places, files, sources, workflows, legacyLists, scripts) {
  const failures = []
  const fileSet = new Set(files)
  const guardedDirs = guardedDirectories(places)
  const { placeOf } = placeLookup(places)
  const runners = stressRunners(scripts)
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
  const folders = folderSet(files)
  for (const { path, text } of workflows) {
    text.split("\n").forEach((line, index) => {
      if (line.trimStart().startsWith("#")) return
      const where = `${path}:${index + 1}`
      const command = resolvedCommand(line, scripts)
      for (const named of new Set(repoPaths(line))) {
        if (folders.has(named)) continue
        if (!oldPlaceFile(named, places, guardedDirs)) continue
        const listed = places.some(({ place }) => covers(place, named))
        if (!fileSet.has(named) || !listed)
          failures.push(
            `${where}: names ${named}, an old place that ${fileSet.has(named) ? "is not listed" : "does not exist"}; the change that deletes it also deletes this line`,
          )
      }
      for (const problem of unlistedRuns(command, placeOf, legacyLists, sources))
        failures.push(
          `${where}: ${problem}; list it in its area's legacy.json, or delete this line with it`,
        )
      if (!command.split("\n").some((run) => runsStress(run, runners))) return
      for (const kind of new Set(
        [...command.matchAll(/--only[\s=]+([\w,-]+)/g)].flatMap(([, value]) =>
          value.split(",").filter(Boolean),
        ),
      ))
        if (!kinds.has(kind))
          failures.push(
            `${where}: --only ${kind} is not a stress or pair step of any legacy.json; the change that deletes it also deletes this line`,
          )
      if (knobs.size === 0) return
      for (const knob of new Set(
        [...command.matchAll(/--(\w+)[\s=]+\d/g)].map(([, knob]) => knob),
      ))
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

function receiptFailures(places, base, receipts) {
  const failures = []
  const listed = new Set(places.map(({ place }) => place.path))
  const receipted = new Map()
  for (const receipt of receipts) {
    if (receipt.error !== undefined) {
      failures.push(`${receipt.path}: ${receipt.error}`)
      continue
    }
    receipted.set(receipt.area, new Set(receipt.replaced))
    for (const path of receipt.replaced)
      if (listed.has(path))
        failures.push(
          `${receipt.path}: ${path} is still on an old-place list; a replaced place is deleted, so it leaves the list in the same change`,
        )
  }
  if (base?.lists === undefined) return failures
  for (const area of AREAS) {
    const list = areaOldPlaces(area)
    for (const path of base.lists.get(list) ?? [])
      if (!listed.has(path) && !receipted.get(area)?.has(path))
        failures.push(
          `${list}: ${path} was listed at ${base.ref} and is gone; add it to ${areaReplacedList(area)} with the (rule, scenario) cases that replace it (docs/design/eval-suite.md)`,
        )
  }
  return failures
}

export const ENGINE = `${EVAL_ROOT}/src/`

function engineFailures(places, sources) {
  const { placeOf, under } = placeLookup(places)
  const failures = []
  for (const [file, text] of Object.entries(sources)) {
    if (!file.startsWith(ENGINE) || !SOURCE.test(file)) continue
    for (const target of relativeImports(file, text)) {
      const found = placeOf(target) ?? under(target)[0]
      if (found !== undefined)
        failures.push(
          `${file}: imports ${target}, an old place (phase ${found.place.phase}); the engine depends on no old file, so move what it needs into ${ENGINE}`,
        )
    }
  }
  return failures
}

export function lastAreaFailures(lists, bridgeExists) {
  const counts = lists.map(({ path, places: entries }) => ({
    path,
    count: Array.isArray(entries) ? entries.length : 0,
  }))
  const areas = counts.filter(({ path }) => path !== CENSUS_OLD_PLACES)
  if (areas.length === 0 || areas.some(({ count }) => count > 0)) return []
  const failures = []
  const shared = counts.find(({ path }) => path === CENSUS_OLD_PLACES)?.count ?? 0
  if (shared > 0)
    failures.push(
      `${CENSUS_OLD_PLACES}: every area list is empty, so the pull request that emptied the last one also deletes these ${shared} ${FINAL_PHASE} entries and their files`,
    )
  if (bridgeExists)
    failures.push(
      `${LEGACY_BRIDGE}: every area list is empty, so the pull request that emptied the last one also deletes the bridge`,
    )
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
  scripts = {},
  workflows = [],
  receipts = [],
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
  failures.push(...lastAreaFailures(lists, bridgeExists))
  failures.push(...guardFailures(places, files))
  failures.push(...additionFailures(places, base, stepsStillOpen(present)))
  failures.push(...legacyFailures(places, files, legacyLists, bridgeExists))
  failures.push(...receiptFailures(places, base, receipts))
  failures.push(...engineFailures(places, sources))
  failures.push(...referenceFailures(places, files, sources, scripts))
  failures.push(...pointerFailures(places, files, sources, scripts))
  failures.push(
    ...workflowFailures(places, files, sources, workflows, legacyLists, scripts),
  )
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
  const lists = new Map()
  for (const path of OLD_PLACE_LISTS) {
    const text = show(["show", `${ref}:${path}`])
    if (text === undefined) continue
    const listed = JSON.parse(text).map((place) => place.path)
    lists.set(path, listed)
    for (const each of listed) paths.add(each)
  }
  return lists.size > 0 ? { ref, paths, lists } : null
}

function workflowTexts(root) {
  const dir = join(root, WORKFLOWS)
  if (!existsSync(dir)) return []
  return readdirSync(dir)
    .filter((name) => /\.ya?ml$/.test(name))
    .sort()
    .map((name) => ({
      path: `${WORKFLOWS}/${name}`,
      text: readText(join(dir, name)),
    }))
}

export function lineFeeds(text) {
  return text.replaceAll("\r\n", "\n")
}

function readText(path) {
  return lineFeeds(readFileSync(path, "utf8"))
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
  const sources = {}
  for (const file of files) {
    if (!readsReferences(file) && file !== STRESS_PLAN) continue
    if (!statSync(join(root, file)).isFile()) continue
    const text = readText(join(root, file))
    if (!text.includes("\0")) sources[file] = text
  }
  const receipts = AREAS.filter((area) =>
    existsSync(join(root, areaReplacedList(area))),
  ).map((area) => {
    const path = areaReplacedList(area)
    try {
      const read = parseReplaced(readText(join(root, path)), path)
      if (read.area !== area) return { path, area, error: `names area ${read.area}` }
      return { path, area, replaced: read.replaced.map((entry) => entry.path) }
    } catch (error) {
      return { path, area, error: error.message }
    }
  })
  const evalManifest = join(root, EVAL_PACKAGE)
  const pin = existsSync(evalManifest)
    ? mockAgentsPin(readFileSync(evalManifest, "utf8"))
    : undefined
  const manifest = join(root, PACKAGE)
  const scripts = existsSync(manifest)
    ? packageScripts(readFileSync(manifest, "utf8"))
    : {}
  return {
    lists,
    files,
    legacyLists,
    bridgeExists,
    base: baseLists(process.env, (args) => git(root, args)),
    present: shippedByRepo({ pin }),
    sources,
    scripts,
    workflows: workflowTexts(root),
    receipts,
  }
}
