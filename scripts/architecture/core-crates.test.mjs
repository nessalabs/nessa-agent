import assert from "node:assert/strict"
import test from "node:test"
import {
  LEGACY_CORE_EXEMPTIONS,
  coreCrateDependencyViolations,
  coreCrateViolations,
  coreProofGatingViolations,
  isCoreCrate,
} from "./core-crates.mjs"

const pkg = (name, dependencies = [], manifest_path = `crates/${name}/Cargo.toml`) => ({
  name,
  manifest_path,
  dependencies,
})

test("isCoreCrate matches only nessa-*-core crate names", () => {
  for (const name of ["nessa-conversation-core", "nessa-host-core", "nessa-client-core"])
    assert.equal(isCoreCrate(name), true, name)
  for (const name of [
    "nessa-core",
    "nessa-conversation",
    "other-foo-core",
    "nessa--core",
  ])
    assert.equal(isCoreCrate(name), false, name)
})

test("legacy exemption list contains only nessa-client-core with a rationale", () => {
  assert.deepEqual([...LEGACY_CORE_EXEMPTIONS.keys()], ["nessa-client-core"])
  assert.ok(LEGACY_CORE_EXEMPTIONS.get("nessa-client-core").length > 0)
})

test("zero-dep core crates and dev-dependencies are allowed", () => {
  assert.deepEqual(
    coreCrateDependencyViolations([
      pkg("nessa-conversation-core", []),
      pkg("nessa-host-core", [
        { name: "proptest", kind: "dev" },
        { name: "serde_json", kind: "dev" },
      ]),
    ]),
    [],
  )
})

test("core crates reject external and workspace normal dependencies", () => {
  const violations = coreCrateDependencyViolations([
    pkg("nessa-conversation-core", [
      { name: "tokio", kind: null },
      { name: "nessa-host-core", kind: null },
      { name: "proptest", kind: "dev" },
    ]),
    pkg("nessa-host-core", [{ name: "serde" }]),
  ])
  assert.equal(violations.length, 2)
  assert.match(violations[0], /^crates\/nessa-conversation-core\/Cargo\.toml:/)
  assert.match(violations[0], /nessa-host-core, tokio/)
  assert.match(violations[1], /^crates\/nessa-host-core\/Cargo\.toml:/)
  assert.match(violations[1], /serde/)
})

test("nessa-client-core is exempted and non-core crates are untouched", () => {
  assert.deepEqual(
    coreCrateDependencyViolations([
      pkg("nessa-client-core", [
        { name: "tokio", kind: null },
        { name: "nessa-auth", kind: null },
      ]),
      pkg("nessa-server", [{ name: "tokio", kind: null }]),
    ]),
    [],
  )
})

test("manifest paths are made repo-relative when root is given", () => {
  const violations = coreCrateViolations(
    [
      pkg(
        "nessa-example-core",
        [{ name: "serde", kind: null }],
        "/repo/crates/nessa-example-core/Cargo.toml",
      ),
    ],
    new Map(),
    "/repo",
  )
  assert.equal(violations.length, 1)
  assert.match(violations[0], /^crates\/nessa-example-core\/Cargo\.toml:/)
})

test("coreCrateViolations works with only packages passed", () => {
  assert.deepEqual(coreCrateViolations([pkg("nessa-conversation-core", [])]), [])
  assert.equal(
    coreCrateViolations([pkg("nessa-conversation-core", [{ name: "serde", kind: null }])])
      .length,
    1,
  )
})

test("proof files gated behind #[cfg(kani)] pass", () => {
  for (const lib of [
    "pub mod selection;\n#[cfg(kani)]\nmod selection_proofs;\n",
    "pub mod selection;\n#[cfg(kani)]\n#[allow(dead_code)]\nmod selection_proofs;\n",
    'pub mod selection;\n#[cfg(all(kani, target_pointer_width = "64"))]\npub(crate) mod selection_proofs;\n',
    'pub mod selection;\n#[cfg(kani)]\n#[path = "selection_proofs.rs"]\nmod proofs;\n',
  ]) {
    const sources = new Map([
      ["crates/nessa-conversation-core/src/lib.rs", lib],
      ["crates/nessa-conversation-core/src/selection.rs", ""],
      [
        "crates/nessa-conversation-core/src/selection_proofs.rs",
        "#[kani::proof]\nfn p() {}",
      ],
    ])
    assert.deepEqual(coreProofGatingViolations(sources), [], lib)
  }
})

test("nested proof modules in subdirectories resolve like rustc", () => {
  const viaFile = new Map([
    ["crates/nessa-host-core/src/lib.rs", "pub mod install;\n"],
    ["crates/nessa-host-core/src/install.rs", "#[cfg(kani)]\nmod plan_proofs;\n"],
    ["crates/nessa-host-core/src/install/plan_proofs.rs", ""],
  ])
  assert.deepEqual(coreProofGatingViolations(viaFile), [])

  const viaModRs = new Map([
    ["crates/nessa-host-core/src/lib.rs", "pub mod install;\n"],
    ["crates/nessa-host-core/src/install/mod.rs", "#[cfg(kani)]\nmod plan_proofs;\n"],
    ["crates/nessa-host-core/src/install/plan_proofs.rs", ""],
  ])
  assert.deepEqual(coreProofGatingViolations(viaModRs), [])
})

test("ungated or non-kani-only proof module declarations are rejected", () => {
  for (const lib of [
    "mod selection_proofs;\n",
    "#[cfg(test)]\nmod selection_proofs;\n",
    "#[cfg(any(kani, test))]\nmod selection_proofs;\n",
    "#[cfg(not(kani))]\nmod selection_proofs;\n",
    "// #[cfg(kani)]\nmod selection_proofs;\n",
    "/* #[cfg(kani)] */\nmod selection_proofs;\n",
  ]) {
    const sources = new Map([
      ["crates/nessa-conversation-core/src/lib.rs", lib],
      ["crates/nessa-conversation-core/src/selection_proofs.rs", ""],
    ])
    const violations = coreProofGatingViolations(sources)
    assert.equal(violations.length, 1, lib)
    assert.match(violations[0], /^crates\/nessa-conversation-core\/src\/lib\.rs:/)
    assert.match(violations[0], /#\[cfg\(kani\)\]/)
  }
})

test("undeclared proof files in a core crate are rejected", () => {
  const sources = new Map([
    ["crates/nessa-host-core/src/lib.rs", "pub mod install;\n"],
    ["crates/nessa-host-core/src/install_proofs.rs", ""],
  ])
  const violations = coreProofGatingViolations(sources)
  assert.equal(violations.length, 1)
  assert.match(violations[0], /^crates\/nessa-host-core\/src\/install_proofs\.rs:/)
})

test("proof files outside nessa-*-core crates are not checked by core-crates", () => {
  const sources = new Map([
    ["crates/nessa-conversation/src/lib.rs", "mod other_proofs;\n"],
    ["crates/nessa-conversation/src/other_proofs.rs", ""],
  ])
  assert.deepEqual(coreProofGatingViolations(sources), [])
})
