import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { gateway, mock, story, waitFor, type World } from "../../src/index.ts"
import { connectApp, installPackage } from "../apps.ts"
import {
  grantSwitches,
  hostWindow,
  openAppPage,
  settledApps,
  switchedOn,
} from "../pages/apps.ts"
import { APPS_AUDIT, auditRecords, type AuditRecord } from "../records/audit.ts"

async function credentialRecords(world: World, appId: string, phase: string) {
  return (await world.records.read<AuditRecord>(APPS_AUDIT)).filter(
    ({ value }) =>
      value.kind === "app_credential" && value.appId === appId && value.phase === phase,
  ).length
}

export default story(
  {
    rule: "APPGRANT-004",
    scenario: "local-code-needs-this-computers-yes",
    needs: [
      "world.local",
      "world.window.chromium",
      "world.window.host",
      "agent.mock",
      "records.read",
    ],
    world: {
      gateway: gateway.local(),
      agents: { codex: mock.codex() },
      records: [auditRecords],
    },
  },
  async ({ world, people, abort }) => {
    const owner = await people.owner.client()
    const appId = `program-${randomUUID().slice(0, 8)}`
    await installPackage(owner, appId, (manifest) => manifest, "node")
    const { window, host } = await hostWindow(people.owner, abort)
    const page = window.page
    await openAppPage(page, abort, appId)
    const program = grantSwitches(page, appId)
    const changes = async () =>
      (await host.asked()).appGrantChanges
        .filter((each) => each.appId === appId)
        .map((each) => [each.request, each.on])

    await page.locator(`[data-installed-app-open="${appId}"]`).click()
    await waitFor(
      () => host.asked(),
      (seen) => seen.appOpens.some((each) => each.appId === appId),
      abort,
      "the host to be asked to open the app",
    )
    await program.waitFor()
    await settledApps(page, abort, "Open")
    assert.equal(await program.count(), 1, "one switch: running its program")
    assert.equal(
      await switchedOn(program),
      false,
      "installed from elsewhere, it may not run",
    )
    assert.equal(
      await credentialRecords(world, appId, "issued"),
      0,
      "Open issues no credential",
    )
    assert.ok(
      !(await host.asked()).appConfirms.some((each) => each.appId === appId),
      "Open asks no dialog",
    )

    const asked = (await host.asked()).appConfirms.length
    await host.answerApps([false])
    await program.click()
    await waitFor(
      () => host.asked(),
      (seen) => seen.appConfirms.length > asked,
      abort,
      "the program's own dialog to be asked",
    )
    await settledApps(page, abort, "Cancel in the program's dialog")
    assert.deepEqual((await host.asked()).appConfirms.slice(asked), [
      { appId, localCode: true },
    ])
    assert.deepEqual(await changes(), [], "Cancel changes no grant")
    assert.deepEqual((await host.appGrants(appId)).granted, [], "Cancel grants nothing")
    assert.equal(
      await credentialRecords(world, appId, "issued"),
      0,
      "Cancel issues no credential",
    )

    await host.answerApps([true])
    await program.click()
    await waitFor(
      changes,
      (made) => made.length === 1,
      abort,
      "the grant to be turned on",
    )
    await settledApps(page, abort, "Yes in the program's dialog")
    await waitFor(
      () => switchedOn(program),
      (on) => on,
      abort,
      "the program switch to show on",
    )
    assert.deepEqual(await changes(), [["localCode", true]])
    assert.equal(
      await credentialRecords(world, appId, "issued"),
      1,
      "Yes issues one credential",
    )
    const handed = (await host.asked()).appCredentials.filter(
      (each) => each.appId === appId,
    )
    assert.equal(handed.length, 1, "the host is handed that credential")
    ;(await connectApp(world, handed[0].credential)).close()

    await program.click()
    await waitFor(
      changes,
      (made) => made.length === 2,
      abort,
      "the grant to be turned off",
    )
    await settledApps(page, abort, "turning the program off")
    await waitFor(
      () => switchedOn(program),
      (on) => !on,
      abort,
      "the program switch to show off",
    )
    assert.deepEqual(await changes(), [
      ["localCode", true],
      ["localCode", false],
    ])
    assert.ok(
      (await credentialRecords(world, appId, "revoked")) > 0,
      "turning it off revokes its credentials at the gateway",
    )
    await assert.rejects(
      connectApp(world, handed[0].credential).then((ended) => ended.close()),
      "the handed credential no longer signs in after off",
    )
    assert.deepEqual(window.errors(), [])
  },
)
