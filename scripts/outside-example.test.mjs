import assert from "node:assert/strict"
import test from "node:test"
import {
  conversationFailures,
  cratesBuilt,
  outsideReport,
  outsiderFailures,
  versionFailures,
} from "./outside-example.mjs"

const REGISTRY = "registry+https://github.com/rust-lang/crates.io-index"
const GIT = "git+https://github.com/nessalabs/event-stream?rev=1"

const dep = (name, source = null) => ({ name, source })
const pkg = (name, source = null, dependencies = []) => ({
  id: `${name} id`,
  name,
  version: "1.0.0",
  source,
  dependencies,
})
const needs = (name, ...deps) => ({
  id: `${name} id`,
  features: [],
  deps: deps.map((need) => {
    const [to, ...kinds] = need.split(" ")
    return {
      pkg: `${to} id`,
      dep_kinds: (kinds.length > 0 ? kinds : [null]).map((kind) => ({ kind })),
    }
  }),
})

const SDK = pkg("nessa-sdk")
const example = (declared, resolved = [SDK], features = []) => ({
  packages: [pkg("example", null, declared), ...resolved],
  resolve: {
    root: "example id",
    nodes: [
      needs("example", ...resolved.map(({ name }) => name)),
      ...resolved.map(({ name }) => ({ ...needs(name), features })),
    ],
  },
})

test("an outsider names nessa-sdk and nothing else of ours", () => {
  const tokio = pkg("tokio", REGISTRY)
  const declared = [dep("nessa-sdk"), dep("tokio", REGISTRY)]
  assert.deepEqual(outsiderFailures(example(declared, [SDK, tokio])), [])
  const otherPlatform = example([dep("nessa-sdk"), dep("nessa-types")])
  const fromGit = example([dep("nessa-sdk"), dep("event-stream", GIT)])
  const patched = example(
    [dep("nessa-sdk"), dep("nessa-types", REGISTRY)],
    [SDK, pkg("nessa-types")],
  )
  for (const [metadata, name] of [
    [otherPlatform, "nessa-types"],
    [fromGit, "event-stream"],
    [patched, "nessa-types"],
  ]) {
    const failures = outsiderFailures(metadata)
    assert.equal(failures.length, 1)
    assert.match(failures[0], new RegExp(`it names ${name}\\. .*public names`))
  }
  const [without] = outsiderFailures(example([dep("tokio", REGISTRY)], [tokio]))
  assert.match(without, /does not name nessa-sdk/)
})

test("an outsider turns on no feature beyond the default, however it is asked for", () => {
  const declared = [dep("nessa-sdk")]
  assert.deepEqual(outsiderFailures(example(declared, [SDK], ["default"])), [])
  const usual = { ...SDK, features: { default: ["acp"], acp: ["dep:nessa-acp"] } }
  assert.deepEqual(outsiderFailures(example(declared, [usual], ["acp", "default"])), [])
  assert.match(
    outsiderFailures(example(declared, [usual], ["acp", "default", "postgres"]))[0],
    /turns on postgres of nessa-sdk/,
  )
  const [less] = outsiderFailures(example(declared, [usual], ["acp"]))
  assert.match(less, /turns off the default features of nessa-sdk/)
  const others = example(declared, [SDK, pkg("tokio", REGISTRY)])
  others.resolve.nodes.at(-1).features = ["rt"]
  assert.deepEqual(outsiderFailures(others), [])
  const failures = outsiderFailures(example(declared, [SDK], ["default", "test-support"]))
  assert.equal(failures.length, 1)
  assert.match(failures[0], /turns on test-support of nessa-sdk/)
})

test("every version comes from the workspace's lock", () => {
  const metadata = example([dep("nessa-sdk")], [SDK, pkg("serde", REGISTRY)])
  const lock = (version) =>
    `[[package]]\nname = "nessa-sdk"\nversion = "1.0.0"\n\n[[package]]\nname = "serde"\nversion = "${version}"\n`
  assert.deepEqual(versionFailures(metadata, lock("1.0.0")), [])
  const failures = versionFailures(metadata, lock("1.0.1"))
  assert.equal(failures.length, 1)
  assert.match(failures[0], /serde 1\.0\.0 is not in the workspace's Cargo\.lock/)
})

test("the crates that are built are counted once, without the example and test crates", () => {
  const metadata = {
    packages: [
      pkg("example"),
      pkg("nessa-sdk"),
      pkg("nessa-types"),
      pkg("event-stream", GIT),
      pkg("serde", REGISTRY),
      pkg("cc", REGISTRY),
      pkg("only-tests", REGISTRY),
      pkg("elsewhere", REGISTRY),
    ],
    resolve: {
      root: "example id",
      nodes: [
        needs("example", "nessa-sdk", "serde"),
        needs("nessa-sdk", "nessa-types", "event-stream", "serde", "only-tests dev"),
        needs("nessa-types", "serde dev null"),
        needs("event-stream", "cc build"),
        needs("serde"),
        needs("cc"),
        needs("only-tests"),
        needs("elsewhere"),
      ],
    },
  }
  const built = cratesBuilt(metadata)
  assert.deepEqual(built, {
    ours: ["event-stream", "nessa-sdk", "nessa-types"],
    others: 2,
  })
  assert.match(
    outsideReport(built, 69.4),
    /builds 5 crates in 69 s.*\nOurs: 3 \(event-stream, nessa-sdk, nessa-types\)\. From others: 2\./,
  )
})

test("a run that skips a part of the conversation fails", () => {
  const parts = [
    "Hello there.",
    "claude-sonnet-5 holds FromNow",
    "[allowed: Write hello.txt]",
    "Allowed.",
    "released: true",
    "waits for an answer: 1",
    "left alone: Denied.",
    "open again, nothing left: true",
    "closed when it was done: true",
    "read late, some of it gone: true, and it ends with 400.",
    "cut, and owed: true",
    "goes on under its id: true",
    "the old review: Err(NotWaiting)",
    "it ended: Completed",
    "owed now: 0, and its stop: Err(Ended)",
  ]
  const whole = parts.join("\n")
  assert.deepEqual(conversationFailures(whole), [])
  for (const part of parts) {
    const [failure, ...more] = conversationFailures(whole.replace(part, ""))
    assert.match(failure, /the conversation has no/)
    assert.deepEqual(more, [])
  }
})
