import {
  createCipheriv,
  createHmac,
  createPrivateKey,
  createPublicKey,
  diffieHellman,
  generateKeyPairSync,
  type KeyObject,
} from "node:crypto"

const KEM_SUITE_ID = Buffer.from([0x4b, 0x45, 0x4d, 0x00, 0x20])
const HPKE_VERSION = Buffer.from("HPKE-v1", "utf8")
const X25519_SPKI_PREFIX = Buffer.from("302a300506032b656e032100", "hex")
const X25519_PKCS8_PREFIX = Buffer.from("302e020100300506032b656e04220420", "hex")
const CIPHER_IDS = { "aes-256-gcm": 0x02, "chacha20-poly1305": 0x03 } as const

function hkdfExtract(salt: Buffer, ikm: Buffer): Buffer {
  const key = salt.length === 0 ? Buffer.alloc(32, 0) : salt
  return createHmac("sha256", key).update(ikm).digest()
}

function labeledExtract(
  suiteId: Buffer,
  salt: Buffer,
  label: string,
  ikm: Buffer,
): Buffer {
  const labeledIkm = Buffer.concat([
    HPKE_VERSION,
    suiteId,
    Buffer.from(label, "utf8"),
    ikm,
  ])
  return hkdfExtract(salt, labeledIkm)
}

function labeledExpand(
  suiteId: Buffer,
  prk: Buffer,
  label: string,
  info: Buffer,
  length: number,
): Buffer {
  const lenBuf = Buffer.alloc(2)
  lenBuf.writeUInt16BE(length, 0)
  const labeledInfo = Buffer.concat([
    lenBuf,
    HPKE_VERSION,
    suiteId,
    Buffer.from(label, "utf8"),
    info,
  ])
  const out = Buffer.alloc(length)
  let prev = Buffer.alloc(0)
  let offset = 0
  let counter = 1
  while (offset < length) {
    const block = createHmac("sha256", prk)
      .update(prev)
      .update(labeledInfo)
      .update(Buffer.from([counter]))
      .digest()
    const take = Math.min(block.length, length - offset)
    block.copy(out, offset, 0, take)
    offset += take
    prev = block
    counter += 1
  }
  return out
}

const oneTime = (secret: Buffer | undefined): KeyObject =>
  secret
    ? createPrivateKey({
        key: Buffer.concat([X25519_PKCS8_PREFIX, secret]),
        format: "der",
        type: "pkcs8",
      })
    : generateKeyPairSync("x25519").privateKey

export function sealTo(
  recipient: Buffer,
  sealed: {
    readonly cipher: keyof typeof CIPHER_IDS
    readonly info: Buffer
    readonly additional: Buffer
    readonly plain: Buffer
  },
  oneTimeSecret?: Buffer,
): Buffer {
  const nothing = Buffer.alloc(0)
  const suite = Buffer.from([
    ...Buffer.from("HPKE", "utf8"),
    ...[0x00, 0x20, 0x00, 0x01, 0x00, CIPHER_IDS[sealed.cipher]],
  ])
  const privateKey = oneTime(oneTimeSecret)
  const publicKey = createPublicKey({
    key: Buffer.concat([X25519_SPKI_PREFIX, recipient]),
    format: "der",
    type: "spki",
  })
  const sent = createPublicKey(privateKey)
    .export({ format: "der", type: "spki" })
    .subarray(-32)
  const agreed = diffieHellman({ privateKey, publicKey })
  const shared = labeledExpand(
    KEM_SUITE_ID,
    labeledExtract(KEM_SUITE_ID, nothing, "eae_prk", agreed),
    "shared_secret",
    Buffer.concat([sent, recipient]),
    32,
  )
  const context = Buffer.concat([
    Buffer.from([0x00]),
    labeledExtract(suite, nothing, "psk_id_hash", nothing),
    labeledExtract(suite, nothing, "info_hash", sealed.info),
  ])
  const schedule = labeledExtract(suite, shared, "secret", nothing)
  const key = labeledExpand(suite, schedule, "key", context, 32)
  const nonce = labeledExpand(suite, schedule, "base_nonce", context, 12)
  const cipher =
    sealed.cipher === "aes-256-gcm"
      ? createCipheriv("aes-256-gcm", key, nonce)
      : createCipheriv("chacha20-poly1305", key, nonce, { authTagLength: 16 })
  cipher.setAAD(sealed.additional, { plaintextLength: sealed.plain.length })
  return Buffer.concat([
    sent,
    cipher.update(sealed.plain),
    cipher.final(),
    cipher.getAuthTag(),
  ])
}
