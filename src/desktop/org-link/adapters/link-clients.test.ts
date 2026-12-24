import { answeringClient, refusing } from "@nessa/client/testing"
import { expect, it } from "vitest"
import { linkRefusalText } from "../ui/refusal-text"
import { macClient, organizationClient } from "./link-clients"

const key = "a".repeat(64)
const linked = {
  organizationId: "acme",
  organizationName: "Acme",
  keys: [key],
  registeredUntilMs: 2,
  renewFromMs: 1,
}

it("asks the Mac for its link, its proof and to unlink", async () => {
  const { calls, asked } = answeringClient({
    "organization.getLink": () => ({ gatewayKey: key, link: linked }),
    "organization.unlink": () => ({ removedShares: 2 }),
    "organization.proveGateway": () => ({
      gatewayKey: key,
      proof: "d".repeat(128),
      provedAtMs: 1,
    }),
    "organization.link": () => {
      throw refusing("organization_mismatch")
    },
  })
  const { org } = macClient({ ...calls })
  expect((await org.linkStatus()).link).toEqual(linked)
  expect(await org.unlink()).toEqual({ removedShares: 2 })
  await org.gatewayProof({ organizationId: "acme", person: "owner" })
  expect(asked.at(-1)?.params).toEqual({ organizationId: "acme", person: "owner" })
  const refused = await org
    .link({
      organizationId: "acme",
      organizationName: "Acme",
      keys: [key],
      registration: "sealed",
    })
    .catch((error: unknown) => error)
  expect(linkRefusalText(refused)).toBe(
    "This Mac is linked to another organization. Unlink it there first.",
  )
})

it("reads and changes the person's own offers in the organization", async () => {
  const { calls, asked } = answeringClient({
    "shareOffers.list": () => ({ items: [] }),
    "shareOffers.create": () => ({ offerId: "o1" }),
    "shareOffers.revoke": () => ({}),
    "shares.getCandidates": () => ({ people: [], teams: [], complete: true }),
  })
  const productSession = { principalId: "owner", methods: ["organization.listKeys"] }
  const organization = organizationClient({ ...calls, productSession })
  expect(organization.productSession).toBe(productSession)
  await organization.shares.sentOffers()
  const subject = { kind: "person" as const, id: "kai" }
  await organization.shares.offer({ requestId: "r1", gatewayKey: key, subject })
  await organization.shares.offerRevoke("o1")
  await organization.shares.candidates("")
  await organization.shares.candidates("ka")
  expect(asked.map(({ params }) => params)).toEqual([
    { sent: true },
    { requestId: "r1", gatewayKey: key, subject },
    { offerId: "o1" },
    {},
    { query: "ka" },
  ])
})
