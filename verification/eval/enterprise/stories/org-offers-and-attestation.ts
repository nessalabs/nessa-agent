import assert from "node:assert/strict"
import { createPublicKey, generateKeyPairSync, sign, verify } from "node:crypto"
import { existsSync, readFileSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { gateway, person, story } from "../../src/index.ts"
import { refusalCode } from "../group-turns.ts"

const SESSION_LIFE_MS = 5 * 60 * 1000
const STALE_PROOF_MS = 10 * 60 * 1000

const hex = (bytes: Uint8Array) => Buffer.from(bytes).toString("hex")

function ed25519() {
  const { publicKey, privateKey } = generateKeyPairSync("ed25519")
  const jwk = publicKey.export({ format: "jwk" })
  assert.ok(typeof jwk.x === "string", "ed25519 jwk has x")
  const raw = Buffer.from(jwk.x, "base64url")
  return { raw, privateKey }
}

function gatewayProof(
  keyPair: ReturnType<typeof ed25519>,
  organizationId: string,
  principalId: string,
  provedAtMs: number,
): string {
  const at = Buffer.alloc(8)
  at.writeBigUInt64BE(BigInt(provedAtMs))
  const message = Buffer.concat([
    Buffer.from("nessa-org-gateway-proof-v1\0"),
    keyPair.raw,
    Buffer.from(organizationId),
    Buffer.from([0]),
    Buffer.from(principalId),
    Buffer.from([0]),
    at,
  ])
  return hex(sign(null, message, keyPair.privateKey))
}

type StatementPayload = {
  readonly kind?: string
  readonly gatewayKey?: string
  readonly owner?: string
  readonly person?: string
  readonly guestKey?: string
  readonly issuedAtMs?: number
  readonly untilMs?: number
}

function statementBody(statement: string): StatementPayload {
  const [body] = statement.split(".")
  assert.ok(body, "statement has a payload segment")
  return JSON.parse(Buffer.from(body, "base64url").toString("utf8")) as StatementPayload
}

function signedBy(statement: string, keyHex: string): boolean {
  const [body, signature] = statement.split(".")
  if (!body || !signature) return false
  const key = createPublicKey({
    key: {
      kty: "OKP",
      crv: "Ed25519",
      x: Buffer.from(keyHex, "hex").toString("base64url"),
    },
    format: "jwk",
  })
  const kind = statementBody(statement).kind
  if (!kind) return false
  return verify(
    null,
    Buffer.concat([
      Buffer.from(`nessa-org-statement-v1\0${kind}\0`),
      Buffer.from(body, "base64url"),
    ]),
    key,
    Buffer.from(signature, "base64url"),
  )
}

function enableNativeLinking(namespace: string): void {
  const configPath = join(namespace, "config.json")
  const existing = existsSync(configPath)
    ? (JSON.parse(readFileSync(configPath, "utf8")) as Record<string, unknown>)
    : {}
  const updated = {
    ...existing,
    native: {
      enabled: true,
      listenAddress: "127.0.0.1:0",
    },
  }
  writeFileSync(configPath, `${JSON.stringify(updated, null, 2)}\n`)
}

export default story(
  {
    rule: "GUEST-005",
    scenario: "org-offers-attest-and-withdraw",
    needs: ["world.local", "people.many"],
    world: {
      gateway: gateway.local(),
      people: {
        owner: person({ role: "owner" }),
        sender: person(),
        teammate: person(),
      },
    },
  },
  async ({ world, people, seed }) => {
    assert.ok(world.gateway, "world has a gateway")
    enableNativeLinking(world.gateway.namespace)
    await world.server.restart()

    const admin = await people.owner.client()
    const sender = await people.sender.client()
    const teammate = await people.teammate.client()

    const { organizationId } = await admin.auth.session()
    const keys = await sender.org.keys()
    assert.equal(keys.organizationId, organizationId, "org.keys names the organization")
    assert.ok(keys.keys.length > 0, "org.keys returns at least one signing key")

    const peerGateway = ed25519()
    const gatewayKey = hex(peerGateway.raw)
    const provedAtMs = world.clock.wallNow()

    const forOther = await refusalCode(
      sender.org.attestGateway({
        gatewayKey,
        provedAtMs,
        proof: gatewayProof(
          peerGateway,
          organizationId,
          people.teammate.principalId,
          provedAtMs,
        ),
      }),
    )
    assert.equal(
      forOther,
      "gateway_proof_invalid",
      "registering a gateway with a proof for someone else is refused",
    )

    const staleAtMs = provedAtMs - STALE_PROOF_MS
    const stale = await refusalCode(
      sender.org.attestGateway({
        gatewayKey,
        provedAtMs: staleAtMs,
        proof: gatewayProof(
          peerGateway,
          organizationId,
          people.sender.principalId,
          staleAtMs,
        ),
      }),
    )
    assert.equal(
      stale,
      "gateway_proof_invalid",
      "registering a gateway with a ten-minute-old proof is refused",
    )

    const registration = await sender.org.attestGateway({
      gatewayKey,
      provedAtMs,
      proof: gatewayProof(
        peerGateway,
        organizationId,
        people.sender.principalId,
        provedAtMs,
      ),
    })
    const registered = statementBody(registration.statement)
    assert.equal(registered.kind, "gateway-registration")
    assert.equal(registered.gatewayKey, gatewayKey)
    assert.equal(registered.owner, people.sender.principalId)
    assert.ok(
      keys.keys.some((key) => signedBy(registration.statement, key)),
      "the gateway registration is signed by a key org.keys names",
    )

    const { offerId } = await sender.shares.offer({
      requestId: `org-offer-${seed}`,
      gatewayKey,
      subject: { kind: "person", id: people.teammate.principalId },
      title: "Launch plan",
    })
    const reaching = await teammate.shares.offers()
    assert.ok(
      reaching.offers.some((offer) => offer.offerId === offerId),
      "the teammate's share.offers lists the offer made to them",
    )

    const guest = ed25519()
    const guestKey = hex(guest.raw)
    const session = await teammate.org.attestSession({ gatewayKey, guestKey })
    const signed = statementBody(session.statement)
    assert.equal(signed.kind, "guest-session")
    assert.equal(signed.person, people.teammate.principalId)
    assert.equal(signed.guestKey, guestKey)
    assert.equal(signed.gatewayKey, gatewayKey)
    assert.ok(
      typeof signed.untilMs === "number" &&
        typeof signed.issuedAtMs === "number" &&
        signed.untilMs - signed.issuedAtMs <= SESSION_LIFE_MS,
      "the guest session lapses within five minutes",
    )
    assert.ok(
      keys.keys.some((key) => signedBy(session.statement, key)),
      "the guest session is signed by a key org.keys names",
    )

    const unreached = await refusalCode(
      sender.org.attestSession({ gatewayKey, guestKey }),
    )
    assert.equal(unreached, "no_offer", "a guest session no offer reaches is refused")

    const otherWithdraw = await refusalCode(teammate.shares.offerRevoke(offerId))
    assert.equal(
      otherWithdraw,
      "offer_not_found",
      "withdrawing someone else's offer is refused offer_not_found",
    )

    await sender.shares.offerRevoke(offerId)
    const withdrawn = await refusalCode(
      teammate.org.attestSession({ gatewayKey, guestKey }),
    )
    assert.equal(
      withdrawn,
      "no_offer",
      "a guest session after the offer is withdrawn is refused no_offer",
    )
  },
)
