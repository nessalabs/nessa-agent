import assert from "node:assert/strict"
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import test from "node:test"
import { fileURLToPath } from "node:url"

import { buildSteps, buildTestPlan } from "./just-test.mjs"
import { buildSpecIndex, planSpecForDiff } from "./spec-index.mjs"

const repoRoot = fileURLToPath(new URL("..", import.meta.url))

test("buildSpecIndex maps feature specs, canonical catalog metadata, Rust crates, src-tauri, Kani proofs, and TS tests", () => {
  const dir = mkdtempSync(join(tmpdir(), "spec-index-"))
  try {
    mkdirSync(join(dir, "design/features/demo"), { recursive: true })
    mkdirSync(join(dir, "crates/demo-core/src"), { recursive: true })
    mkdirSync(join(dir, "src-tauri/src"), { recursive: true })
    mkdirSync(join(dir, "src/demo"), { recursive: true })

    writeFileSync(
      join(dir, "design/features/demo/alpha.md"),
      [
        "# Alpha",
        "- **ALPHA-001** [provable]: Core invariant.",
        "- **ALPHA-002** [model]: State invariant.",
        "  Model rules: demo-alpha-state#Inv",
        "- **ALPHA-003**: Behavioral rule.",
        "```md",
        "- **FAKE-999**: Fenced example must be ignored.",
        "```",
      ].join("\n"),
    )
    writeFileSync(
      join(dir, "crates/demo-core/src/lib.rs"),
      [
        "#[kani::proof]",
        "fn proof_alpha_001_holds() {}",
        "#[test]",
        "fn spec_alpha_003_behaves() {}",
      ].join("\n"),
    )
    writeFileSync(
      join(dir, "src-tauri/src/host.rs"),
      "#[test]\nfn spec_host_001_opens() {}\n",
    )
    writeFileSync(
      join(dir, "src/demo/alpha.test.ts"),
      'test("[ALPHA-003|test|renders] works", () => {})\n',
    )

    const catalog = {
      documents: new Map([
        [
          "demo-alpha-state",
          {
            summary: {
              id: "demo-alpha-state",
              file: "services/demo/alpha-state.md",
              model: {
                spec: "tla/services/demo/AlphaState.tla",
                config: "tla/services/demo/AlphaState.cfg",
              },
            },
          },
        ],
        [
          "authoring",
          {
            summary: {
              id: "authoring",
              file: "authoring.md",
              model: null,
            },
          },
        ],
      ]),
    }

    const index = buildSpecIndex(dir, { catalog })
    const fromFeature = planSpecForDiff(["design/features/demo/alpha.md"], index)
    assert.deepEqual(fromFeature.features, ["design/features/demo/alpha.md"])
    assert.deepEqual(fromFeature.rulePrefixes, ["ALPHA"])
    assert.deepEqual(fromFeature.rustCrates, ["demo-core"])
    assert.deepEqual(fromFeature.kaniCrates, ["demo-core"])
    assert.deepEqual(fromFeature.tsTestFiles, ["src/demo/alpha.test.ts"])
    assert.deepEqual(fromFeature.modelPages, ["demo-alpha-state"])
    assert.equal(fromFeature.allModels, false)

    const fromTla = planSpecForDiff(
      ["docs/state/tla/services/demo/AlphaState.tla"],
      index,
    )
    assert.deepEqual(fromTla.modelPages, ["demo-alpha-state"])
    assert.deepEqual(fromTla.features, ["design/features/demo/alpha.md"])
    assert.equal(fromTla.allModels, false)

    const fromGuide = planSpecForDiff(["docs/state/authoring.md"], index)
    assert.deepEqual(fromGuide.modelPages, [])
    assert.equal(fromGuide.allModels, false)

    const noCatalogIndex = buildSpecIndex(dir)
    const unmappedTla = planSpecForDiff(
      ["docs/state/tla/services/demo/AlphaState.tla"],
      noCatalogIndex,
    )
    assert.deepEqual(unmappedTla.modelPages, [])
    assert.equal(unmappedTla.allModels, true)

    const fromTauri = planSpecForDiff(["src-tauri/src/host.rs"], index)
    assert.deepEqual(fromTauri.rustCrates, ["nessa-app"])
    assert.deepEqual(fromTauri.rulePrefixes, ["HOST"])
  } finally {
    rmSync(dir, { recursive: true, force: true })
  }
})

test("buildSpecIndex resolves real repo replay associations, inferred bindings, and runner partitioning", () => {
  const index = buildSpecIndex(repoRoot)
  assert.ok(index.featuresByFile.size > 200, "expected >200 feature files")
  assert.ok(index.rustRuleIdsByCrate.has("nessa-app"), "src-tauri spec tests indexed")

  const handover = planSpecForDiff(["design/features/agents/handover.md"], index)
  assert.deepEqual(handover.features, ["design/features/agents/handover.md"])
  assert.ok(handover.rulePrefixes.includes("HANDOVER"))
  assert.ok(handover.rustCrates.includes("nessa-handover-core"))
  assert.ok(handover.kaniCrates.includes("nessa-handover-core"))
  assert.equal(handover.allModels, false)

  const artifactDraft = planSpecForDiff(
    ["docs/state/tla/services/desktop/workspace/ArtifactDraft.tla"],
    index,
  )
  assert.deepEqual(artifactDraft.modelPages, ["desktop-workspace-artifact-draft"])
  assert.ok(artifactDraft.replayModels.includes("desktop-workspace-artifact-draft"))

  const calls = planSpecForDiff(["design/features/client/calls.md"], index)
  assert.ok(calls.modelPages.includes("client-call"))
  assert.ok(calls.replayModels.includes("client-call"))

  const shrinkPlan = buildTestPlan(["verification/eval/src/shrink.ts"], repoRoot)
  assert.ok(shrinkPlan.spec.replayModels.length === index.replays.length)
  const shrinkSteps = buildSteps("changed", shrinkPlan)
  assert.ok(
    shrinkSteps.some((step) => step.name.startsWith("state-replays")),
    "editing shared replay dependency shrink.ts must still run state-replays",
  )

  const evalWorldPlan = buildTestPlan(["design/features/tooling/eval-world.md"], repoRoot)
  const evalWorldSteps = buildSteps("spec", evalWorldPlan)
  const nodeSpecStep = evalWorldSteps.find((step) => step.name.startsWith("spec-node"))
  assert.ok(nodeSpecStep, "verification/eval spec tests must run under node --test")
  assert.equal(nodeSpecStep.args[0], "--test")
  assert.ok(
    nodeSpecStep.args.some((arg) => arg.startsWith("verification/eval/")),
    "node --test step should receive verification/eval test files",
  )
  const vitestSpecStep = evalWorldSteps.find((step) => step.name.startsWith("spec-ts"))
  if (vitestSpecStep) {
    assert.ok(
      vitestSpecStep.args.every((arg) => !arg.startsWith("verification/")),
      "vitest step must not receive verification/ node:test files",
    )
  }

  const agentCorePlan = buildTestPlan(["crates/nessa-agent-core/src/lib.rs"], repoRoot)
  assert.ok(agentCorePlan.spec.features.includes("design/features/agents/agent-api.md"))
  assert.ok(
    agentCorePlan.spec.modelPages.length > 0,
    "inferred feature from Rust edit must retain its model bindings",
  )
  const agentCoreModelSteps = buildSteps("models", agentCorePlan)
  assert.ok(
    agentCoreModelSteps.some((step) => step.name.startsWith("state-models")),
    "just test models on a crate with model-bound features must schedule state-models",
  )

  const allSpecPlan = buildTestPlan([], repoRoot, { all: true })
  const allSpecSteps = buildSteps("spec", allSpecPlan, { useNextest: false })
  const allRustStep = allSpecSteps.find((step) => step.name.startsWith("spec-rust"))
  assert.ok(allRustStep)
  assert.ok(allRustStep.args.includes("spec_"))
  assert.ok(allRustStep.args.includes("prop_"))
})

test("planSpecForDiff scopes Rust test-only edits to that crate and file prefixes while src edits expand fully", () => {
  const dir = mkdtempSync(join(tmpdir(), "spec-index-test-only-"))
  try {
    mkdirSync(join(dir, "design/features/demo"), { recursive: true })
    mkdirSync(join(dir, "crates/demo-a/src"), { recursive: true })
    mkdirSync(join(dir, "crates/demo-a/tests"), { recursive: true })
    mkdirSync(join(dir, "crates/demo-b/tests"), { recursive: true })
    mkdirSync(join(dir, "src/demo"), { recursive: true })

    writeFileSync(
      join(dir, "design/features/demo/alpha.md"),
      "- **ALPHA-001**: Alpha rule.\n- **BETA-001**: Beta rule.\n",
    )
    writeFileSync(join(dir, "crates/demo-a/src/lib.rs"), "pub fn run() {}\n")
    writeFileSync(
      join(dir, "crates/demo-a/tests/alpha.rs"),
      "#[test]\nfn spec_alpha_001_works() {}\n",
    )
    writeFileSync(
      join(dir, "crates/demo-a/tests/beta.rs"),
      "#[test]\nfn spec_beta_001_works() {}\n",
    )
    writeFileSync(
      join(dir, "crates/demo-a/tests/helper.rs"),
      "pub fn shared_fixture() {}\n",
    )
    writeFileSync(
      join(dir, "crates/demo-b/tests/alpha_other.rs"),
      "#[test]\nfn spec_alpha_001_other() {}\n",
    )
    writeFileSync(
      join(dir, "src/demo/alpha.test.ts"),
      'test("[ALPHA-001|test|works] ok", () => {})\n',
    )

    const index = buildSpecIndex(dir)

    const testOnly = planSpecForDiff(["crates/demo-a/tests/alpha.rs"], index)
    assert.deepEqual(testOnly.rustCrates, ["demo-a"])
    assert.deepEqual(testOnly.rulePrefixes, ["ALPHA"])
    assert.deepEqual(testOnly.ruleIds, ["ALPHA-001"])
    assert.deepEqual(testOnly.tsTestFiles, [])
    assert.deepEqual(testOnly.features, [])

    const helperAndTagged = planSpecForDiff(
      ["crates/demo-a/tests/helper.rs", "crates/demo-a/tests/alpha.rs"],
      index,
    )
    assert.deepEqual(helperAndTagged.rustCrates, ["demo-a"])
    assert.deepEqual(helperAndTagged.rulePrefixes, ["ALPHA", "BETA"])
    assert.deepEqual(helperAndTagged.ruleIds, ["ALPHA-001", "BETA-001"])
    assert.deepEqual(helperAndTagged.tsTestFiles, [])

    const srcEdit = planSpecForDiff(["crates/demo-a/src/lib.rs"], index)
    assert.deepEqual(srcEdit.rustCrates, ["demo-a", "demo-b"])
    assert.deepEqual(srcEdit.rulePrefixes, ["ALPHA", "BETA"])
    assert.deepEqual(srcEdit.tsTestFiles, ["src/demo/alpha.test.ts"])
    assert.deepEqual(srcEdit.features, ["design/features/demo/alpha.md"])
  } finally {
    rmSync(dir, { recursive: true, force: true })
  }

  const repoIndex = buildSpecIndex(repoRoot)
  const breadTestOnly = planSpecForDiff(
    ["crates/nessa-conversation/tests/conversation/browser_reads.rs"],
    repoIndex,
  )
  assert.deepEqual(breadTestOnly.rustCrates, ["nessa-conversation"])
  assert.ok(breadTestOnly.rulePrefixes.includes("BREAD"))
  assert.ok(breadTestOnly.rulePrefixes.length < 5)
  assert.deepEqual(breadTestOnly.tsTestFiles, [])

  const conversationSrc = planSpecForDiff(
    ["crates/nessa-conversation/src/lib.rs"],
    repoIndex,
  )
  assert.ok(conversationSrc.rustCrates.length > 10)
  assert.ok(conversationSrc.ruleIds.length > 100)
})
