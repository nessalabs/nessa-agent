import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import { resolve } from "node:path"
import test from "node:test"
import {
  DEFAULT_ENTITLEMENTS,
  OFFICIAL_ENTITLEMENTS,
  WEBAUTHN_ENTITLEMENT,
  appEntitlements,
  plistKeys,
} from "./bundle-entitlements.mjs"

test("local signing keeps the WebAuthn entitlement out of the default file", () => {
  const config = JSON.parse(readFileSync("src-tauri/tauri.conf.json", "utf8"))
  assert.equal(config.bundle.macOS.entitlements, DEFAULT_ENTITLEMENTS)
  assert.equal(appEntitlements(), DEFAULT_ENTITLEMENTS)
  assert.equal(appEntitlements({ official: true }), OFFICIAL_ENTITLEMENTS)
  const standard = readFileSync(resolve("src-tauri", DEFAULT_ENTITLEMENTS), "utf8")
  const official = readFileSync(resolve("src-tauri", OFFICIAL_ENTITLEMENTS), "utf8")
  assert.equal(standard.includes(WEBAUTHN_ENTITLEMENT), false)
  assert.match(
    official,
    /<key>com\.apple\.developer\.web-browser\.public-key-credential<\/key>\s*<true\/>/,
  )
  for (const key of plistKeys(standard)) assert.ok(plistKeys(official).includes(key), key)
})
