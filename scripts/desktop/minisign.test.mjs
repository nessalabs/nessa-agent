import assert from "node:assert/strict"
import { spawnSync } from "node:child_process"
import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { join, resolve } from "node:path"
import test from "node:test"

import { editSignature, minisignKeyPair, minisignSign } from "./minisign-fixture.mjs"
import { keyIdText, parsePublicKey, verifyMinisign } from "./minisign.mjs"

const root = resolve(import.meta.dirname, "../..")
const data = Buffer.from('{"schema":1}\n')

test("accepts both the prehashed and the plain ed25519 signature", () => {
  const key = minisignKeyPair()
  for (const algorithm of ["ED", "Ed"]) {
    const signatureText = minisignSign(key, data, { algorithm })
    assert.equal(
      verifyMinisign({ data, signatureText, publicKeyText: key.publicKeyText }),
      "timestamp:1\tfile:host-manifest.json",
    )
  }
})

test("refuses every change a client would refuse", () => {
  const key = minisignKeyPair()
  const signatureText = minisignSign(key, data)
  const publicKeyText = key.publicKeyText
  const refusals = [
    [
      { data: Buffer.from('{"schema":2}\n'), signatureText, publicKeyText },
      /does not match/,
    ],
    [
      { data, signatureText, publicKeyText: minisignKeyPair().publicKeyText },
      /client trusts key/,
    ],
    [
      {
        data,
        signatureText: editSignature(signatureText, (lines) => [
          lines[0],
          lines[1],
          "trusted comment: timestamp:2\tfile:host-manifest.json",
          lines[3],
        ]),
        publicKeyText,
      },
      /trusted comment was changed/,
    ],
    [
      {
        data,
        signatureText: editSignature(signatureText, (lines) => [lines[0], lines[1]]),
        publicKeyText,
      },
      /no trusted comment/,
    ],
    [
      {
        data,
        signatureText: editSignature(signatureText, (lines) => [
          lines[0],
          lines[1].slice(0, 40),
          ...lines.slice(2),
        ]),
        publicKeyText,
      },
      /carries \d+ bytes/,
    ],
    [{ data, signatureText: "", publicKeyText }, /not a minisign file/],
    [{ data, signatureText: `${signatureText}!`, publicKeyText }, /not base64/],
  ]
  for (const [input, refusal] of refusals)
    assert.throws(() => verifyMinisign(input), refusal)
})

test("reads the key the installed app trusts", () => {
  const config = JSON.parse(readFileSync(join(root, "src-tauri/tauri.conf.json"), "utf8"))
  const { keyId } = parsePublicKey(config.plugins.updater.pubkey)
  const comment = Buffer.from(config.plugins.updater.pubkey, "base64").toString("utf8")
  assert.ok(comment.includes(keyIdText(keyId)))
})

test("verifies what `tauri signer sign` writes", (t) => {
  const tauri = join(root, "node_modules/.bin/tauri")
  if (!existsSync(tauri)) return t.skip("the Tauri CLI is not installed")
  const directory = mkdtempSync(join(tmpdir(), "nessa-minisign-"))
  t.after(() => rmSync(directory, { recursive: true, force: true }))
  const keyFile = join(directory, "release.key")
  const file = join(directory, "host-manifest.json")
  writeFileSync(file, data)
  const generated = spawnSync(tauri, [
    "signer",
    "generate",
    "--ci",
    "-p",
    "",
    "-w",
    keyFile,
  ])
  assert.equal(generated.status, 0, String(generated.stderr))
  const signed = spawnSync(tauri, [
    "signer",
    "sign",
    "--private-key-path",
    keyFile,
    "--password",
    "",
    file,
  ])
  assert.equal(signed.status, 0, String(signed.stderr))
  const signatureText = readFileSync(`${file}.sig`, "utf8")
  const publicKeyText = readFileSync(`${keyFile}.pub`, "utf8")
  verifyMinisign({ data, signatureText, publicKeyText })
  assert.throws(
    () => verifyMinisign({ data: Buffer.from("other"), signatureText, publicKeyText }),
    /does not match/,
  )
})
