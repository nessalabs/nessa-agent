import { expect, it } from "vitest"
import { answeringClient, losing, refusing } from "../entrances/testing.js"
import { notAllowedDetails } from "./not-allowed.js"

const refused = (error: Error) =>
  answeringClient({ "issues.update": () => Promise.reject(error) })
    .calls.issues.update({ issueId: "i", ifRevision: 1 })
    .catch((reason: unknown) => reason)

it("[MANAGE-007|test|the-client-tells-what-is-missing] names the right a caller lacks, or that no right opens the call", async () => {
  const missing = { missing: "issues.change" }
  expect(
    notAllowedDetails(await refused(refusing("not_allowed", { details: missing }))),
  ).toEqual(missing)
  expect(
    notAllowedDetails(
      await refused(refusing("not_allowed", { details: { closed: true } })),
    ),
  ).toEqual({ closed: true })
  for (const details of [undefined, null, { missing: 1 }, { closed: false }, { more: 1 }])
    expect(
      notAllowedDetails(await refused(refusing("not_allowed", { details }))),
    ).toBeUndefined()
  expect(
    notAllowedDetails(await refused(refusing("issue_closed", { details: missing }))),
  ).toBeUndefined()
  expect(notAllowedDetails(await refused(losing()))).toBeUndefined()
})
