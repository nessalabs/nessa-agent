import assert from "node:assert/strict"
import { test } from "node:test"
import {
  runtimeEntitlements,
  signingArguments,
  signingIdentity,
  signingProblems,
} from "./runtime-signing.mjs"
import { runtimeExecutables } from "./runtime-layout.mjs"

const IDENTITY = "Developer ID Application: Nessa Labs (ABCDE12345)"

test("no identity signs ad hoc", () => {
  assert.deepEqual(signingArguments("/runtime/nessa"), [
    "--force",
    "--sign",
    "-",
    "/runtime/nessa",
  ])
})

test("an identity signs with a timestamp and the hardened runtime", () => {
  assert.deepEqual(signingArguments("/runtime/nessa", { identity: IDENTITY }), [
    "--force",
    "--sign",
    IDENTITY,
    "--timestamp",
    "--options",
    "runtime",
    "/runtime/nessa",
  ])
})

test("entitlements are passed when the binary has any", () => {
  const args = signingArguments("/runtime/node", {
    identity: IDENTITY,
    entitlements: "/src-tauri/Entitlements.node.plist",
  })
  assert.deepEqual(args.slice(-3), [
    "--entitlements",
    "/src-tauri/Entitlements.node.plist",
    "/runtime/node",
  ])
})

test("node is the only executable with entitlements", () => {
  assert.equal(runtimeEntitlements("node"), "Entitlements.node.plist")
  for (const name of Object.values(runtimeExecutables("darwin")).filter(
    (name) => name !== "node",
  ))
    assert.equal(runtimeEntitlements(name), undefined, name)
})

test("a local build signs the entitlements a release build signs", () => {
  const args = signingArguments("/runtime/node", {
    entitlements: "/src-tauri/Entitlements.node.plist",
  })
  assert.deepEqual(args, [
    "--force",
    "--sign",
    "-",
    "--entitlements",
    "/src-tauri/Entitlements.node.plist",
    "/runtime/node",
  ])
})

const SIGNED = `Executable=/Nessa.app/Contents/Resources/runtime/node
Identifier=node
Format=Mach-O thin (arm64)
CodeDirectory v=20500 size=282726 flags=0x10000(runtime) hashes=8829+2 location=embedded
Signature size=9045
Authority=Developer ID Application: Nessa Labs (ABCDE12345)
Authority=Developer ID Certification Authority
Authority=Apple Root CA
Timestamp=19 Sep 2026 at 23:30:03
`
const ADHOC = `Executable=/Nessa.app/Contents/Resources/runtime/node
Identifier=node-555549441feaf41ce9af39ee86e4c387edc5ed44
Format=Mach-O thin (arm64)
CodeDirectory v=20400 size=282726 flags=0x2(adhoc) hashes=8829+2 location=embedded
Signature=adhoc
`

test("a Developer ID signature with a hardened runtime has nothing wrong with it", () => {
  assert.deepEqual(signingProblems("node", SIGNED), [])
})

test("an ad-hoc signature is reported the way the notary log reported it", () => {
  const problems = signingProblems("node", ADHOC)
  assert.equal(problems.length, 3)
  assert.match(problems.join("\n"), /Developer ID Application/)
  assert.match(problems.join("\n"), /hardened runtime/)
  assert.match(problems.join("\n"), /secure timestamp/)
})

test("a Developer ID signature without the hardened runtime is still wrong", () => {
  const problems = signingProblems("nessa", SIGNED.replace("0x10000(runtime)", "0x0"))
  assert.deepEqual(problems, ["nessa does not have the hardened runtime enabled"])
})

test("unset, empty and - all mean an ad-hoc signature", () => {
  for (const value of [undefined, "", "   ", "-", " - "])
    assert.equal(signingIdentity(value), undefined, JSON.stringify(value))
  assert.equal(signingIdentity(` ${IDENTITY} `), IDENTITY)
  assert.equal(
    signingIdentity("A1B2C3D4E5F60718293A4B5C6D7E8F90A1B2C3D4"),
    "A1B2C3D4E5F60718293A4B5C6D7E8F90A1B2C3D4",
  )
})

test("an explicit - signs ad-hoc rather than asking for a hardened runtime", () => {
  assert.deepEqual(signingArguments("/runtime/node", { identity: "-" }), [
    "--force",
    "--sign",
    "-",
    "/runtime/node",
  ])
  assert.deepEqual(
    signingArguments("/runtime/node", { identity: "-" }),
    signingArguments("/runtime/node"),
    "an explicit ad-hoc identity takes a different path from an absent one",
  )
})

test("an identity is trimmed before it is signed with", () => {
  assert.deepEqual(
    signingArguments("/runtime/nessa", { identity: ` ${IDENTITY} ` }).slice(0, 3),
    ["--force", "--sign", IDENTITY],
  )
})
