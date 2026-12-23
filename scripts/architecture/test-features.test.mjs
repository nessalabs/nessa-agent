import assert from "node:assert/strict"
import test from "node:test"
import { isForTests, testFeatureFailures } from "./test-features.mjs"

const store = { name: "store", kind: null, optional: true }
const pkg = (features, dependencies = []) => ({
  name: "gate",
  manifest: "crates/gate/Cargo.toml",
  features,
  dependencies,
})

test("[BORDER-008] an optional dependency is for tests when only test features turn it on", () => {
  for (const features of [
    { "test-support": ["dep:store"] },
    { "test-support": ["store/test-support"] },
    { "contract-tests": ["test-support"], "test-support": ["dep:store"] },
  ])
    assert.equal(isForTests(pkg(features), store), true, JSON.stringify(features))
  const renamed = { ...store, rename: "kept" }
  assert.equal(isForTests(pkg({ "test-support": ["dep:kept"] }), renamed), true)
})

test("[BORDER-008] any other way to turn it on makes it a program's dependency", () => {
  for (const features of [
    {},
    { "test-support": ["store?/test-support"] },
    { store: ["dep:store"], "test-support": ["store"] },
    { fast: ["dep:store"], "test-support": ["dep:store"] },
    { default: ["fast"], fast: ["store/quick"], "test-support": ["dep:store"] },
    { default: ["test-support"], "test-support": ["dep:store"] },
  ])
    assert.equal(isForTests(pkg(features), store), false, JSON.stringify(features))
  const always = { name: "store", kind: null, optional: false }
  assert.equal(isForTests(pkg({ "test-support": ["store/x"] }), always), false)
  assert.equal(isForTests(pkg({}), { name: "store", kind: "dev" }), true)
})

test("[BORDER-008] no program is built with test code", () => {
  const asks = (dep) => testFeatureFailures([pkg({}, [dep])])
  const tested = { name: "store", features: ["test-support"] }
  for (const kind of [null, "build"]) {
    const failures = asks({ ...tested, kind })
    assert.equal(failures.length, 1)
    assert.match(failures[0], /^crates\/gate\/Cargo\.toml: asks store for test-support/)
  }
  assert.deepEqual(asks({ ...tested, kind: "dev" }), [])
  assert.deepEqual(asks({ name: "store", kind: null, features: ["fast"] }), [])
  const lent = { ...store, features: ["test-support"] }
  assert.deepEqual(
    testFeatureFailures([pkg({ "test-support": ["dep:store"] }, [lent])]),
    [],
  )
  for (const item of ["test-support", "store/test-support", "store?/contract-tests"])
    assert.match(
      testFeatureFailures([pkg({ default: [item] })]).join("\n"),
      /feature default turns on .*Only contract-tests and test-support may/,
      item,
    )
  assert.deepEqual(
    testFeatureFailures([
      pkg({ "test-support": ["store/test-support"], fast: ["dep:store"] }),
    ]),
    [],
  )
})
