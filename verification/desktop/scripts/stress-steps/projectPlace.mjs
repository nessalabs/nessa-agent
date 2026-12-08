import { STRESS } from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { boxCredential, boxVms, seedBoxConfig } from "../lib/cloud-box-host.mjs"
import { composerControls, css, harmlessConsole, keys } from "../lib/selectors.mjs"
import { createHash, randomUUID } from "node:crypto"
import { dirname, join } from "node:path"
import { existsSync, mkdirSync, readFileSync, symlinkSync, writeFileSync } from "node:fs"
import { selectedStressConversation } from "../lib/stress-conversation.mjs"
import { setTimeout as sleep } from "node:timers/promises"
import { waitFor } from "../lib/gateway-stack.mjs"
import {
  backToMain,
  closeSettings,
  explain,
  fold,
  openGateways,
  prompt,
  untilTurn,
} from "../lib/stress-shared.mjs"
import {
  connectBox,
  stackConfigPath,
  switchPlace,
} from "../lib/stress-shared/desktop.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "projectPlaces",
  default: 1,
  what: "projects switched to the cloud while one of their sessions works: the dialog says it works on this Mac and stays there, Switch signs in to Boat and finds or makes the person's box on its own, the working session stays on this Mac, a new chat in the project runs on the box, Delete VM is refused while the project starts there, and switching back asks nothing",
  shuffled: 590,
}

/**
 * Where a project runs, switched while one of its sessions works
 * (project-place.md). A project of its own has a session held working on
 * this Mac. Ticking Cloud box asks first, saying that one session works on
 * this Mac and stays there; Switch then signs in to Boat through Boat's
 * page (no box to make, no address to type), finds or makes the person's
 * box on the stand-in cloud, and makes the project's twin there. The held
 * session is still working on this Mac afterwards, and a new chat started
 * in the project from the window runs on the box, in the twin, which carries
 * the project's notes. Delete VM
 * is refused while the project starts there. Back to this Mac asks
 * nothing, since nothing works on the box, and the gateway's place says
 * the Mac again; the box can then be deleted.
 */
export default async function projectPlaceStep(run, step, failures) {
  const root = run.stack.cloudBoxHost
  if (!root || !run.stack.boat) {
    failures.push("the stack was started without the stand-in cloud or the fake Boat")
    return
  }
  const config = JSON.parse(readFileSync(stackConfigPath(run), "utf8"))
  seedBoxConfig(root, config.agents)
  const page = run.page
  const shot = (name) =>
    run.evidence
      ? page
          .screenshot({ path: join(run.evidence, `project-place-${name}.png`) })
          .catch(() => {})
      : undefined
  let made
  try {
    made = await run.client.wire.request("channel.create", {
      requestId: `stress-place-${run.knobs.seed}-${step.index}`,
      name: `Place r${step.index}`,
      agent: run.stack.agent,
      model: run.stack.profile.model,
      notes: `Notes for place r${step.index}.`,
    })
  } catch (error) {
    failures.push(`channel.create was refused: ${explain(error)}`)
    return
  }
  const project = { id: made.channel.channelId, name: made.channel.name }
  const coordinator = made.channel.coordinatorConversationId
  if (!coordinator) {
    failures.push("the project was made without its coordinator chat")
    return
  }
  const projectFiles = {
    "README.md": `Project r${step.index}\n`,
    "src/deep/data.bin": createHash("sha256")
      .update(`place r${step.index}`)
      .digest("hex")
      .repeat(4_000),
  }
  for (const [name, body] of Object.entries(projectFiles)) {
    mkdirSync(dirname(join(made.channel.folder, name)), { recursive: true })
    writeFileSync(join(made.channel.folder, name), body)
  }
  symlinkSync("/etc/hosts", join(made.channel.folder, "outside"))
  // A session of the project, held working on this Mac.
  const working = randomUUID()
  run.checked.push(working)
  await run.client.conversation.create({
    conversationId: working,
    agent: run.stack.agent,
    channelId: project.id,
  })
  const held = prompt(run, STRESS.wait, step, " place")
  await run.client.conversation.submit(run.client.conversation.prepare(working, held))
  const running = await untilTurn(
    run,
    working,
    { text: held },
    (turn) => turn.status === "running",
  )
  if (running.turn?.status !== "running") {
    failures.push("the held session never started working")
    return
  }
  if ((await run.client.vault.status()).state === "locked") await run.stack.vault.unlock()
  const expectedRefusals = []
  let client = null
  let vm = null
  const box = () => page.locator("[data-cloud-box]")
  const drafted = prompt(run, STRESS.reply, step, " drafted before")
  try {
    await run.exclusive(async () => {
      await page
        .locator(`${css.sidebar} nav`)
        .getByText(project.name, { exact: true })
        .first()
        .click({ timeout: 10_000 })
      await page.keyboard.press(keys.newSession)
      const home = page.locator(`${css.focusedPane} ${css.paneHome}`)
      await home.locator(css.field).waitFor({ timeout: 15_000 })
      await home.locator(css.field).fill(drafted)
    })
    await run.exclusive(async () => {
      await switchPlace(run, project, "cloud", failures, {
        working:
          /^Switch to your cloud box\? 1 session is working on .+, and it stays there\. New sessions will start on your cloud box\./,
        shot,
      })
    })
    if (failures.length) return
    const place = await placeOnGateway(run, project.id)
    vm = boxVms(root)[0] ?? null
    if (!place?.homeBox || `box-${place.homeBox}` !== vm || place.twins?.length !== 1)
      failures.push(
        `the gateway keeps the project's place as ${JSON.stringify(place)} with VMs ${boxVms(root).join(", ")}`,
      )
    if (boxVms(root).length !== 1)
      failures.push(`the stand-in cloud holds ${boxVms(root).length} VMs`)
    if (failures.length) return
    // The held session still works on this Mac.
    const still = await untilTurn(run, working, { text: held }, () => true, 5)
    if (still.turn?.status !== "running")
      failures.push(
        `the session working on this Mac is ${still.turn?.status} after the switch`,
      )
    const text = drafted
    let boxChat = null
    await run.exclusive(async () => {
      const home = page.locator(`${css.focusedPane} ${css.paneHome}`)
      const field = home.locator(css.field)
      const kept = await waitFor(
        async () => (await field.inputValue().catch(() => null)) === drafted,
        15_000,
      )
      if (!kept) {
        failures.push(
          `the draft opened before the switch holds ${JSON.stringify(await field.inputValue().catch(() => null))}`,
        )
        return
      }
      await home.getByRole(...composerControls.send).click({ timeout: 10_000 })
      boxChat = await waitFor(() => selectedStressConversation(page, text), 120_000)
      await shot("box-chat")
    })
    if (failures.length) return
    if (!boxChat) {
      failures.push("the draft sent after the switch was never listed")
      return
    }
    const raw = boxChat.startsWith("gw:")
      ? decodeURIComponent(boxChat.split(":").at(-1))
      : null
    if (!raw) {
      failures.push(`the new chat ${boxChat} is on this Mac, not the box`)
      return
    }
    let address = null
    await run.exclusive(async () => {
      await openGateways(page)
      address =
        /ws:\/\/127\.0\.0\.1:\d+/.exec(
          (await box()
            .getAttribute("data-gateway-url")
            .catch(() => "")) ?? "",
        )?.[0] ?? null
      // While the project starts on the box, the box is not deleted.
      await box().getByRole("button", { name: "Delete VM", exact: true }).click()
      const refused = await waitFor(
        async () =>
          fold(await page.locator(css.settings).innerText()).includes(
            "A project starts its new sessions here.",
          ),
        15_000,
      )
      if (!refused || boxVms(root).length !== 1)
        failures.push("Delete VM was not refused while a project starts on the box")
      await shot("delete-refused")
      await closeSettings(page)
    })
    if (!address) {
      failures.push("the box row names no address")
      return
    }
    client = await connectBox(address, boxCredential(root, vm))
    const end = Date.now() + 60_000
    let onBox = null
    while (Date.now() < end) {
      const view = await client.conversation.read(raw).catch(() => null)
      onBox = view?.messages.find((each) => each.userText === text) ?? null
      if (onBox?.status === "completed") break
      await sleep(500)
    }
    if (onBox?.status !== "completed")
      failures.push(`the chat on the box is ${onBox?.status ?? "not there"}`)
    const { conversations } = await client.conversation.list({})
    const listed = conversations.find((each) => each.conversationId === raw)
    const twin = (await placeOnGateway(run, project.id))?.twins?.[0]?.channel
    if (!listed || listed.channelId !== twin)
      failures.push(
        `the box lists the chat in ${listed?.channelId ?? "no channel"}, not the twin ${twin}`,
      )
    // The twin is told the project's notes, as a session on this Mac is.
    const twinChannel = (await client.channels.list()).channels.find(
      (each) => each.channelId === twin,
    )
    if (twinChannel?.notes !== `Notes for place r${step.index}.`)
      failures.push(
        `the twin on the box has notes ${JSON.stringify(twinChannel?.notes)}, not the project's`,
      )
    if (twinChannel) {
      for (const [name, body] of Object.entries(projectFiles)) {
        const copied = join(twinChannel.folder, name)
        const held = existsSync(copied) ? readFileSync(copied, "utf8") : null
        if (held !== body)
          failures.push(
            `the twin's folder holds ${name} as ${held === null ? "nothing" : `${held.length} other bytes`}`,
          )
      }
      if (existsSync(join(twinChannel.folder, "outside")))
        failures.push("the copy carried the project's link to the box")
    }
    const coordinatorText = prompt(run, STRESS.reply, step, " coordinator")
    let shownCoordinator = null
    await run.exclusive(async () => {
      await page
        .locator(`${css.sidebar} nav`)
        .getByText(project.name, { exact: true })
        .first()
        .click({ timeout: 10_000 })
      const start = page.locator(
        '[data-list-group="coordinator"] [data-coordinator-start]',
      )
      await start
        .first()
        .waitFor({ timeout: 15_000 })
        .catch(() => {})
      shownCoordinator = await start
        .first()
        .getAttribute("data-coordinator-start")
        .catch(() => null)
      if (shownCoordinator === null) return
      await start.first().click({ timeout: 10_000 })
      const home = page.locator(`${css.focusedPane}`)
      await home.locator("textarea").first().fill(coordinatorText)
      await home
        .getByRole(...composerControls.send)
        .first()
        .click({ timeout: 10_000 })
      await shot("coordinator-on-box")
    })
    const coordinatorRaw = shownCoordinator?.startsWith("gw:")
      ? decodeURIComponent(shownCoordinator.split(":").at(-1))
      : null
    if (coordinatorRaw !== coordinator) {
      failures.push(
        `the project's coordinator chat is offered as ${shownCoordinator}, not ${coordinator} on the box`,
      )
      return
    }
    const coordinatorEnd = Date.now() + 60_000
    let coordinated = null
    while (Date.now() < coordinatorEnd) {
      const view = await client.conversation.read(coordinator).catch(() => null)
      coordinated =
        view?.messages.find((each) => each.userText === coordinatorText) ?? null
      if (coordinated?.status === "completed") break
      await sleep(500)
    }
    if (coordinated?.status !== "completed")
      failures.push(
        `the coordinator chat on the box is ${coordinated?.status ?? "not there"}`,
      )
    const coordinatorListed = (await client.conversation.list({})).conversations.find(
      (each) => each.conversationId === coordinator,
    )
    if (coordinatorListed?.channelId !== twin)
      failures.push(
        `the box lists the coordinator chat in ${coordinatorListed?.channelId ?? "no channel"}, not the twin ${twin}`,
      )
    if (failures.length) return
    // Back to this Mac: nothing works on the box, so nothing is asked.
    await run.exclusive(async () => {
      await switchPlace(run, project, "here", failures, { shot })
    })
    const back = await placeOnGateway(run, project.id)
    if (back?.homeBox !== null || back?.twins?.length !== 1)
      failures.push(`after switching back the gateway keeps ${JSON.stringify(back)}`)
  } finally {
    try {
      const { executionTargets } = await import("@nessa/client")
      const [target] = executionTargets(await run.client.conversation.read(working))
      if (target) await run.client.conversation.stop(target)
    } catch (error) {
      if (failures.length === 0)
        failures.push(`the held session could not be stopped: ${explain(error)}`)
    }
    await Promise.resolve(client?.close()).catch(() => {})
    // The box goes, so a later step starts from a person without one.
    if (vm && boxVms(root).length > 0)
      await run.exclusive(async () => {
        await openGateways(page)
        const url = /ws:\/\/127\.0\.0\.1:\d+/.exec(
          (await box()
            .getAttribute("data-gateway-url")
            .catch(() => "")) ?? "",
        )?.[0]
        if (url) {
          const entry = {
            text: new RegExp(
              `^WebSocket connection to '${url.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")}/session' failed: .*net::ERR_CONNECTION_REFUSED$`,
            ),
            url: /.*/,
          }
          harmlessConsole.push(entry)
          expectedRefusals.push(entry)
        }
        await box().getByRole("button", { name: "Delete VM", exact: true }).click()
        const gone = await waitFor(
          async () => (await box().count()) === 0 && boxVms(root).length === 0,
          60_000,
        )
        if (!gone && failures.length === 0)
          failures.push(
            `Delete VM after switching back left VMs ${boxVms(root).join(", ")}: ${fold(await page.locator(css.settings).innerText()).slice(0, 400)}`,
          )
        await closeSettings(page)
      })
    for (const entry of expectedRefusals)
      harmlessConsole.splice(harmlessConsole.indexOf(entry), 1)
    await run.client.boat.disconnect().catch(() => {})
    await run.exclusive(() => backToMain(run))
  }
}

/** A project's place as its gateway keeps it (`channel.list`). */
async function placeOnGateway(run, channelId) {
  const { channels } = await run.client.wire.request("channel.list", {})
  return channels.find((each) => each.channelId === channelId)?.place ?? null
}
