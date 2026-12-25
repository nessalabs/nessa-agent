import { readFileSync } from "node:fs"
import { expect, it, vi } from "vitest"

const source = readFileSync("src-tauri/src/browser-passkey.js", "utf8").replace(
  "__NESSA_PASSKEY_MESSAGE__",
  '"No passkeys here"',
)

function pageWithPasskeys() {
  const told = vi.fn()
  const credentials = {
    get: vi.fn(async (_?: unknown) => "a password"),
    create: vi.fn(async (_?: unknown) => "a password"),
  }
  const PublicKeyCredential = {
    isConditionalMediationAvailable: async () => true,
    isUserVerifyingPlatformAuthenticatorAvailable: async () => true,
  }
  const window = { ipc: { postMessage: told }, PublicKeyCredential }
  new Function("window", "navigator", source)(window, { credentials })
  return { told, credentials, PublicKeyCredential }
}

it("BRENT-005 refuses a passkey and tells the person only when they asked for one", async () => {
  const { told, credentials } = pageWithPasskeys()
  const refused = { name: "NotAllowedError", message: "No passkeys here" }
  await expect(
    credentials.get({ publicKey: {}, mediation: "conditional" }),
  ).rejects.toMatchObject(refused)
  expect(told).not.toHaveBeenCalled()
  await expect(credentials.get({ publicKey: {} })).rejects.toMatchObject(refused)
  await expect(credentials.create({ publicKey: {} })).rejects.toMatchObject(refused)
  expect(told.mock.calls).toEqual([["passkey"], ["passkey"]])
  await expect(credentials.get({ password: true })).resolves.toBe("a password")
})

it("BRENT-005 answers no when a page asks whether it can use passkeys", async () => {
  const { PublicKeyCredential } = pageWithPasskeys()
  await expect(PublicKeyCredential.isConditionalMediationAvailable()).resolves.toBe(false)
  await expect(
    PublicKeyCredential.isUserVerifyingPlatformAuthenticatorAvailable(),
  ).resolves.toBe(false)
})
