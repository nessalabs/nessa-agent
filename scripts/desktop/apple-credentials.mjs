import { randomUUID } from "node:crypto"
import { appendFileSync, writeFileSync } from "node:fs"
import { pathToFileURL } from "node:url"

function set(value) {
  const trimmed = value?.trim()
  return trimmed ? trimmed : undefined
}

function missing(wanted, values) {
  return wanted.filter((name) => !values[name])
}

export function appleCredentials(environment, { keyPath } = {}) {
  const certificate = set(environment.SECRET_APPLE_CERTIFICATE)
  const password = set(environment.SECRET_APPLE_CERTIFICATE_PASSWORD)
  const identity = set(environment.SECRET_APPLE_SIGNING_IDENTITY)
  const keyId = set(environment.SECRET_APPLE_API_KEY_ID)
  const issuer = set(environment.SECRET_APPLE_API_ISSUER)
  const key = set(environment.SECRET_APPLE_API_KEY)

  const signing = {
    SECRET_APPLE_CERTIFICATE: certificate,
    SECRET_APPLE_CERTIFICATE_PASSWORD: password,
  }
  const signingMissing = missing(Object.keys(signing), signing)
  if (signingMissing.length === 1)
    throw new Error(
      `Signing is half configured: ${signingMissing[0]} is not set. Set it, or unset the other to build unsigned.`,
    )

  const notarizing = {
    SECRET_APPLE_API_KEY_ID: keyId,
    SECRET_APPLE_API_ISSUER: issuer,
    SECRET_APPLE_API_KEY: key,
  }
  const notarizingMissing = missing(Object.keys(notarizing), notarizing)
  if (notarizingMissing.length > 0 && notarizingMissing.length < 3)
    throw new Error(
      `Notarization is half configured: ${notarizingMissing.join(", ")} not set. ` +
        "All three of the App Store Connect key, its id and its issuer are needed, or none of them.",
    )

  const signs = signingMissing.length === 0
  const notarizes = notarizingMissing.length === 0

  if (notarizes && !signs)
    throw new Error(
      "The App Store Connect key is set but the Developer ID certificate is not. Apple notarizes signed bundles only.",
    )

  if (!signs) {
    return { signs: false, notarizes: false, exports: {} }
  }

  const exports = { APPLE_CERTIFICATE: certificate, APPLE_CERTIFICATE_PASSWORD: password }
  if (identity) exports.APPLE_SIGNING_IDENTITY = identity
  if (notarizes) {
    if (!keyPath) throw new Error("Notarizing needs a path to write the key to")
    exports.APPLE_API_KEY = keyId
    exports.APPLE_API_ISSUER = issuer
    exports.APPLE_API_KEY_PATH = keyPath
  }
  return { signs, notarizes, exports, key: notarizes ? key : undefined }
}

function main() {
  const keyPath = process.env.APPLE_API_KEY_FILE
  const { signs, notarizes, exports, key } = appleCredentials(process.env, { keyPath })

  const lines = Object.entries(exports).map(([name, value]) => {
    const delimiter = `ghenv-${randomUUID()}`
    return `${name}<<${delimiter}\n${value}\n${delimiter}`
  })
  if (lines.length > 0) appendFileSync(process.env.GITHUB_ENV, `${lines.join("\n")}\n`)
  if (key) writeFileSync(keyPath, key, { mode: 0o600 })

  process.stdout.write(
    signs
      ? `→ signing with a Developer ID certificate; ${notarizes ? "notarizing and stapling" : "not notarizing (no App Store Connect key)"}\n`
      : "→ no Apple credentials: signing ad-hoc, which Gatekeeper refuses anywhere but the machine that built it\n",
  )
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) main()
