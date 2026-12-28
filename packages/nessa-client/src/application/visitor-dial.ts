import type { ShareSubjectRef } from "../generated/product.js"
import type { VisitorDial, VisitorSubjectWire, WindowKey } from "../ports/visitor-dial.js"

export type VisitedOffer = {
  readonly subject: ShareSubjectRef
  readonly offerRevision: number
}

const DOMAIN = "nessa-visitor-dial/v1"
const NONCE = /^[0-9a-f]{64}$/

function framed(text: string): readonly number[] {
  const bytes = new TextEncoder().encode(text)
  if (bytes.length > 0xffff) throw new Error("A visited name is too long to prove")
  return [bytes.length >> 8, bytes.length & 0xff, ...bytes]
}

export function visitorSubject(subject: ShareSubjectRef): VisitorSubjectWire {
  if (subject.kind === "person") return { kind: "person", person: subject.id }
  if (subject.organizationId === undefined)
    throw new Error("A team is visited for by its organization")
  return { kind: "team", organization: subject.organizationId, group: subject.id }
}

export function visitorProofBytes(
  origin: string,
  nonce: string,
  subject: VisitorSubjectWire,
  offerRevision: number,
): Uint8Array {
  if (!NONCE.test(nonce)) throw new Error("The challenge is not 32 bytes of hex")
  const revision = new DataView(new ArrayBuffer(8))
  revision.setBigUint64(0, BigInt(offerRevision))
  return Uint8Array.from([
    ...new TextEncoder().encode(DOMAIN),
    ...framed(origin),
    ...(nonce.match(/../g) ?? []).map((pair) => Number.parseInt(pair, 16)),
    ...(subject.kind === "person"
      ? [1, ...framed(subject.person)]
      : [2, ...framed(subject.organization), ...framed(subject.group)]),
    ...new Uint8Array(revision.buffer),
  ])
}

export function visitorDial(
  key: WindowKey,
  origin: string,
  offer: VisitedOffer,
): VisitorDial {
  const subject = visitorSubject(offer.subject)
  const { offerRevision } = offer
  return {
    async prove(nonce) {
      const bytes = visitorProofBytes(origin, nonce, subject, offerRevision)
      const signature = await key.sign(bytes)
      return { windowKey: key.publicKey, subject, offerRevision, signature }
    },
  }
}
