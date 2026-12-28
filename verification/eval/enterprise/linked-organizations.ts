import assert from "node:assert/strict"
import type { PersonClient, World } from "../src/index.ts"
import { enterpriseOf, waitFor, waitForDirectorySync } from "../src/index.ts"
import { realTimer } from "../src/time.ts"
import { signInHostedSession } from "./hosted-window.ts"

export type LinkedOrganization = {
  readonly id: string
  readonly name: string
  readonly admin: PersonClient
}

async function signedIn(url: string, user: string, now: () => number) {
  const { client } = await signInHostedSession(url, user, now, "eval-linked")
  return { client, keys: await client.organization.listKeys() }
}

export async function linkOrganizations(
  world: World,
  urls: readonly [string, string],
  abort: AbortSignal,
): Promise<readonly [LinkedOrganization, LinkedOrganization]> {
  const harness = enterpriseOf(world)
  await waitForDirectorySync(harness.idp, realTimer())
  const now = () => world.clock.wallNow()
  const [first, second] = [
    await signedIn(urls[0], "admin_a", now),
    await signedIn(urls[1], "admin_b", now),
  ]
  for (const { client, keys } of [first, second]) {
    const { token } = await harness.invite(keys.organizationName)
    const joined = await client.organization.joinEnterprise({ token })
    assert.equal(joined.state, "joined")
  }
  await Promise.all(
    [first, second].map(({ client }) =>
      waitFor(
        () => client.organization.getEnterprise(),
        ({ organizations }) =>
          organizations.filter(({ state }) => state === "joined").length === 2,
        abort,
        "both organizations to see each other in the enterprise",
      ),
    ),
  )
  const linked = ({ client, keys }: typeof first): LinkedOrganization => ({
    id: keys.organizationId,
    name: keys.organizationName,
    admin: client,
  })
  return [linked(first), linked(second)]
}
