import { createHash, createPublicKey, verify } from "node:crypto"

const PUBLIC_KEY_BYTES = 42
const SIGNATURE_BYTES = 74
const GLOBAL_SIGNATURE_BYTES = 64
const TRUSTED_COMMENT = "trusted comment: "

function strictBase64(encoded, what) {
  const bytes = Buffer.from(encoded, "base64")
  if (bytes.toString("base64").replace(/=+$/, "") !== encoded.replace(/=+$/, ""))
    throw new Error(`${what} is not base64`)
  return bytes
}

function minisignLines(wrapped, what) {
  const text = strictBase64(wrapped.trim(), what).toString("utf8")
  const lines = text.split("\n").map((line) => line.replace(/\r$/, ""))
  if (!lines[0]?.startsWith("untrusted comment:"))
    throw new Error(`${what} is not a minisign file`)
  return lines
}

export function parsePublicKey(wrapped) {
  const lines = minisignLines(wrapped, "the public key")
  const bytes = strictBase64(lines[1]?.trim() ?? "", "the public key line")
  if (bytes.length !== PUBLIC_KEY_BYTES || bytes.toString("latin1", 0, 2) !== "Ed")
    throw new Error("the public key is not a minisign ed25519 key")
  return {
    keyId: bytes.subarray(2, 10),
    key: createPublicKey({
      key: { kty: "OKP", crv: "Ed25519", x: bytes.subarray(10).toString("base64url") },
      format: "jwk",
    }),
  }
}

export function parseSignature(wrapped) {
  const lines = minisignLines(wrapped, "the signature")
  const signature = strictBase64(lines[1]?.trim() ?? "", "the signature line")
  if (signature.length !== SIGNATURE_BYTES)
    throw new Error(
      `the signature line carries ${signature.length} bytes, not ${SIGNATURE_BYTES}`,
    )
  const algorithm = signature.toString("latin1", 0, 2)
  if (algorithm !== "Ed" && algorithm !== "ED")
    throw new Error(`the signature is not ed25519 (algorithm ${algorithm})`)
  if (!lines[2]?.startsWith(TRUSTED_COMMENT))
    throw new Error("the signature has no trusted comment")
  const global = strictBase64(lines[3]?.trim() ?? "", "the trusted comment signature")
  if (global.length !== GLOBAL_SIGNATURE_BYTES)
    throw new Error("the trusted comment signature is not 64 bytes")
  return {
    algorithm,
    keyId: signature.subarray(2, 10),
    signature: signature.subarray(10),
    trustedComment: lines[2].slice(TRUSTED_COMMENT.length),
    global,
  }
}

export function keyIdText(keyId) {
  return Buffer.from(keyId).reverse().toString("hex").toUpperCase()
}

export function verifyMinisign({ data, signatureText, publicKeyText }) {
  const publicKey = parsePublicKey(publicKeyText)
  const parsed = parseSignature(signatureText)
  if (!parsed.keyId.equals(publicKey.keyId))
    throw new Error(
      `signed with key ${keyIdText(parsed.keyId)}, but the client trusts key ${keyIdText(publicKey.keyId)}`,
    )
  const message =
    parsed.algorithm === "ED" ? createHash("blake2b512").update(data).digest() : data
  if (!verify(null, message, publicKey.key, parsed.signature))
    throw new Error("the signature does not match these bytes")
  const comment = Buffer.concat([
    parsed.signature,
    Buffer.from(parsed.trustedComment, "utf8"),
  ])
  if (!verify(null, comment, publicKey.key, parsed.global))
    throw new Error("the trusted comment was changed after signing")
  return parsed.trustedComment
}
