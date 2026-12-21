import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import type { AppPackage, AppReview } from "@nessa/client"
import type { PersonClient } from "../../src/api.ts"
import { story } from "../../src/index.ts"
import { activity, appWorld, audited } from "../apps.ts"

const APP = "update-notes"

async function version(
  owner: PersonClient,
  packageVersion: string,
  requestedCapabilities: readonly string[],
): Promise<{ readonly pkg: AppPackage; readonly review: AppReview }> {
  const made = await owner.apps.starter(APP, "1.0.0")
  const manifest = {
    ...JSON.parse(Buffer.from(made.package.manifest, "base64").toString()),
    packageVersion,
    requestedCapabilities,
  }
  const pkg = {
    ...made.package,
    manifest: Buffer.from(JSON.stringify(manifest)).toString("base64"),
  }
  return { pkg, review: await owner.apps.review(pkg) }
}

export default story(
  {
    rule: "PLUGIN-005",
    scenario: "wider-update-asks-again",
    needs: ["world.local", "agent.mock", "records.read"],
    world: appWorld(),
  },
  async ({ world, people }) => {
    const owner = await people.owner.client()
    const first = await version(owner, "1.0.0", ["list", "read"])
    const same = await version(owner, "1.1.0", ["read", "list"])
    const wider = await version(owner, "1.2.0", ["list", "read", "issues"])
    const local = await version(owner, "1.3.0", ["list", "read", "issues"])
    for (const each of [first, same, wider])
      await owner.apps.approveVersion(APP, each.review.digest, true, randomUUID())
    await owner.apps.install(first.pkg, first.review.digest, randomUUID())

    const onCheck = await owner.apps.update(same.pkg, randomUUID())
    assert.equal(onCheck.kind, "updated", "a team version asking nothing new installs")
    assert.equal((await activity(owner, APP))?.digest, same.review.digest)

    const asked = await owner.apps.update(wider.pkg, randomUUID())
    assert.equal(asked.kind, "asked", "a version asking for more asks again")
    assert.equal(asked.review.trust, "team", "the sheet carries its trust tag")
    assert.equal(
      (await activity(owner, APP))?.digest,
      same.review.digest,
      "nothing is installed until the person answers",
    )
    assert.ok(await audited(world, APP, "app_update", "asked"))

    const approved = await owner.apps.update(wider.pkg, randomUUID(), {
      reviewedDigest: wider.review.digest,
      turnedOff: ["issues"],
    })
    assert.equal(approved.kind, "updated", "the person's yes installs it")
    assert.equal((await activity(owner, APP))?.digest, wider.review.digest)

    const again = await owner.apps.update(local.pkg, randomUUID())
    assert.equal(again.kind, "asked", "a version the team did not approve asks again")
    assert.equal(again.review.trust, "local")
    assert.deepEqual(
      again.kind === "asked" ? again.turnedOff : [],
      ["issues"],
      "what the person left off opens off",
    )
    assert.ok(await audited(world, APP, "app_update", "updated"))
  },
)
