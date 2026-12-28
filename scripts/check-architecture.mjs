#!/usr/bin/env node
/**
 * Contract checks for docs/codebase-structure.md and docs/ARCHITECTURE.md.
 * Failures are the rule plus the file that broke it — not a style opinion.
 */
import { existsSync, readdirSync, readFileSync, statSync } from "node:fs"
import { execFileSync } from "node:child_process"
import { dirname, join, relative } from "node:path"
import { fileURLToPath } from "node:url"
import {
  hasImmediateDesktopCfg,
  hasNoImmediateCfg,
} from "./architecture/platform-boundaries.mjs"
import { overlayPlacementViolations } from "./architecture/overlay-placement.mjs"
import { cloudAddressViolations } from "./architecture/cloud-address.mjs"
import { relayLegViolations } from "./architecture/relay-legs.mjs"
import { setupGatePlacementViolations } from "./architecture/setup-gate-placement.mjs"
import { standDownPlacementViolations } from "./architecture/stand-down-placement.mjs"
import { blockingRunViolations } from "./architecture/blocking-runs.mjs"
import { environmentPortViolations } from "./architecture/environment-port.mjs"
import { agentProgramViolations } from "./architecture/agent-programs.mjs"
import {
  policyEngineDependencyViolations,
  policyEngineViolations,
  testCodeFiles,
} from "./architecture/policy-engine.mjs"
import { composerBudgetViolations } from "./architecture/composer-budget.mjs"
import { wholeWorkspaceViolations } from "./architecture/whole-workspace.mjs"
import { conversationImportAllowed } from "./architecture/conversation-boundary.mjs"
import { importedPaths } from "./architecture/imported-paths.mjs"
import { splitPanesBoundaryViolations } from "./architecture/split-panes-boundary.mjs"
import { desktopVerticalViolations } from "./architecture/desktop-verticals.mjs"
import { sampleBoundaryViolations } from "./architecture/sample-boundary.mjs"
import { workspaceShellSplitViolations } from "./architecture/workspace-shell-split.mjs"
import { teamsGatewayRuleViolations } from "./architecture/teams-gateway-rules.mjs"
import { personNameViolations } from "./architecture/person-names.mjs"
import { streamOwnerViolations } from "./architecture/stream-owners.mjs"
import { answerListViolations } from "./architecture/answer-lists.mjs"
import { AREA_HANDLERS, areaHandlerFailures } from "./architecture/area-handlers.mjs"
import { CRATE_INCLUDES, crateIncludeFailures } from "./architecture/crate-includes.mjs"
import { testFeatureFailures } from "./architecture/test-features.mjs"
import {
  normalizedPath,
  rustBoundaryViolations,
  workspaceRustSourceRoots,
} from "./architecture/rust-boundaries.mjs"
import { withoutComments } from "./architecture/without-comments.mjs"
import { tsconfigTextViolations } from "./nessa-ui-paths.mjs"
import { logicalGatewayFailures } from "./architecture/logical-gateway.mjs"
import { storeOwnerFailures } from "./architecture/store-owners.mjs"
import { radixIndexViolations } from "./architecture/radix-index.mjs"
import { linkedPackages, tenantGlobalFailures } from "./architecture/tenant-globals.mjs"
import { oldPlaceFailures, readOldPlaceInputs } from "./architecture/eval-old-places.mjs"
import { workflowSecurityViolations } from "./architecture/workflow-security.mjs"
import {
  CATALOG_REVISION,
  catalogFileFailures,
  catalogMembers,
  catalogRevisionBase,
  catalogRevisionFailures,
  readsCatalogFile,
} from "./architecture/catalog-files.mjs"
import {
  authForStoresDependencyViolations,
  authForStoresFailures,
  namesAuthForStores,
} from "./architecture/auth-for-stores.mjs"
import {
  engineRunnerNameFailures,
  namesEngineRunner,
} from "./architecture/engine-runner-names.mjs"
import { isRustProduct } from "./architecture/rust-names.mjs"
import { sdkRootFailures } from "./architecture/sdk-root.mjs"
import {
  mcpClientNameFailures,
  namesMcpClient,
} from "./architecture/mcp-client-names.mjs"
import { featureRuleFailures } from "./architecture/feature-rules.mjs"
import { evalBuildFailures } from "./architecture/eval-build.mjs"
import { coreCrateViolations } from "./architecture/core-crates.mjs"
import { gitBase } from "./check-changed.mjs"
import {
  CRATE_LAYERS,
  crateLayerBase,
  crateLayerFailures,
  withEmptyAreas,
} from "./architecture/crate-layers.mjs"
import {
  REBUILD_BUDGETS,
  crateSizes,
  rebuildBudgetFailures,
  rebuildCosts,
} from "./architecture/rebuild-cost.mjs"
import {
  CRATE_SIZE_BUDGETS,
  crateSizeFailures,
  parseCrateSizeBudgets,
} from "./architecture/crate-size.mjs"

const root = join(dirname(fileURLToPath(import.meta.url)), "..")
const src = join(root, "src")
const failures = []

function walk(dir) {
  const files = []
  for (const name of readdirSync(dir)) {
    const path = join(dir, name)
    if (statSync(path).isDirectory()) files.push(...walk(path))
    else if (/\.(ts|tsx|js|mjs)$/.test(name)) files.push(path)
  }
  return files
}

function featureFiles() {
  return readdirSync(join(root, "design/features"), { recursive: true })
    .filter((name) => name.endsWith(".md"))
    .map((name) => join("design/features", name))
    .map((file) => [file, readFileSync(join(root, file), "utf8")])
}

function rel(path) {
  return normalizedPath(relative(root, path))
}

function fail(path, rule) {
  failures.push(`${rel(path)}: ${rule}`)
}

function rustFiles(directory) {
  const files = []
  for (const name of readdirSync(directory)) {
    const path = join(directory, name)
    if (statSync(path).isDirectory()) files.push(...rustFiles(path))
    else if (name.endsWith(".rs")) files.push(path)
  }
  return files
}

const metadata = JSON.parse(
  execFileSync("cargo", ["metadata", "--no-deps", "--format-version", "1"], {
    cwd: root,
    encoding: "utf8",
  }),
)
// Test code is what `#[cfg(test)]` declarations load, read before any rule
// that exempts it (the policy engine's placement, ADR 803).
const rustSources = new Map()
for (const rustRoot of workspaceRustSourceRoots(root, metadata)) {
  const source = join(rustRoot, "src")
  if (!existsSync(source)) continue
  for (const file of rustFiles(source))
    rustSources.set(rel(file), readFileSync(file, "utf8"))
}
const rustTargetRoots = metadata.packages.flatMap((pkg) =>
  pkg.targets.map((target) => rel(target.src_path)),
)
const rustTests = testCodeFiles(rustSources, rustTargetRoots)
for (const pkg of metadata.packages) {
  for (const violation of policyEngineDependencyViolations(pkg.dependencies))
    fail(pkg.manifest_path, violation)
  for (const violation of authForStoresDependencyViolations(pkg.dependencies))
    fail(pkg.manifest_path, violation)
}
for (const failure of coreCrateViolations(metadata.packages, rustSources, root))
  failures.push(failure)
for (const rustRoot of workspaceRustSourceRoots(root, metadata)) {
  const source = join(rustRoot, "src")
  if (!existsSync(source)) continue
  for (const file of rustFiles(source)) {
    const text = readFileSync(file, "utf8")
    for (const violation of rustBoundaryViolations(rel(file), text)) {
      fail(file, violation)
    }
    for (const violation of overlayPlacementViolations(rel(file), text)) {
      fail(file, violation)
    }
    for (const violation of cloudAddressViolations(
      rel(file),
      text,
      rustTests.has(rel(file)),
    )) {
      fail(file, violation)
    }
    for (const violation of relayLegViolations(
      rel(file),
      text,
      rustTests.has(rel(file)),
    )) {
      fail(file, violation)
    }
    for (const violation of policyEngineViolations(
      rel(file),
      text,
      rustTests.has(rel(file)),
    )) {
      fail(file, violation)
    }
    for (const violation of radixIndexViolations(text)) {
      fail(file, violation)
    }
  }
}

if (existsSync(join(src, "utils.ts")) || existsSync(join(src, "utils.tsx"))) {
  fail(join(src, "utils.ts"), "there is no utils module")
}

// Entry points, and the dev-only previews that are entry points too: each one
// composes a vertical from outside rather than adding feature code to the root.
const srcRootAllowed = new Set([
  "main.tsx",
  "store.ts",
  "icon-preview.tsx",
  "transcript-preview.tsx",
  "messages-preview.tsx",
])
for (const name of readdirSync(src)) {
  const path = join(src, name)
  if (statSync(path).isFile() && /\.(ts|tsx)$/.test(name) && !srcRootAllowed.has(name)) {
    fail(path, "src root is the composition root; feature code belongs in a vertical")
  }
}

for (const file of walk(join(root, "packages/nessa-client/src"))) {
  const path = rel(file)
  const isTest = /\.test\.tsx?$/.test(path)
  for (const violation of cloudAddressViolations(
    path,
    readFileSync(file, "utf8"),
    isTest,
  )) {
    fail(file, violation)
  }
}

for (const file of walk(src)) {
  const text = readFileSync(file, "utf8")
  const path = rel(file)
  const imports = importedPaths(text)
  const inComposition = path.startsWith("src/composition/")
  for (const violation of setupGatePlacementViolations(path, text)) {
    fail(file, violation)
  }
  const isTest = /\.test\.tsx?$/.test(path)
  for (const violation of cloudAddressViolations(path, text, isTest)) {
    fail(file, violation)
  }
  // A vertical's `testing.ts` is how another vertical's tests reach what they
  // need without importing internals. Product code has no business there: it
  // would be a second, unchecked public surface.
  if (!/\.(test\.tsx?|states\.tsx)$|\/testing\//.test(path)) {
    if (imports.some((item) => /(?:^|\/)testing$/.test(item)))
      fail(file, "only tests import a vertical's testing entry")
  }
  // Test fixtures must not introduce model imports across the public boundary.
  if (!path.startsWith("src/conversation/") && path.endsWith(".test.ts")) {
    if (imports.some((item) => /(?:^|\/)conversation\/model(?:\/|$)/.test(item))) {
      fail(
        file,
        "external tests use public contracts or literal fixtures, not conversation model internals",
      )
    }
  }

  if (
    !inComposition &&
    path !== "src/main.tsx" &&
    path !== "src/store.ts" &&
    !path.endsWith(".test.ts")
  ) {
    if (imports.some((item) => /(?:^|\/)composition(?:\/|$)/.test(item))) {
      fail(file, "features must not import the composition root")
    }
  }

  // Every vertical, not a list of them. These rules used to name `conversation`
  // and `session`, so a feature that grew a `model/` or `application/` later —
  // `panel/` did — got no rules at all and its first React import passed. The
  // layer a file is in is what decides what it may import, whichever feature it
  // belongs to — a vertical nested in another, like `desktop/workspace/`,
  // included: the feature is everything before the first layer folder.
  const vertical = /^src\/(.+?)\/(model|application)\//.exec(path)
  const feature = vertical?.[1]
  const layer = vertical?.[2]
  const inLayerRules = Boolean(vertical) && !path.endsWith(".test.ts")

  if (inLayerRules && layer === "model") {
    if (
      imports.some((item) => /(?:^|\/)(?:application|adapters|ui)(?:\/|$)/.test(item))
    ) {
      fail(file, `${feature} model imports nothing outward`)
    }
    // A client SDK is outward too: a model states product rules in its own
    // terms, and the adapter that talks to the gateway is where they meet the
    // wire's. Written as a refusal with named exceptions rather than a list of
    // features to check, so a vertical that grows a model later is held to this
    // from its first line instead of from whenever somebody adds it here.
    //
    // `session` is design: that model *is* the wire session, and describing it
    // in other words would be describing something else. `onboarding` is not —
    // `model/shortcut-display.ts` reads the generated `ShortcutsDocument` to
    // find the summon accelerator, which is the same leak this rule exists to
    // stop. It is named here so it stays visible, and so that removing it is a
    // change to that vertical rather than a precondition for this one.
    const modelMayReadTheWire = feature === "session" || feature === "onboarding"
    if (
      !modelMayReadTheWire &&
      imports.some(
        (item) => item === "@nessa/client" || item.startsWith("@nessa/client/"),
      )
    )
      fail(file, `${feature} model does not import the client SDK`)
  }

  if (inLayerRules && layer === "application") {
    if (imports.some((item) => /(?:^|\/)adapters(?:\/|$)/.test(item))) {
      fail(file, `${feature} use cases import the model and ports, not adapters`)
    }
    if (imports.some((item) => /(?:^|\/)ui(?:\/|$)/.test(item))) {
      fail(file, `${feature} use cases must not import the UI`)
    }
  }

  if (inLayerRules) {
    if (/from\s+["']react["']/.test(text) || /from\s+["']react\//.test(text)) {
      fail(file, `${feature} model/use cases must not import React`)
    }
    // Nor a React component library, even for a type: the model's values are
    // its own, and the UI maps them to a component's props.
    if (/from\s+["']@nessa-ui\/react(?:["'/])/.test(text)) {
      fail(
        file,
        `${feature} model/use cases must not import the UI library (@nessa-ui/react)`,
      )
    }
    if (/@tauri-apps/.test(text)) {
      fail(file, `${feature} model/use cases must not import the host`)
    }
    if (/redux/i.test(text)) {
      fail(file, `${feature} model/use cases must not import the store`)
    }
  }

  for (const violation of wholeWorkspaceViolations(path, text)) {
    fail(file, violation)
  }

  if (
    path.startsWith("src/conversation/") &&
    /from\s+["'][^"']*\/host(?:\/window)?["']/.test(text)
  ) {
    fail(file, "the conversation vertical does not talk to the host; the panel does")
  }

  if (path.startsWith("src/conversation/ui/")) {
    if (/application\/internal/.test(text) || /application\/usecases/.test(text)) {
      fail(file, "the UI reads the projection; it does not import gateway internals")
    }
    if (/Linux[A-Z]/.test(text) || /data-host=/.test(text)) {
      fail(file, "host policy belongs in src/host, as a HostFeatures field")
    }
  }

  if (!path.startsWith("src/conversation/") && !path.endsWith(".test.ts")) {
    for (const item of imports) {
      if (conversationImportAllowed(path, item, inComposition)) continue
      fail(file, "other modules import public conversation contracts, not its internals")
    }
  }

  for (const violation of splitPanesBoundaryViolations(path, imports)) {
    fail(file, violation)
  }

  for (const violation of desktopVerticalViolations(path, imports)) {
    fail(file, violation)
  }

  for (const violation of sampleBoundaryViolations(path, imports)) {
    fail(file, violation)
  }

  for (const violation of workspaceShellSplitViolations(path, imports)) {
    fail(file, violation)
  }

  for (const violation of teamsGatewayRuleViolations(path, withoutComments(text))) {
    fail(file, violation)
  }

  for (const violation of personNameViolations(path, withoutComments(text))) {
    fail(file, violation)
  }

  for (const violation of streamOwnerViolations(path, withoutComments(text))) {
    fail(file, violation)
  }

  if (!path.startsWith("src/session/") && !path.endsWith(".test.ts")) {
    for (const item of imports) {
      if (!/(?:^|\/)session(?:\/|$)/.test(item) && !item.endsWith("/session")) continue
      // Avoid matching "session" inside unrelated paths; require session segment.
      if (!/(?:^|[./])session(?:\/|$)/.test(item)) continue
      const barrel = /(?:^|\/)session$/.test(item) || /(?:^|\/)session\/index$/.test(item)
      const slice = /session\/adapters\/store\/slice$/.test(item)
      if (inComposition && /\/(?:adapters\/|application\/ports$)/.test(item)) continue
      if (path === "src/store.ts" && slice) continue
      if (barrel) continue
      fail(file, "other modules import the session barrel, not its internals")
    }
  }

  if (path.startsWith("src/session/ui/")) {
    if (/adapters\/client/.test(text) || /adapters\/lifecycle/.test(text)) {
      fail(file, "session UI reads the projection; it does not open the socket")
    }
  }

  if (
    path.startsWith("src/session/model/") &&
    !path.endsWith(".test.ts") &&
    imports.some((item) => /(?:^|\/)(?:adapters|ui)(?:\/|$)/.test(item))
  ) {
    fail(file, "session model imports nothing outward")
  }

  if (
    /from\s+["']@tauri-apps(?:\/[^"']*)?["']/.test(text) ||
    /import\(\s*["']@tauri-apps/.test(text)
  ) {
    if (path !== "src/host/window.ts") {
      fail(file, "only src/host/window.ts may import @tauri-apps")
    }
  }

  if (!path.startsWith("src/host/") && /hostKind\s*===/.test(text)) {
    fail(file, "hostKind === belongs in src/host, as a HostFeatures field")
  }

  if (path.endsWith("/app.tsx") && /\buseEffect\b/.test(text)) {
    fail(file, "app.tsx renders; effects belong in a hook")
  }

  // The setup window is created hidden and revealed by its own page. A hidden
  // macOS window is never drawn, so that page is served no animation frames:
  // anything the reveal waits on a frame for, it waits on for good. Setup then
  // runs — sound and all — behind a window nobody ever sees.
  const revealsTheSetupWindow =
    path === "src/onboarding/ui/setup-gate.tsx" || path === "src/host/window.ts"
  if (revealsTheSetupWindow && /requestAnimationFrame\s*\(/.test(text)) {
    fail(
      file,
      "the setup window is hidden until its page reveals it, and a hidden window is served no animation frames; see src/onboarding/ui/reveal-on-first-render.ts",
    )
  }

  if (path === "src/store.ts" && /from\s+["']\.\/app["']/.test(text)) {
    fail(file, "the store must not import the panel chrome")
  }

  // Whether this surface can say where a file is decides two things that have
  // to agree: the notice over the composer, and the sentence a refused send
  // gets. They disagreed, because the panel asked the host and composition
  // asked it again — one fact with two readers is a seam that generates the
  // divergence it was meant to prevent. The conversation vertical is already
  // barred from the host above; the panel is the other reader, and it takes
  // the answer as `canChoosePaths` instead of asking.
  if (
    path.startsWith("src/panel/") &&
    !path.endsWith(".test.ts") &&
    /hasNativeHost\s*\(/.test(text)
  ) {
    fail(
      file,
      "the panel takes canChoosePaths from composition; it does not ask the host again",
    )
  }

  if (path.endsWith("/app.tsx") && /Linux[A-Z]/.test(text)) {
    fail(
      file,
      "host policy belongs in src/host; do not name Linux components in the chrome",
    )
  }
}

// The ceiling over the composer's notices is a stylesheet rule, so nothing
// else in this file would notice it being deleted.
const stylesheet = join(src, "styles.css")
for (const violation of composerBudgetViolations(readFileSync(stylesheet, "utf8"))) {
  fail(stylesheet, violation)
}

// This gate runs on the Rust jobs, where there is no `pnpm install` and so no
// `node_modules` at all — `.github/workflows/local-auth.yml` runs it and its
// tests with bare Node before the gateway harness is even built. So everything
// it reaches may import Node and its own neighbours and nothing else. That was
// the design and nothing said so: a rule here grew a `typescript` import, every
// local run passed, and four CI jobs died on the first line of the script. A
// check that needs a parser belongs in `scripts/eslint/`, which runs where the
// dependencies are.
const architecture = join(root, "scripts", "architecture")
for (const file of [
  join(root, "scripts", "check-architecture.mjs"),
  join(root, "scripts", "check-runtime-dependencies.mjs"),
  join(root, "scripts", "nessa-ui-paths.mjs"),
  ...walk(architecture),
]) {
  const text = readFileSync(file, "utf8")
  // A side-effect import and a dynamic one reach a package just as surely as a
  // named one, so all three are read. Anchored to the start of a line, which is
  // also what keeps a comment about imports from reading as one.
  const specifiers = [
    ...importedPaths(text),
    ...[...withoutComments(text).matchAll(/^\s*import\s*\(?\s*["']([^"']+)["']/gm)].map(
      (match) => match[1],
    ),
  ]
  for (const specifier of specifiers) {
    if (specifier.startsWith("node:") || specifier.startsWith(".")) continue
    fail(
      file,
      `the architecture check imports "${specifier}"; it runs on the Rust jobs with bare Node and no node_modules, so it may import node: builtins and its own neighbours and nothing else`,
    )
  }
}

const desktopRetirementBoundaries = [
  {
    path: "crates/nessa-server/src/composition/root.rs",
    declaration: "use crate::desktop_runtime::application::{",
  },
  {
    path: "crates/nessa-conversation/src/desktop_runtime/application/mod.rs",
    declaration: "mod retirement;",
  },
  {
    path: "crates/nessa-conversation-local/src/desktop_runtime/mod.rs",
    declaration: "mod files;",
  },
  {
    path: "crates/nessa-conversation/src/desktop_runtime/domain/mod.rs",
    declaration: "pub use retirement::{",
  },
  {
    path: "crates/nessa-conversation/src/desktop_runtime/domain/retirement.rs",
    declaration: "pub struct RetirementRequest",
  },
  {
    path: "crates/nessa-conversation/src/desktop_runtime/domain/retirement.rs",
    declaration: "pub struct RetirementFence",
  },
  {
    path: "crates/nessa-conversation/src/desktop_runtime/domain/retirement.rs",
    declaration: "pub struct RetirementCause",
  },
  {
    path: "crates/nessa-conversation/src/desktop_runtime/domain/retirement.rs",
    declaration: "pub fn validate_retirement_evidence",
  },
  {
    path: "crates/nessa-conversation/src/application/service/ending/retire.rs",
    declaration: "pub fn retirement_cause",
  },
  {
    path: "crates/nessa-server/src/composition/root.rs",
    declaration: "let retirement_clock",
  },
  {
    path: "crates/nessa-server/src/composition/root.rs",
    declaration: "let retirement_files",
  },
]

for (const boundary of desktopRetirementBoundaries) {
  const file = join(root, boundary.path)
  const text = readFileSync(file, "utf8")
  if (!hasImmediateDesktopCfg(text, boundary.declaration)) {
    fail(
      file,
      "managed gateway retirement is a native desktop capability; gate its module boundary so unsupported targets do not compile unused lifecycle code",
    )
  }
}

const portableRuntimeBoundaries = [
  {
    path: "crates/nessa-conversation/src/desktop_runtime/domain/mod.rs",
    declaration: "pub use retirement::RunningRuntime;",
  },
  {
    path: "crates/nessa-conversation/src/desktop_runtime/domain/retirement.rs",
    declaration: "pub struct RunningRuntime",
  },
]

for (const boundary of portableRuntimeBoundaries) {
  const file = join(root, boundary.path)
  const text = readFileSync(file, "utf8")
  if (!hasNoImmediateCfg(text, boundary.declaration)) {
    fail(
      file,
      "runtime incarnation identity is portable health evidence; do not hide it behind a target cfg",
    )
  }
}

// The Environment port's one adapter, and who may name the port (ADR 252).
for (const crate of readdirSync(join(root, "crates"))) {
  const source = join(root, "crates", crate, "src")
  if (!existsSync(source)) continue
  for (const file of rustFiles(source)) {
    const text = readFileSync(file, "utf8")
    for (const violation of [
      ...environmentPortViolations(rel(file), text),
      ...agentProgramViolations(rel(file), text),
      ...blockingRunViolations(rel(file), text),
    ])
      fail(file, violation)
  }
}

// TypeScript cannot import the design system's path table the way Vite and
// Vitest do, so its copy in `tsconfig.json` is held to the table here.
{
  const file = join(root, "tsconfig.json")
  for (const violation of tsconfigTextViolations(readFileSync(file, "utf8")))
    fail(file, violation)
}

// A script rather than product source, so it is read by path rather than by
// the walk over `src/`.
{
  const file = join(root, "scripts/dev-agent-config.mjs")
  const text = readFileSync(file, "utf8")
  for (const violation of standDownPlacementViolations(rel(file), text)) {
    fail(file, violation)
  }
}

for (const failure of logicalGatewayFailures(
  root,
  rustSources,
  undefined,
  rustTargetRoots,
))
  failures.push(failure)
for (const failure of storeOwnerFailures(rustSources)) failures.push(failure)
{
  const linked = linkedPackages(metadata.packages)
  const roots = metadata.packages
    .filter((pkg) => linked.has(pkg.name))
    .map((pkg) => `${rel(dirname(pkg.manifest_path))}/src`)
  for (const failure of tenantGlobalFailures(rustSources, { roots, tests: rustTests }))
    failures.push(failure)
}

{
  const product = (name) =>
    JSON.parse(readFileSync(join(root, "protocol/product", name), "utf8"))
  for (const violation of answerListViolations(
    root,
    product("v1.json"),
    product("manifest.json"),
  ))
    failures.push(`protocol/product/v1.json: ${violation}`)
}

{
  const files = execFileSync(
    "git",
    ["ls-files", "--cached", "--others", "--exclude-standard"],
    {
      cwd: root,
      encoding: "utf8",
      maxBuffer: 256 * 1024 * 1024,
    },
  )
    .split("\n")
    .filter((file) => file && existsSync(join(root, file)))
  for (const failure of oldPlaceFailures(readOldPlaceInputs(root, files)))
    failures.push(failure)
  for (const failure of evalBuildFailures(files, (path) =>
    readFileSync(join(root, path), "utf8"),
  ))
    failures.push(failure)
  const authForStoresNames = []
  const mcpClientNames = []
  const engineRunnerNames = []
  const rustProduct = []
  const catalogSources = {}
  for (const file of files) {
    if (!/\.(rs|mjs|js|ts|tsx|sh)$/.test(file) || !statSync(join(root, file)).isFile())
      continue
    const text = readFileSync(join(root, file), "utf8")
    if (readsCatalogFile(file, text)) catalogSources[file] = text
    if (namesAuthForStores(file, text)) authForStoresNames.push(file)
    if (namesMcpClient(file, text, rustTests.has(file))) mcpClientNames.push(file)
    if (isRustProduct(file) && !rustTests.has(file)) rustProduct.push([file, text])
    if (namesEngineRunner(file, text, rustTests.has(file))) engineRunnerNames.push(file)
  }
  for (const failure of catalogFileFailures(catalogSources)) failures.push(failure)
  failures.push(...authForStoresFailures(authForStoresNames))
  failures.push(...mcpClientNameFailures(mcpClientNames))
  failures.push(...engineRunnerNameFailures(engineRunnerNames))
  failures.push(...sdkRootFailures(rustProduct))
  failures.push(...featureRuleFailures(featureFiles()))
  const show = (args) => {
    try {
      return execFileSync("git", args, {
        cwd: root,
        encoding: "utf8",
        stdio: ["ignore", "pipe", "ignore"],
      })
    } catch {
      return undefined
    }
  }
  const headText = (path) =>
    existsSync(join(root, path)) ? readFileSync(join(root, path), "utf8") : undefined
  const crateLayers = JSON.parse(headText(CRATE_LAYERS))
  const placedPackages = metadata.packages.map((pkg) => ({
    ...pkg,
    manifest: relative(root, pkg.manifest_path).replaceAll("\\", "/"),
  }))
  const localBase = () => gitBase((args) => show(args) ?? null)
  for (const failure of crateLayerFailures(
    placedPackages,
    crateLayers,
    withEmptyAreas(crateLayerBase(process.env, show, localBase), show),
  ))
    failures.push(failure)
  for (const failure of testFeatureFailures(placedPackages)) failures.push(failure)
  const rustFiles = new Map(
    files.filter((file) => file.endsWith(".rs")).map((file) => [file, headText(file)]),
  )
  for (const failure of areaHandlerFailures(
    rustFiles,
    placedPackages
      .filter((pkg) => crateLayers.crates[pkg.name]?.area)
      .map((pkg) => dirname(pkg.manifest)),
    JSON.parse(headText(AREA_HANDLERS)),
    crateLayers.pieces,
    crateLayerBase(process.env, show, localBase, AREA_HANDLERS)?.table,
  ))
    failures.push(failure)
  for (const failure of crateIncludeFailures(
    rustFiles,
    JSON.parse(headText(CRATE_INCLUDES)),
    placedPackages.map((pkg) => dirname(pkg.manifest)),
    crateLayerBase(process.env, show, localBase, CRATE_INCLUDES)?.table,
  ))
    failures.push(failure)
  const sizes = crateSizes(metadata.packages)
  for (const failure of rebuildBudgetFailures(
    rebuildCosts(metadata.packages, sizes),
    JSON.parse(headText(REBUILD_BUDGETS)),
    new Set(Object.keys(crateLayers.crates)),
  ))
    failures.push(failure)
  const manifests = new Map(placedPackages.map((pkg) => [pkg.name, pkg.manifest]))
  const crateSizeBudgets = parseCrateSizeBudgets(headText(CRATE_SIZE_BUDGETS))
  failures.push(...crateSizeBudgets.failures)
  if (crateSizeBudgets.budgets !== null) {
    for (const failure of crateSizeFailures(
      sizes,
      crateSizeBudgets.budgets,
      manifests,
      crateLayerBase(process.env, show, localBase, CRATE_SIZE_BUDGETS),
    ))
      failures.push(failure)
  }
  for (const failure of catalogRevisionFailures({
    base: catalogRevisionBase(process.env, show),
    head: {
      revision: headText(CATALOG_REVISION),
      members: catalogMembers(files, headText),
    },
  }))
    failures.push(failure)
}

function yamlFiles(dir) {
  if (!existsSync(dir)) return []
  const result = []
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    const full = join(dir, entry.name)
    if (entry.isDirectory()) result.push(...yamlFiles(full))
    else if (entry.name.endsWith(".yml") || entry.name.endsWith(".yaml"))
      result.push(full)
  }
  return result
}

for (const dir of [
  join(root, ".github", "workflows"),
  join(root, ".github", "actions"),
]) {
  for (const file of yamlFiles(dir)) {
    const text = readFileSync(file, "utf8")
    for (const violation of workflowSecurityViolations(rel(file), text)) {
      failures.push(violation)
    }
  }
}

if (failures.length > 0) {
  console.error("architecture check failed:\n")
  for (const line of failures) console.error(`  ${line}`)
  process.exit(1)
}

console.log("architecture check passed")
