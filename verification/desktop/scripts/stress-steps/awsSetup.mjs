import { readFileSync, readdirSync } from "node:fs"
import { join } from "node:path"
import { waitFor } from "../lib/gateway-stack.mjs"
import { css } from "../lib/selectors.mjs"
import { showTasks } from "../lib/stress-conversation.mjs"
import {
  AWS_PROFILE,
  AWS_PUBLIC_ADDRESS,
  AWS_RELEASE,
  AWS_ZONE,
} from "../stress-fixtures/awsAccount.mjs"
import { openDevices } from "./gatewayPairing.mjs"

export const plan = {
  knob: "awsSetups",
  default: 1,
  what: "a team gateway set up in an AWS account through the gateway's own methods against a stand-in CloudFormation: the profile found, a first change set shown and applied, a creation AWS rolled back removed and tried again, a press from an earlier view refused with nothing called, the stack protected and the gateway asked which release it serves before ready, the same stack found ready by a second setup, the evidence the gateway kept of every change it asked for, a setup that is closed, and the same setup made by hand in the window from Add device to the page that says the gateway is ready",
  after: 356,
  needs: ["awsAccount"],
  make: (knobs) =>
    Array.from({ length: knobs.awsSetups }, (_, slot) => ({
      kind: "awsSetup",
      slot,
    })),
}

function evidence(folder) {
  const file = readdirSync(folder, { recursive: true }).find((path) =>
    String(path).endsWith(join("aws-setup-audit", "events.jsonl")),
  )
  if (!file) return []
  return readFileSync(join(folder, String(file)), "utf8")
    .split("\n")
    .filter(Boolean)
    .map((line) => JSON.parse(line))
}

const FORM = {
  gatewayAddress: "team.stress.example.com",
  adminEmail: "admin@stress.example.com",
}

export default async function awsSetupStep(run, step, failures) {
  const say = (message) => failures.push(`awsSetup: ${message}`)
  const account = run.stack.fixtures.awsAccount
  if (!account) {
    say("the awsAccount fixture did not start")
    return
  }
  const wire = run.client.wire
  const ask = (method, params = {}) => wire.request(`cloud.aws.${method}`, params)
  const refusal = async (method, params) => {
    try {
      await ask(method, params)
      return "answered"
    } catch (error) {
      return error?.code ?? String(error)
    }
  }
  const reaches = async (steps, what) => {
    let last
    const reached = await waitFor(async () => {
      last = (await ask("read")).setup
      return steps.includes(last?.step)
    }, 20_000)
    if (!reached) throw new Error(`never reached ${what}: ${JSON.stringify(last)}`)
    return last
  }
  const cloud = async (settled, what) => {
    let last
    const reached = await waitFor(async () => {
      last = await account.state()
      return settled(last)
    }, 20_000)
    if (!reached)
      throw new Error(`the stand-in never showed ${what}: ${JSON.stringify(last)}`)
    return last
  }
  const at = (view) => ({ setup: view.setup, run: view.run })
  const before = evidence(run.stack.gateway.directory).length

  try {
    await account.reset()
    const { profiles } = await ask("profiles")
    const found = profiles.find((profile) => profile.name === AWS_PROFILE)
    if (found?.region !== account.region || found?.kind !== "keys")
      say(`the profile was not listed as it is filed: ${JSON.stringify(profiles)}`)
    if ((await refusal("begin", { profile: "nobody" })) !== "aws_profile_unknown")
      say("a profile that is not filed was not refused")
    if ((await refusal("begin", { profile: "no-region" })) !== "aws_region_needed")
      say("a profile without a region was opened without one")

    const begun = (await ask("begin", { profile: AWS_PROFILE })).setup
    if (begun.release !== AWS_RELEASE || begun.region !== account.region)
      say(`the setup does not name its release and region: ${JSON.stringify(begun)}`)
    const offered = await reaches(["offering"], "the offer to create")
    if (offered?.offer !== "create") say(`an empty account was not offered a create`)

    const planned = (await ask("plan", { ...at(offered), form: FORM })).setup
    if (planned.step !== "planning")
      say(`the plan press did not answer at once: ${planned.step}`)
    const shown = await reaches(["shown"], "the change set")
    if (!shown?.changes?.length || shown.changes.some((each) => each.action !== "add"))
      say(`a first change set does not show additions: ${JSON.stringify(shown?.changes)}`)
    if (
      (await refusal("approve", { setup: shown.setup + 1, run: shown.run })) !==
      "aws_setup_moved_on"
    )
      say("a press naming another setup was taken")
    if ((await account.state()).executions !== 0)
      say("a refused press reached CloudFormation")

    await ask("approve", at(shown))
    const first = await cloud((state) => state.executions === 1, "the execution")
    if (first.planned?.HostedZoneId !== AWS_ZONE.id)
      say(`the zone that holds the name was not found: ${JSON.stringify(first.planned)}`)
    if (!(await account.settle("undone"))) say("the stand-in had nothing to roll back")
    const undone = await reaches(["undone"], "the creation AWS rolled back")
    await ask("again", at(undone))
    const failed = await reaches(["removable"], "the failed first creation")
    if (failed.run === undone.run) say("trying again did not start a new attempt")
    await ask("remove", at(failed))
    const again = await reaches(["offering"], "the offer after the removal")
    if (
      (await account.state()).stacks.some((stack) => stack.status !== "DELETE_COMPLETE")
    )
      say("the rolled back stack was not removed")
    if ((await refusal("approve", at(shown))) !== "aws_setup_moved_on")
      say("a press from the earlier attempt was taken")

    await account.point(FORM.gatewayAddress)
    await ask("plan", { ...at(again), form: FORM })
    const second = await reaches(["shown"], "the second change set")
    await ask("approve", at(second))
    await cloud((state) => state.executions === 2, "the second execution")
    if (!(await account.settle("done"))) say("the stand-in had nothing to finish")
    const ready = await reaches(["ready"], "ready")
    const made = (await account.state()).stacks.find(
      (stack) => stack.name === "Nessa" && stack.status === "CREATE_COMPLETE",
    )
    if (!made?.protected) say("ready was answered before termination protection")
    if (!made?.tags?.nessa_deployment) say("the stack does not carry the deployment tag")
    if (made?.parameters?.NessaVersion !== AWS_RELEASE)
      say(`the stack was not given the release: ${JSON.stringify(made?.parameters)}`)
    if (made?.parameters?.GatewayAddress !== FORM.gatewayAddress)
      say("the stack was not given the form")
    if (ready?.trouble) say(`ready carries trouble: ${JSON.stringify(ready.trouble)}`)
    if (made?.parameters?.HostedZoneId !== "")
      say("a name that already points somewhere was given a record")
    const served = await ask("gateway", { setup: ready.setup })
    if (served.pointAt !== AWS_PUBLIC_ADDRESS || served.recorded !== false)
      say(`the address to point the name at was not answered: ${JSON.stringify(served)}`)

    const next = (await ask("begin", { profile: AWS_PROFILE })).setup
    if (next.setup === ready?.setup) say("a second setup kept the first one's name")
    if ((await refusal("again", at(ready))) !== "aws_setup_moved_on")
      say("the setup that was left still took a press")
    await reaches(["ready"], "ready for the stack that is already there")
    const after = await account.state()
    if (after.executions !== 2 || after.plans !== 2)
      say(`finding a ready stack changed it: ${JSON.stringify(after)}`)

    const kept = evidence(run.stack.gateway.directory).slice(before)
    const said = (action, stage, detail) =>
      kept.filter(
        (line) =>
          line.action === action &&
          line.stage === stage &&
          (detail === undefined ||
            line.detail === detail ||
            line.detail?.outcome === detail),
      )
    if (kept.length === 0) say("the gateway kept no evidence of what it asked of AWS")
    if (kept.some((line) => !line.initiator || line.profile !== AWS_PROFILE))
      say(`evidence without who asked or which profile: ${JSON.stringify(kept[0])}`)
    if (said("execute_change_set", "asked").length !== 2)
      say("the two applied change sets were not both recorded before they were asked for")
    if (
      said("execute_change_set", "settled", "undone").length !== 1 ||
      said("execute_change_set", "settled", "applied").length !== 1
    )
      say(
        `how the change sets ended was not kept: ${JSON.stringify(said("execute_change_set", "settled"))}`,
      )
    if (said("remove_stack", "answered", "done").length !== 1)
      say("the removal of the rolled back stack was not kept")
    if (said("protect_stack", "answered", "done").length < 1)
      say("turning on protection was not kept")
    if (
      said("execute_change_set", "asked").some(
        (line) => !String(line.change_set).includes("changeSet"),
      )
    )
      say("an applied change set is not named in its evidence")

    const open = (await ask("read")).setup
    await ask("close", { setup: open.setup })
    if ((await ask("read")).setup) say("a closed setup is still open")
    if ((await refusal("again", at(open))) !== "aws_setup_not_open")
      say("a closed setup took a press")

    await account.reset()
    await run.exclusive(() => inTheWindow(run.page, { say, cloud, account, ask }))
  } catch (error) {
    say(error?.message ?? String(error))
  }
}

/**
 * The same setup by hand: Devices, Add device, Cloud, AWS, the profile, the
 * form, the changes, Create, and the page that says the gateway is ready.
 */
async function inTheWindow(page, { say, cloud, account, ask }) {
  const aws = (rest) => page.locator(`[data-devices-page="add-aws"]${rest}`)
  const shows = async (name) => {
    try {
      await aws(`[data-aws-page="${name}"]`).waitFor({ timeout: 20_000 })
      return true
    } catch {
      const at = await page
        .locator('[data-devices-page="add-aws"]')
        .getAttribute("data-aws-page")
        .catch(() => "no AWS page")
      say(`the window never showed ${name}: it shows ${at}`)
      return false
    }
  }
  try {
    await openDevices(page)
    await page.locator(css.devicesAddAction).click()
    await page.locator('[data-devices-add="cloud"]').click()
    await page.locator('[data-devices-add-cloud="aws"]').click()
    if (!(await shows("profiles"))) return
    await page.locator(`[data-aws-profile="${AWS_PROFILE}"]`).click()
    await page.locator('[data-aws-action="continue"]').click()
    if (!(await shows("create"))) return
    if ((await page.locator('[data-aws-field="hosted-zone"]').count()) !== 0)
      say("the form still asks for a Route 53 zone")
    await page.locator('[data-aws-field="gateway-address"]').fill(FORM.gatewayAddress)
    await page.locator('[data-aws-field="admin-email"]').fill(FORM.adminEmail)
    const before = (await account.state()).executions
    await page.locator('[data-aws-action="plan"]').click()
    if (!(await shows("review"))) return
    if ((await page.locator("[data-aws-part]").count()) === 0)
      say("the window shows no part of what will be made")
    if ((await account.state()).executions !== before)
      say("the window applied a change before it was approved")
    await page.locator('[data-aws-action="approve"]').click()
    if (!(await shows("working"))) return
    await cloud((state) => state.executions === before + 1, "the window's execution")
    if (!(await account.settle("done"))) say("the stand-in had nothing to finish")
    if (!(await shows("ready"))) return
    const zone = (await account.state()).stacks.find(
      (stack) => stack.status === "CREATE_COMPLETE",
    )?.parameters?.HostedZoneId
    if (zone !== AWS_ZONE.id)
      say(`the window's stack was not given the zone that holds the name: ${zone}`)
    const address = page.locator("[data-aws-address]")
    const named = await waitFor(
      async () => !(await address.innerText()).includes("Reading"),
      10_000,
    )
    if (!named) say("the ready page never named the gateway's address")
    const host = (await address.innerText()).trim()
    await page.locator('[data-aws-action="connect"]').click()
    const joining = page.locator('[data-devices-page="add-organization"]')
    await joining.waitFor({ timeout: 10_000 })
    const filled = await joining.locator("[data-organization-address]").inputValue()
    if (filled !== host)
      say(`Connect did not carry the address: ${JSON.stringify({ filled, host })}`)
  } finally {
    for (let back = 0; back < 4; back += 1) {
      if (await page.locator(css.devicesAddAction).isVisible()) break
      await page
        .locator(css.devicesBackAction)
        .click({ timeout: 2_000 })
        .catch(() => {})
    }
    try {
      const open = (await ask("read")).setup
      if (open) await ask("close", { setup: open.setup })
    } catch (error) {
      say(`the setup the window opened was not closed: ${error?.message ?? error}`)
    }
    await showTasks(page).catch((error) =>
      say(`the window did not go back to Tasks: ${error?.message ?? error}`),
    )
  }
}
