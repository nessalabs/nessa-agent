import {
  createCipheriv,
  createDecipheriv,
  createHmac,
  createPublicKey,
  diffieHellman,
  generateKeyPairSync,
  type KeyObject,
} from "node:crypto"

const TAG_BYTES = 16
const INFO = Buffer.from("nessa-key-lock/v1")
const KEM = Buffer.concat([Buffer.from("KEM"), number(0x0020)])
const SUITE = Buffer.concat([
  Buffer.from("HPKE"),
  number(0x0020),
  number(0x0001),
  number(0x0002),
])
const SPKI = Buffer.from("302a300506032b656e032100", "hex")
const NONE = Buffer.alloc(0)

export interface LockHolder {
  readonly account: string
  readonly version: number
  readonly device?: string
}

export class PretendNessaKey {
  private readonly secret = generateKeyPairSync("x25519").privateKey

  get sealing(): string {
    return half(this.secret).toString("base64url")
  }

  locksAgain(
    locked: string,
    { account, version, device }: Required<LockHolder>,
    sealing: string,
  ): string {
    const secret = opens(this.secret, locked, { account, version })
    return locks(secret, { account, version, device }, Buffer.from(sealing, "base64url"))
  }
}

function opens(mine: KeyObject, text: string, holder: LockHolder): Buffer {
  const locked = Buffer.from(text, "base64url")
  const sent = locked.subarray(0, 32)
  const both = diffieHellman({ privateKey: mine, publicKey: publicKey(sent) })
  const { key, nonce } = keyOf(both, sent, half(mine))
  const cipher = createDecipheriv("aes-256-gcm", key, nonce)
  cipher.setAAD(bindingOf(holder)).setAuthTag(locked.subarray(-TAG_BYTES))
  return Buffer.concat([cipher.update(locked.subarray(32, -TAG_BYTES)), cipher.final()])
}

function locks(secret: Buffer, holder: LockHolder, theirs: Buffer): string {
  const once = generateKeyPairSync("x25519").privateKey
  const both = diffieHellman({ privateKey: once, publicKey: publicKey(theirs) })
  const { key, nonce } = keyOf(both, half(once), theirs)
  const cipher = createCipheriv("aes-256-gcm", key, nonce)
  cipher.setAAD(bindingOf(holder))
  const locked = [cipher.update(secret), cipher.final(), cipher.getAuthTag()]
  return Buffer.concat([half(once), ...locked]).toString("base64url")
}

function bindingOf({ account, version, device }: LockHolder): Buffer {
  const holder = device === undefined ? ["nessa"] : ["device", device]
  const fields = ["account_secret", account, String(version), ...holder]
  return Buffer.concat(
    fields.flatMap((field) => {
      const length = Buffer.alloc(8)
      length.writeBigUInt64BE(BigInt(Buffer.byteLength(field)))
      return [length, Buffer.from(field)]
    }),
  )
}

function keyOf(both: Buffer, sent: Buffer, theirs: Buffer) {
  const agreed = extract(KEM, NONE, "eae_prk", both)
  const shared = expand(KEM, agreed, "shared_secret", Buffer.concat([sent, theirs]), 32)
  const context = Buffer.concat([
    Buffer.of(0),
    extract(SUITE, NONE, "psk_id_hash", NONE),
    extract(SUITE, NONE, "info_hash", INFO),
  ])
  const schedule = extract(SUITE, shared, "secret", NONE)
  return {
    key: expand(SUITE, schedule, "key", context, 32),
    nonce: expand(SUITE, schedule, "base_nonce", context, 12),
  }
}

function extract(suite: Buffer, salt: Buffer, label: string, secret: Buffer): Buffer {
  const text = [Buffer.from("HPKE-v1"), suite, Buffer.from(label), secret]
  return hmac(salt.length === 0 ? Buffer.alloc(32) : salt, text)
}

function expand(
  suite: Buffer,
  key: Buffer,
  label: string,
  info: Buffer,
  length: number,
): Buffer {
  const text = [Buffer.from("HPKE-v1"), suite, Buffer.from(label), info]
  return hmac(key, [number(length), ...text, Buffer.of(1)]).subarray(0, length)
}

function hmac(key: Buffer, parts: readonly Buffer[]): Buffer {
  return createHmac("sha256", key).update(Buffer.concat(parts)).digest()
}

function number(value: number): Buffer {
  return Buffer.of(value >> 8, value & 255)
}

function half(secret: KeyObject): Buffer {
  const { x = "" } = createPublicKey(secret).export({ format: "jwk" })
  return Buffer.from(x, "base64url")
}

function publicKey(raw: Buffer): KeyObject {
  return createPublicKey({
    key: Buffer.concat([SPKI, raw]),
    type: "spki",
    format: "der",
  })
}
