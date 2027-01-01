import assert from "node:assert/strict"
import test from "node:test"
import { runDesktopBuild } from "./build-command.mjs"
import {
  DEVELOPMENT_IDENTITY,
  developmentIdentities,
  developmentIdentity,
} from "./development-identity.mjs"
import { signingArguments } from "./runtime-signing.mjs"

const FIRST = "A".repeat(40)
const SECOND = "B".repeat(40)
const OTHER = "C".repeat(40)
const LISTED = `  1) ${SECOND} "Apple Development: Zed (TEAMZ12345)"
  2) ${OTHER} "Developer ID Application: Someone (TEAMD12345)"
  3) ${FIRST} "Apple Development: Ada (TEAMA12345)"
     3 valid identities found
`
const lists = (stdout) => () => ({ status: 0, stdout })
const find = (options) =>
  developmentIdentity({
    environment: {},
    run: lists(LISTED),
    trial: () => true,
    write: () => {},
    ...options,
  })

test("only Apple Development certificates count, in an order that stays the same", () => {
  assert.deepEqual(
    developmentIdentities(LISTED).map(({ hash }) => hash),
    [FIRST, SECOND],
  )
  assert.equal(find(), FIRST)
})

test("a build without a usable certificate says so and signs ad-hoc", () => {
  for (const options of [
    { run: lists("     0 valid identities found\n") },
    { run: () => ({ status: 1, stdout: "" }) },
    { run: () => ({ status: null, stdout: null }) },
    { trial: () => false },
  ]) {
    const said = []
    assert.equal(find({ ...options, write: (text) => said.push(text) }), undefined)
    assert.match(said.join(""), /macOS will ask again/)
  }
})

test("a signature somebody chose, and CI, never look for a certificate", () => {
  for (const environment of [
    { APPLE_SIGNING_IDENTITY: "-" },
    { APPLE_SIGNING_IDENTITY: "Developer ID Application: Nessa" },
    { NESSA_RUNTIME_SIGNING_IDENTITY: OTHER },
    { APPLE_CERTIFICATE: "encoded" },
    { CI: "true" },
  ])
    assert.equal(
      find({
        environment,
        run: () => assert.fail("looked for a certificate"),
      }),
      undefined,
    )
})

test("every part of a local build gets the certificate, and none claims to be a release", () => {
  const calls = []
  const build = (found, environment = {}) => {
    calls.length = 0
    runDesktopBuild({
      args: ["--bundles", "app"],
      environment,
      platform: "darwin",
      present: () => false,
      findDevelopmentIdentity: () => found,
      spawn(command, args, options) {
        calls.push({ args, env: options.env })
        return { status: 0 }
      },
    })
    const { args } = calls[0]
    return JSON.parse(args[args.indexOf("--config") + 1]).bundle.macOS.signingIdentity
  }
  assert.equal(build(FIRST), FIRST)
  for (const { env } of calls) {
    assert.equal(env[DEVELOPMENT_IDENTITY], FIRST)
    assert.equal(env.APPLE_SIGNING_IDENTITY, undefined)
  }
  assert.equal(build(undefined, { [DEVELOPMENT_IDENTITY]: "left over" }), "-")
  for (const { env } of calls) assert.equal(env[DEVELOPMENT_IDENTITY], undefined)
})

test("a development signature needs no timestamp, and a release identity wins over it", () => {
  assert.deepEqual(signingArguments("/runtime/nessa", { development: FIRST }), [
    "--force",
    "--sign",
    FIRST,
    "/runtime/nessa",
  ])
  assert.equal(
    signingArguments("/runtime/nessa", { identity: OTHER, development: FIRST })[2],
    OTHER,
  )
})
