import { generateKeyPairSync, sign, verify, createPublicKey } from "node:crypto"
import { groupWithPeople, refusal } from "../lib/stress-groups.mjs"
import { setWindowLinking } from "../lib/stress-shared.mjs"

export const plan = {
  knob: "orgOffers",
  needs: ["modelProvider"],
  default: 1,
  what: "the organization's gateway names its signing key (org.keys); a person registers a gateway only with that gateway's own fresh possession proof for them (gateway_proof_invalid for someone else's or a ten-minute-old one), offers work on it to a teammate (share.offer), who sees the offer (share.offers) and gets a guest session statement for it, signed by the organization's key, naming them and their guest key and lapsing within five minutes; someone the offer does not reach is refused no_offer, and once the offer is withdrawn the teammate is refused no_offer too",
  after: 340,
}

const SESSION_LIFE_MS = 5 * 60 * 1000

const hex = (bytes) => Buffer.from(bytes).toString("hex")

function ed25519() {
  const { publicKey, privateKey } = generateKeyPairSync("ed25519")
  const raw = Buffer.from(publicKey.export({ format: "jwk" }).x, "base64url")
  return { raw, privateKey }
}

function gatewayProof(gateway, organizationId, person, provedAtMs) {
  const at = Buffer.alloc(8)
  at.writeBigUInt64BE(BigInt(provedAtMs))
  const message = Buffer.concat([
    Buffer.from("nessa-org-gateway-proof-v1\0"),
    gateway.raw,
    Buffer.from(organizationId),
    Buffer.from([0]),
    Buffer.from(person),
    Buffer.from([0]),
    at,
  ])
  return hex(sign(null, message, gateway.privateKey))
}

function statementBody(statement) {
  const [body] = statement.split(".")
  return JSON.parse(Buffer.from(body, "base64url").toString("utf8"))
}

const signedBy = (statement, keyHex) => {
  const [body, signature] = statement.split(".")
  const key = createPublicKey({
    key: {
      kty: "OKP",
      crv: "Ed25519",
      x: Buffer.from(keyHex, "hex").toString("base64url"),
    },
    format: "jwk",
  })
  const kind = statementBody(statement).kind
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

export default async function orgOffersStep(run, step, failures) {
  await setWindowLinking(run, true)
  try {
    await offersOnLinkedGateway(run, step, failures)
  } finally {
    await setWindowLinking(run, false).catch((error) => {
      failures.push(`linking was not turned back off: ${error.message ?? error}`)
    })
  }
}

async function offersOnLinkedGateway(run, step, failures) {
  const group = await groupWithPeople(run, step, "oo")
  try {
    const [sender, teammate] = group.people
    const { organizationId } = await group.admin.auth.session()
    const keys = await sender.client.org.keys()
    if (keys.organizationId !== organizationId || keys.keys.length === 0)
      failures.push(`org.keys answered ${JSON.stringify(keys)}`)
    const gateway = ed25519()
    const gatewayKey = hex(gateway.raw)
    const provedAtMs = Date.now()
    const forOther = await refusal(
      sender.client.org.attestGateway({
        gatewayKey,
        provedAtMs,
        proof: gatewayProof(gateway, organizationId, teammate.principalId, provedAtMs),
      }),
    )
    if (forOther !== "gateway_proof_invalid")
      failures.push(
        `registering a gateway with a proof for someone else: ${forOther}, not gateway_proof_invalid`,
      )
    const staleAtMs = provedAtMs - 10 * 60 * 1000
    const stale = await refusal(
      sender.client.org.attestGateway({
        gatewayKey,
        provedAtMs: staleAtMs,
        proof: gatewayProof(gateway, organizationId, sender.principalId, staleAtMs),
      }),
    )
    if (stale !== "gateway_proof_invalid")
      failures.push(
        `registering a gateway with a ten-minute-old proof: ${stale}, not gateway_proof_invalid`,
      )
    const registration = await sender.client.org.attestGateway({
      gatewayKey,
      provedAtMs,
      proof: gatewayProof(gateway, organizationId, sender.principalId, provedAtMs),
    })
    const registered = statementBody(registration.statement)
    if (
      registered.kind !== "gateway-registration" ||
      registered.gatewayKey !== gatewayKey ||
      registered.owner !== sender.principalId
    )
      failures.push(`the gateway registration says ${JSON.stringify(registered)}`)
    if (!keys.keys.some((key) => signedBy(registration.statement, key)))
      failures.push("the gateway registration is not signed by a key org.keys names")
    const { offerId } = await sender.client.shares.offer({
      requestId: `oo${step.index}-s${run.knobs.seed}`,
      gatewayKey,
      subject: { kind: "person", id: teammate.principalId },
      title: "Launch plan",
    })
    const reaching = await teammate.client.shares.offers()
    if (!reaching.offers.some((offer) => offer.offerId === offerId))
      failures.push("the teammate's share.offers does not list the offer made to them")
    const guest = ed25519()
    const session = await teammate.client.org.attestSession({
      gatewayKey,
      guestKey: hex(guest.raw),
    })
    const signed = statementBody(session.statement)
    if (
      signed.kind !== "guest-session" ||
      signed.person !== teammate.principalId ||
      signed.guestKey !== hex(guest.raw) ||
      signed.gatewayKey !== gatewayKey ||
      signed.untilMs - signed.issuedAtMs > SESSION_LIFE_MS
    )
      failures.push(`the guest session says ${JSON.stringify(signed)}`)
    if (!keys.keys.some((key) => signedBy(session.statement, key)))
      failures.push("the guest session is not signed by a key org.keys names")
    const unreached = await refusal(
      sender.client.org.attestSession({ gatewayKey, guestKey: hex(guest.raw) }),
    )
    if (unreached !== "no_offer")
      failures.push(`a guest session no offer reaches: ${unreached}, not no_offer`)
    const otherWithdraw = await refusal(teammate.client.shares.offerRevoke(offerId))
    if (otherWithdraw !== "offer_not_found")
      failures.push(
        `withdrawing someone else's offer: ${otherWithdraw}, not offer_not_found`,
      )
    await sender.client.shares.offerRevoke(offerId)
    const withdrawn = await refusal(
      teammate.client.org.attestSession({ gatewayKey, guestKey: hex(guest.raw) }),
    )
    if (withdrawn !== "no_offer")
      failures.push(
        `a guest session after the offer was withdrawn: ${withdrawn}, not no_offer`,
      )
  } finally {
    await group.close()
  }
}
