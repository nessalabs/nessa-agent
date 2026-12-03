import { createHash, generateKeyPairSync, randomBytes, sign } from "node:crypto"

const wrap = (text) => Buffer.from(text, "utf8").toString("base64")

export function minisignKeyPair() {
  const { publicKey, privateKey } = generateKeyPairSync("ed25519")
  const keyId = randomBytes(8)
  const raw = Buffer.from(publicKey.export({ format: "jwk" }).x, "base64url")
  const line = Buffer.concat([Buffer.from("Ed"), keyId, raw]).toString("base64")
  return {
    keyId,
    privateKey,
    publicKeyText: wrap(`untrusted comment: minisign public key\n${line}\n`),
  }
}

export function minisignSign(
  { keyId, privateKey },
  data,
  { algorithm = "ED", trustedComment = "timestamp:1\tfile:host-manifest.json" } = {},
) {
  const message =
    algorithm === "ED" ? createHash("blake2b512").update(data).digest() : data
  const signature = sign(null, message, privateKey)
  const line = Buffer.concat([Buffer.from(algorithm), keyId, signature]).toString(
    "base64",
  )
  const global = sign(
    null,
    Buffer.concat([signature, Buffer.from(trustedComment, "utf8")]),
    privateKey,
  ).toString("base64")
  return wrap(
    `untrusted comment: signature from tauri secret key\n${line}\ntrusted comment: ${trustedComment}\n${global}\n`,
  )
}

export function editSignature(signatureText, edit) {
  const lines = Buffer.from(signatureText, "base64").toString("utf8").split("\n")
  return wrap(edit(lines).join("\n"))
}
