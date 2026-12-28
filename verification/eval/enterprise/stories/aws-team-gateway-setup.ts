import assert from "node:assert/strict"
import { readdirSync, readFileSync } from "node:fs"
import { join } from "node:path"
import type { AwsSetupView } from "@nessa/client/internal"
import { gateway, person, story, waitFor } from "../../src/index.ts"
import {
  AWS_PROFILE,
  AWS_PUBLIC_ADDRESS,
  AWS_RELEASE,
  AWS_ZONE,
  startFakeAwsAccount,
  type FakeAwsState,
} from "../fake-aws-account.ts"
import { openDevicesView, showTasksView } from "../hosted-window.ts"

const STEP_TIMEOUT_MS = 20_000

const FORM = {
  gatewayAddress: "team.stress.example.com",
  adminEmail: "admin@stress.example.com",
  sizes: { gateway: "t3.medium", database: "db.t4g.small", twoZones: false },
} as const

function readAuditEvidence(folder: string): readonly Record<string, unknown>[] {
  const file = readdirSync(folder, { recursive: true }).find((entry) =>
    String(entry).endsWith(join("aws-setup-audit", "events.jsonl")),
  )
  if (!file) return []
  return readFileSync(join(folder, String(file)), "utf8")
    .split("\n")
    .filter(Boolean)
    .map((line) => JSON.parse(line) as Record<string, unknown>)
}

async function refusalOf(promise: Promise<unknown>): Promise<string> {
  try {
    await promise
    return "answered"
  } catch (error) {
    return (error as { code?: string }).code ?? String(error)
  }
}

export default story(
  {
    rule: "AWSDEP-017",
    scenario: "aws-setup-wizard-and-retry",
    needs: ["world.local", "world.window.chromium"],
    world: {
      gateway: gateway.local(),
      people: { owner: person({ role: "owner" }) },
    },
  },
  async ({ world, people, abort }) => {
    const account = await startFakeAwsAccount(abort)
    try {
      await world.server.restart({ env: account.environment() })
      assert.ok(world.gateway, "world has a gateway")
      const owner = await people.owner.client()
      const aws = owner.machines
      const at = ({ setup, run }: AwsSetupView) => ({ setup, run })

      const reaches = async (steps: readonly string[], what: string) => {
        const view = await waitFor(
          async () => {
            const current = (await aws.getAwsSetup()).setup
            return current && steps.includes(current.step) ? current : null
          },
          (found) => found !== null,
          AbortSignal.any([abort, AbortSignal.timeout(STEP_TIMEOUT_MS)]),
          `AWS setup to reach ${what}`,
        )
        assert.ok(view, `AWS setup reached ${what}`)
        return view
      }
      const cloud = async (
        predicate: (state: FakeAwsState) => boolean,
        what: string,
      ): Promise<FakeAwsState> => {
        const state = await waitFor(
          async () => {
            const current = await account.state()
            return predicate(current) ? current : null
          },
          (found) => found !== null,
          AbortSignal.any([abort, AbortSignal.timeout(STEP_TIMEOUT_MS)]),
          `fake CloudFormation to show ${what}`,
        )
        assert.ok(state, `fake CloudFormation showed ${what}`)
        return state
      }

      const beforeAudit = readAuditEvidence(world.gateway.directory).length

      await account.reset()
      const { items: profiles } = await aws.listAwsSetupProfiles()
      const found = profiles.find((each) => each.name === AWS_PROFILE)
      assert.equal(found?.region, account.region)
      assert.equal(found?.kind, "keys")
      assert.equal(
        await refusalOf(
          aws.beginAwsSetup({ profile: "nobody" }).then(({ setup }) => setup),
        ),
        "aws_profile_unknown",
      )
      assert.equal(
        await refusalOf(
          aws.beginAwsSetup({ profile: "no-region" }).then(({ setup }) => setup),
        ),
        "aws_region_needed",
      )

      const begun = (await aws.beginAwsSetup({ profile: AWS_PROFILE })).setup
      assert.equal(begun.release, AWS_RELEASE)
      assert.equal(begun.region, account.region)
      const offered = await reaches(["offering"], "the offer to create")
      assert.equal(offered.offer, "create")

      const { template } = await aws.getAwsSetupTemplate({ sizes: FORM.sizes })
      const { Parameters, Resources } = JSON.parse(template) as {
        Parameters: Record<string, { Default?: unknown }>
        Resources: Record<string, unknown>
      }
      assert.equal(Parameters.GatewayInstanceType?.Default, FORM.sizes.gateway)
      assert.equal(Parameters.DatabaseInstanceClass?.Default, FORM.sizes.database)

      const planned = (await aws.planAwsSetup({ ...at(offered), form: FORM })).setup
      assert.equal(planned.step, "planning")
      const shown = await reaches(["shown"], "the change set")
      assert.ok(
        (shown.changes?.length ?? 0) > 0 &&
          shown.changes!.every(
            (each) => each.action === "add" && Object.hasOwn(Resources, each.logicalId),
          ),
      )
      assert.equal(
        await refusalOf(
          aws
            .approveAwsSetup(at({ ...shown, setup: shown.setup + 1 }))
            .then(({ setup }) => setup),
        ),
        "aws_setup_moved_on",
      )
      assert.equal((await account.state()).executions, 0)

      await aws.approveAwsSetup(at(shown))
      const first = await cloud((state) => state.executions === 1, "the first execution")
      assert.equal(first.planned?.HostedZoneId, AWS_ZONE.id)
      assert.equal(await account.settle("undone"), true)
      const undone = await reaches(["undone"], "the rolled-back creation")
      await aws.retryAwsSetup(at(undone))
      const failed = await reaches(["removable"], "the removable failed stack")
      assert.notEqual(failed.run, undone.run)
      await aws.deleteAwsSetup(at(failed))
      const again = await reaches(["offering"], "the offer after removal")
      assert.equal(
        (await account.state()).stacks.some(
          (stack) => stack.status !== "DELETE_COMPLETE",
        ),
        false,
      )
      assert.equal(
        await refusalOf(aws.approveAwsSetup(at(shown)).then(({ setup }) => setup)),
        "aws_setup_moved_on",
      )

      await account.point(FORM.gatewayAddress)
      await aws.planAwsSetup({ ...at(again), form: FORM })
      const second = await reaches(["shown"], "the second change set")
      await aws.approveAwsSetup(at(second))
      await cloud((state) => state.executions === 2, "the second execution")
      assert.equal(await account.settle("done"), true)
      const ready = await reaches(["ready"], "ready")
      const made = (await account.state()).stacks.find(
        (stack) => stack.name === "Nessa" && stack.status === "CREATE_COMPLETE",
      )
      assert.equal(made?.protected, true)
      assert.ok(made?.tags?.nessa_deployment)
      assert.equal(made?.parameters?.NessaVersion, AWS_RELEASE)
      assert.equal(made?.parameters?.GatewayAddress, FORM.gatewayAddress)
      assert.equal(ready.trouble, undefined)
      assert.equal(made?.parameters?.HostedZoneId, "")
      assert.equal(made?.parameters?.IdentityIssuer, "")

      const served = await aws.getAwsSetupGateway({ setup: ready.setup })
      assert.equal(served.pointAt, AWS_PUBLIC_ADDRESS)
      assert.equal(served.recorded, false)

      const next = (await aws.beginAwsSetup({ profile: AWS_PROFILE })).setup
      assert.notEqual(next.setup, ready.setup)
      assert.equal(
        await refusalOf(aws.retryAwsSetup(at(ready)).then(({ setup }) => setup)),
        "aws_setup_moved_on",
      )
      await reaches(["ready"], "ready for existing stack")
      const after = await account.state()
      assert.equal(after.executions, 2)
      assert.equal(after.plans, 2)

      const kept = readAuditEvidence(world.gateway.directory).slice(beforeAudit)
      const said = (action: string, stage: string, detail?: string) =>
        kept.filter(
          (line) =>
            line.action === action &&
            line.stage === stage &&
            (detail === undefined ||
              line.detail === detail ||
              (line.detail as { outcome?: string } | undefined)?.outcome === detail),
        )
      assert.ok(kept.length > 0)
      assert.equal(
        kept.some((line) => !line.initiator || line.profile !== AWS_PROFILE),
        false,
      )
      assert.equal(said("execute_change_set", "asked").length, 2)
      assert.equal(said("execute_change_set", "settled", "undone").length, 1)
      assert.equal(said("execute_change_set", "settled", "applied").length, 1)
      assert.equal(said("remove_stack", "answered", "done").length, 1)
      assert.ok(said("protect_stack", "answered", "done").length >= 1)

      const open = (await aws.getAwsSetup()).setup
      assert.ok(open)
      await aws.closeAwsSetup({ setup: open.setup })
      assert.equal((await aws.getAwsSetup()).setup, undefined)
      assert.equal(
        await refusalOf(aws.retryAwsSetup(at(open)).then(({ setup }) => setup)),
        "aws_setup_not_open",
      )

      await account.reset()

      const window = await people.owner.window()
      try {
        const page = window.page
        const shows = (name: string) =>
          page
            .locator(`[data-devices-page="add-aws"][data-aws-page="${name}"]`)
            .waitFor({ timeout: STEP_TIMEOUT_MS })

        await openDevicesView(page, abort)
        await page.locator('[data-devices-action="add"]').click()
        await page.locator('[data-devices-add="cloud"]').click()
        await page.locator('[data-devices-add-cloud="aws"]').click()
        await shows("profiles")
        await page.locator(`[data-aws-profile="${AWS_PROFILE}"]`).click()
        await shows("create")
        assert.equal(await page.locator('[data-aws-field="hosted-zone"]').count(), 0)
        await page.locator('[data-aws-field="gateway-address"]').fill(FORM.gatewayAddress)
        await page.locator('[data-aws-field="admin-email"]').fill(FORM.adminEmail)

        await page.locator('[data-aws-field="signs-in"]').click()
        await page
          .locator('[role^="menuitem"], [role="option"]')
          .filter({ hasText: "company" })
          .click()
        await page.locator('[data-aws-field="issuer"]').fill("https://login.example.com")
        await page.locator('[data-aws-field="client-id"]').fill("nessa-app")
        await page.locator('[data-aws-field="enterprise-name"]').fill("Acme Group")
        await waitFor(
          () => page.locator("[data-aws-group]").count(),
          (groups) => groups === 5,
          AbortSignal.any([abort, AbortSignal.timeout(STEP_TIMEOUT_MS)]),
          "the resources without accounts in AWS",
        )
        const total = page.locator("[data-aws-total]")
        const estimated = await total.innerText()
        await page.locator('[data-aws-field="gateway-size"]').click()
        await page
          .locator('[role^="menuitem"], [role="option"]')
          .filter({ hasText: "t3.large" })
          .click()
        await waitFor(
          async () => (await total.innerText()) !== estimated,
          (changed) => changed,
          AbortSignal.any([abort, AbortSignal.timeout(STEP_TIMEOUT_MS)]),
          "the estimate to follow the size",
        )

        const executionsBefore = (await account.state()).executions
        await page.locator('[data-aws-action="plan"]').click()
        const confirming = page.locator("[data-aws-confirm]")
        await confirming.getByText("t3.large").waitFor({ timeout: STEP_TIMEOUT_MS })
        assert.equal((await account.state()).executions, executionsBefore)

        await confirming.locator('[data-aws-action="approve"]').click()
        await shows("working")
        await page
          .locator('[data-aws-work-row][data-state="working"]')
          .first()
          .waitFor({ timeout: STEP_TIMEOUT_MS })
        await cloud(
          (state) => state.executions === executionsBefore + 1,
          "window execution",
        )
        assert.equal(await account.settle("done"), true)
        await shows("ready")

        const given = (await account.state()).stacks.find(
          (stack) => stack.status === "CREATE_COMPLETE",
        )?.parameters
        assert.equal(given?.HostedZoneId, AWS_ZONE.id)
        assert.equal(given?.IdentityIssuer, "https://login.example.com/")
        assert.equal(given?.IdentityClientId, "nessa-app")
        assert.equal(given?.EnterpriseName, "Acme Group")
        await page
          .getByText("login.example.com · invite only")
          .waitFor({ timeout: STEP_TIMEOUT_MS })

        const address = page.locator("[data-aws-address]")
        await waitFor(
          async () =>
            (await address.count()) > 0 &&
            !(await address.innerText()).includes("Reading"),
          (named) => named,
          AbortSignal.any([abort, AbortSignal.timeout(10_000)]),
          "ready page to show gateway address",
        )
        const host = (await address.innerText()).trim()
        await page.locator('[data-aws-action="connect"]').click()
        const joining = page.locator('[data-devices-page="add-organization"]')
        await joining.waitFor({ timeout: 10_000 })
        assert.equal(
          await joining.locator("[data-organization-address]").inputValue(),
          host,
        )
      } finally {
        try {
          const openWindowSetup = (await aws.getAwsSetup()).setup
          if (openWindowSetup) await aws.closeAwsSetup({ setup: openWindowSetup.setup })
        } finally {
          try {
            await showTasksView(window.page).catch(() => {})
          } finally {
            await window.close()
          }
        }
      }
    } finally {
      await account.close()
    }
  },
)
