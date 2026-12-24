import assert from "node:assert/strict"
import { gateway, mock, story } from "../../src/index.ts"
import { everyCredential } from "../../src/client-steps.ts"

const answered = (code: string) => (error: unknown) =>
  typeof error === "object" && error !== null && "code" in error && error.code === code

const closedToRetry = (error: unknown): boolean =>
  typeof error === "object" &&
  error !== null &&
  (("closeReason" in error &&
    error.closeReason === "temporary_unavailable" &&
    "retryable" in error &&
    error.retryable === true) ||
    ("cause" in error && closedToRetry(error.cause)))

const aWait = (error: unknown) =>
  closedToRetry(error) || answered("temporarily_unavailable")(error)

export default story(
  {
    rule: "NDEV-062",
    scenario: "a-store-outage-is-answered-as-a-wait",
    needs: ["world.local", "agent.mock", "fault.flags"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people }) => {
    const client = await people.owner.client()
    const listed = await everyCredential(client)
    await world.faults.flags.set(["policy-unavailable"])
    await assert.rejects(
      () => everyCredential(client),
      aWait,
      "a request Cedar cannot evaluate now is answered as a wait, not unauthorized",
    )
    await world.faults.flags.clear()
    const readmitted = await people.owner.connect()
    assert.deepEqual(
      (await everyCredential(readmitted)).credentials.map((each) => each.id),
      listed.credentials.map((each) => each.id),
      "the same credential is admitted once Cedar answers again",
    )

    await world.faults.flags.set(["access-unavailable"])
    await assert.rejects(
      () => everyCredential(readmitted),
      aWait,
      "a live connection the store cannot recheck is closed to retry, not signed out",
    )
    await assert.rejects(
      () => people.owner.connect(),
      aWait,
      "signing in while the store cannot answer is refused as a wait",
    )
    await world.faults.flags.clear()
    const again = await people.owner.connect()
    assert.equal(
      (await everyCredential(again)).credentials.length,
      listed.credentials.length,
      "the same credential signs in again once the store answers",
    )
  },
)
