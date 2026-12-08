import { STRESS } from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import {
  boxCredential,
  boxEvents,
  boxGatewayRunning,
  boxRuntime,
  boxVms,
  endBoxTunnel,
  loseNextCreate,
  publishBoxes,
  publishedAddress,
  quickStops,
  seedBoxConfig,
  slowStops,
  stopPublishing,
} from "../lib/cloud-box-host.mjs"
import { css, harmlessConsole } from "../lib/selectors.mjs"
import { join } from "node:path"
import { randomUUID } from "node:crypto"
import { readFileSync } from "node:fs"
import { setTimeout as sleep } from "node:timers/promises"
import { waitFor } from "../lib/gateway-stack.mjs"
import {
  backToMain,
  closeSettings,
  explain,
  fold,
  openGateways,
  prompt,
  settled,
} from "../lib/stress-shared.mjs"
import {
  connectBox,
  stackConfigPath,
  switchPlace,
} from "../lib/stress-shared/desktop.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "cloudBoxes",
  default: 1,
  what: "Cloud Boxes made by picking Cloud box for a project, on a stand-in cloud on this machine: the first answer lost and the same box asked for again, the box's own gateway connected over its app tunnel, Sleep refused while a terminal runs there, Sleep once idle, Wake at the tunnel's new address, the box found again by itself when its tunnel dies, the cloud's own address kept across a sleep and a wake, and Delete VM once the project is back on this Mac",
  shuffled: 580,
}

/**
 * A Cloud Box made the one way a person makes one, by picking Cloud box
 * for a project (project-place.md), then slept, woken and deleted from
 * Settings › Gateways (#1427), on the stand-in cloud this machine runs
 * (`cloud-box-host.mjs`). The stand-in loses the first create's answer
 * after making the VM: the window asks for the person's box again, and the
 * one VM is enrolled. The box's
 * own gateway, started by the real bootstrap helper, is then connected over
 * its app tunnel with the desktop credential the box made. Sleep is refused
 * while a terminal runs on the box, whoever opened it, and taken once it
 * has ended; Wake starts the box's gateway again at the tunnel's new
 * address. When the tunnel then dies under the running box, the window
 * finds the box at its next address by itself, with nothing pressed.
 * Once the cloud serves each box's gateway at an address of its own (as
 * Boat's hosted ports do), a wake moves the box there, and the next
 * sleep and wake keep it there. With the project back on this Mac,
 * Delete VM removes the VM and its row.
 */
export default async function cloudboxStep(run, step, failures) {
  const root = run.stack.cloudBoxHost
  if (!root) {
    failures.push("the stack was started without the stand-in cloud")
    return
  }
  // The box keeps conversations and serves terminals as the check's own
  // gateway does.
  const config = JSON.parse(readFileSync(stackConfigPath(run), "utf8"))
  seedBoxConfig(root, config.agents)
  const page = run.page
  const box = () => page.locator("[data-cloud-box]")
  const status = () =>
    box()
      .getAttribute("data-gateway-status")
      .catch(() => null)
  const detail = async () =>
    (await box()
      .textContent()
      .catch(() => "")) ?? ""
  const settingsText = async () =>
    fold(
      await page
        .locator(css.settings)
        .innerText()
        .catch(() => ""),
    )
  const address = async () =>
    /ws:\/\/127\.0\.0\.1:\d+/.exec(
      (await box()
        .getAttribute("data-gateway-url")
        .catch(() => "")) ?? "",
    )?.[0] ?? null
  const action = (name) => box().getByRole("button", { name, exact: true })
  const shot = (name) =>
    run.evidence
      ? page
          .screenshot({ path: join(run.evidence, `cloudbox-${name}.png`) })
          .catch(() => {})
      : undefined
  let client = null
  let terminal = null
  let made
  try {
    made = await run.client.wire.request("channel.create", {
      requestId: `stress-cloudbox-${run.knobs.seed}-${step.index}`,
      name: `Box r${step.index}`,
      agent: run.stack.agent,
      model: run.stack.profile.model,
      coordinator: false,
    })
  } catch (error) {
    failures.push(`channel.create was refused: ${explain(error)}`)
    return
  }
  const project = { id: made.channel.channelId, name: made.channel.name }
  // A chat in it, done before the switch: the window lists a project
  // another client made once something happens in it.
  const before = randomUUID()
  run.checked.push(before)
  await run.client.conversation.create({
    conversationId: before,
    agent: run.stack.agent,
    channelId: project.id,
  })
  const said = prompt(run, STRESS.reply, step, " before the box")
  await run.client.conversation.submit(run.client.conversation.prepare(before, said))
  await settled(run, before, new Set(), said, "completed", failures)
  if (failures.length) return
  if ((await run.client.vault.status()).state === "locked") await run.stack.vault.unlock()
  // While the box is put to sleep or deleted, the window's own socket to
  // it drops and is tried again until the row stops asking: refusals at
  // that one address, during that one action, are what stopping a gateway
  // looks like. Taken back once the step ends, so a window still dialing a
  // deleted box afterwards fails the console check.
  const expectedRefusals = []
  const expectRefusals = (url) => {
    const entry = {
      text: new RegExp(
        `^WebSocket connection to '${url.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")}/session' failed: .*net::ERR_CONNECTION_REFUSED$`,
      ),
      url: /.*/,
    }
    harmlessConsole.push(entry)
    expectedRefusals.push(entry)
  }
  try {
    await run.exclusive(async () => {
      await openGateways(page)
      if ((await box().count()) !== 0) {
        failures.push("a Cloud Box row was there before one was made")
        return
      }
      // Nothing on the page makes a box: a project's Where it runs does.
      if ((await page.getByRole("button", { name: /Create Cloud Box/ }).count()) > 0)
        failures.push("Settings › Gateways still offers to create a Cloud Box")
      await closeSettings(page)
      loseNextCreate(root)
      await switchPlace(run, project, "cloud", failures)
      if (failures.length) return
      await openGateways(page)
      if (!(await waitFor(async () => (await status()) === "connected", 120_000))) {
        failures.push(
          `the new Cloud Box is ${await status()}: ${await detail()} (${boxEvents(root).join("; ")})`,
        )
        return
      }
      await shot("connected")
    })
    if (failures.length) return
    const vms = boxVms(root)
    const vm = vms[0]
    const events = boxEvents(root)
    if (vms.length !== 1)
      failures.push(`the stand-in cloud holds ${vms.length} VMs: ${vms.join(", ")}`)
    if (
      events[0] !== `create ${vm} lost` ||
      !events.includes(`create ${vm}`) ||
      events.filter((line) => line.startsWith("create ")).length !== 2
    )
      failures.push(
        `a lost create was not asked for again as the same box: ${events.join("; ")}`,
      )
    const installed = boxRuntime(root, vm)
    if (!installed?.startsWith("versions/0.0.0-stress-"))
      failures.push(`the box runs no release it installed itself: ${installed}`)
    const first = await address()
    if (!first) {
      failures.push(`the row names no box address: ${await detail()}`)
      return
    }
    // The box's own gateway, reached the way the window reaches it.
    client = await connectBox(first, boxCredential(root, vm))
    terminal = await client.terminals.open({
      requestId: `cloudbox-${randomUUID()}`,
      cols: 80,
      rows: 24,
    })
    await run.exclusive(async () => {
      await openGateways(page)
      // Busy: a terminal runs on the box, opened by another session.
      await action("Sleep").click()
      const refused = await waitFor(
        async () =>
          (await settingsText()).includes(
            "Still at work: a chat, command or terminal runs here.",
          ),
        15_000,
      )
      await sleep(1_000)
      if (boxEvents(root).some((line) => line === `stop ${vm}`))
        failures.push("Sleep stopped the box while a terminal ran there")
      if ((await status()) !== "connected" || !boxGatewayRunning(root, vm))
        failures.push(`a refused Sleep left the box ${await status()}`)
      if (!refused)
        failures.push(
          `the refused Sleep did not say why: ${(await settingsText()).slice(0, 600)}`,
        )
      await shot("busy")
    })
    if (failures.length) return
    await client.terminals.close(terminal.terminalId)
    terminal = null
    await Promise.resolve(client.close()).catch(() => {})
    client = null
    await run.exclusive(async () => {
      await openGateways(page)
      expectRefusals(first)
      await action("Sleep").click()
      const slept = await waitFor(
        async () =>
          (await status()) === "disconnected" &&
          boxEvents(root).includes(`stop ${vm}`) &&
          !boxGatewayRunning(root, vm),
        60_000,
      )
      if (!slept)
        failures.push(
          `an idle box did not sleep: ${await status()}, ${boxEvents(root).join("; ")}`,
        )
      await shot("sleeping")
      if (!slept) return
      await action("Wake").click()
      const woke = await waitFor(
        async () => (await status()) === "connected" && boxGatewayRunning(root, vm),
        120_000,
      )
      const second = await address()
      if (!woke)
        failures.push(`the box did not wake: ${await status()}: ${await detail()}`)
      else if (!second || second === first)
        failures.push(`the woken box kept its old address ${first} (now ${second})`)
      await shot("woken")
      if (!woke || !second) return
      // The tunnel dies under the running box: its address is gone, and
      // the window asks where the box runs now without anyone pressing
      // anything.
      expectRefusals(second)
      if (!endBoxTunnel(root, vm)) {
        failures.push("the box's app tunnel was not running to end")
        return
      }
      let third = null
      const found = await waitFor(
        async () =>
          (await status()) === "connected" &&
          (third = await address()) !== null &&
          third !== second,
        120_000,
      )
      if (!found) {
        failures.push(
          `the window did not find the box after its tunnel moved: ${await status()}, at ${await address()} (was ${second}): ${await detail()}`,
        )
        return
      }
      await shot("found")
      // The cloud now serves each box's gateway at an address of its own.
      // The next wake moves the box there, and it stays there.
      publishBoxes(root)
      const stable = publishedAddress(root, vm)
      expectRefusals(third)
      for (const round of [1, 2]) {
        await action("Sleep").click()
        const asleep = await waitFor(
          async () => (await status()) === "disconnected" && !boxGatewayRunning(root, vm),
          60_000,
        )
        if (!asleep) {
          failures.push(`round ${round}: the box did not sleep: ${await status()}`)
          return
        }
        await action("Wake").click()
        const back = await waitFor(
          async () => (await status()) === "connected" && (await address()) === stable,
          120_000,
        )
        if (!back) {
          failures.push(
            `round ${round}: the woken box is ${await status()} at ${await address()}, not at the cloud's address ${stable}: ${await detail()}`,
          )
          return
        }
        if (round === 1) expectRefusals(stable)
      }
      if (boxEvents(root).filter((line) => line === `publish ${vm}`).length < 2)
        failures.push(
          `the cloud was not asked for the box's address on each wake: ${boxEvents(root).join("; ")}`,
        )
      await shot("stable")
      // A stop the cloud takes seconds to apply, and a wake asked for while
      // it is under way (cloud-box-sleep.md): the wake waits until the VM
      // reads at rest, so the earlier stop never lands on the woken box.
      const listed = await run.client.wire.request("cloud.boxes.list", {})
      const boxId = listed.boxes?.[0]?.boxId
      if (!boxId) {
        failures.push(`cloud.boxes.list named no box: ${JSON.stringify(listed)}`)
        return
      }
      slowStops(root)
      try {
        const asleep = run.client.wire.request("cloud.boxes.sleep", { boxId })
        if (
          !(await waitFor(
            async () => boxEvents(root).includes(`stop ${vm} asked`),
            60_000,
          ))
        ) {
          failures.push(
            `the slow stop was never asked for: ${boxEvents(root).join("; ")}`,
          )
          return
        }
        const woken = run.client.wire.request("cloud.boxes.wake", { boxId })
        const [slept, woke] = await Promise.allSettled([asleep, woken])
        if (slept.status !== "fulfilled")
          failures.push(`the slow sleep was refused: ${explain(slept.reason)}`)
        if (woke.status !== "fulfilled")
          failures.push(
            `the wake during a slow stop was refused: ${explain(woke.reason)}`,
          )
      } finally {
        quickStops(root)
      }
      const raced = boxEvents(root)
      const applied = raced.lastIndexOf(`stop ${vm}`)
      const reconnected = raced.lastIndexOf(`connect ${vm}`)
      if (applied < 0 || reconnected < applied)
        failures.push(
          `the wake did not wait for the stop to take effect: ${raced.join("; ")}`,
        )
      // Past the time the slow stop takes: the woken box still runs.
      await sleep(6_000)
      if (!boxGatewayRunning(root, vm))
        failures.push("the earlier stop landed on the woken box")
      if (
        !(await waitFor(
          async () => (await status()) === "connected" && (await address()) === stable,
          120_000,
        ))
      )
        failures.push(
          `after the slow stop and wake the box is ${await status()} at ${await address()}: ${await detail()}`,
        )
      await shot("slow-stop-woken")
      // The project goes back to this Mac first: a box a project starts on
      // is not deleted.
      await closeSettings(page)
      await switchPlace(run, project, "here", failures)
      if (failures.length) return
      await openGateways(page)
      await action("Delete VM").click()
      const deleted = await waitFor(
        async () =>
          (await box().count()) === 0 &&
          boxVms(root).length === 0 &&
          boxEvents(root).includes(`remove ${vm}`),
        60_000,
      )
      if (!deleted)
        failures.push(
          `Delete VM left ${await box().count()} rows and VMs ${boxVms(root).join(", ")}: ${(await settingsText()).slice(0, 600)} (${boxEvents(root).join("; ")})`,
        )
      if (boxGatewayRunning(root, vm))
        failures.push("the deleted box's gateway still runs")
      await closeSettings(page)
    })
  } finally {
    // A later step (or a rerun on the same stack) starts from a cloud without hosting.
    stopPublishing(root)
    if (terminal) await client?.terminals.close(terminal.terminalId).catch(() => {})
    await Promise.resolve(client?.close()).catch(() => {})
    for (const entry of expectedRefusals)
      harmlessConsole.splice(harmlessConsole.indexOf(entry), 1)
    await run.client.boat.disconnect().catch(() => {})
    if (await page.locator(css.settings).count())
      await closeSettings(page).catch(() => {})
    await run.exclusive(() => backToMain(run))
  }
}
