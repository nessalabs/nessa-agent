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
  const [enterprise, keys] = await Promise.all([
    client.organization.getEnterprise(),
    client.organization.listKeys(),
  ])
  assert.ok(keys.items[0], `${user}'s organization has a key`)
  return { client, enterprise, keys, key: keys.items[0] }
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
  for (const { client, enterprise, keys, key } of [first, second]) {
    const { token } = await harness.invite(keys.organizationName, {
      organization: keys.organizationId,
      key,
      ofOne: enterprise.enterpriseId,
    })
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
