import { css } from "../lib/selectors.mjs"
import { existsSync, mkdirSync, mkdtempSync, realpathSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { log } from "../lib/cli.mjs"
import { openStressConversation } from "../lib/stress-conversation.mjs"
import { waitFor } from "../lib/gateway-stack.mjs"
import { choose, makeChannel } from "../lib/stress-shared.mjs"
import { awaitThread, talkInChannel } from "../lib/stress-shared/turns.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "channels",
  default: 1,
  what: "times channels are made from the sidebar's + (a refused folder, then one made for it; then a chosen folder), each talked to in a new session; the first then moves its new threads and main agent to Boat and back from its settings",
  shuffled: 620,
}

/**
 * channel: a channel is made from the sidebar's +, asked in the
 * transcript: named, a folder chosen in the host's picker that
 * agents may not work in (the root) refused at its question,
 * then one made for it; its model kept, notes typed, and a file
 * attached from the host's picker, then a file and a folder
 * dragged onto the window (the whole flow lit as the drop
 * target while dragged over, each listed once with its kind,
 * the hint on one line, the count as 4/5); Create opens a new
 * session's home in it, whose first message runs in the made
 * folder with the notes in the agent's system prompt (Claude).
 * A channel row that is not selected keeps its hover fill
 * while the pointer moves onto its settings beside it.
 * A second channel works in a folder chosen in the picker, and
 * its first message runs there; the gateway lists both, with
 * their folders, and each conversation in its own. When the
 * gateway reports Boat connected, the first then moves its new
 * threads and its main agent to Boat and back from its settings
 * dialog: new threads alone keep the main chat, a moved main
 * agent names a fresh one and the one talked to stays in the
 * channel. Without a connected Boat those Boat checks skip
 */
export default async function channelStep(run, step, failures) {
  const notes = `Answer as the stress channel s${run.knobs.seed}.`
  // In the run's own folder, removed with it: the rest check reads these
  // channels' conversations again at the end, and an agent cannot be built
  // in a folder that is gone.
  const attached = mkdtempSync(join(run.stack.scratch, "channel-"))
  const resource = join(attached, "brief.md")
  writeFileSync(resource, "# Brief\n")
  // Dragged onto the window: a file and a folder, as the host names them.
  writeFileSync(join(attached, "dropped.md"), "# Dropped\n")
  mkdirSync(join(attached, "dropped-kit"))
  const dropped = [
    { path: realpathSync(join(attached, "dropped.md")), kind: "file" },
    { path: realpathSync(join(attached, "dropped-kit")), kind: "folder" },
  ]
  const chosen = mkdtempSync(join(run.stack.scratch, "chosen-"))
  try {
    // Made in a folder of its own, after a folder agents may not use.
    const made = await makeChannel(run, failures, {
      name: `stress-made-r${step.index}-s${run.knobs.seed}`,
      refusedFolder: "/",
      notes,
      resource,
      dropped,
    })
    if (made) {
      if (!made.folderMade || !made.folder.includes(`/channels/${made.channelId}`))
        failures.push(
          `the channel made without a folder works in ${made.folder}, not one made for it`,
        )
      if (!existsSync(made.folder))
        failures.push(`the made folder ${made.folder} is not there`)
      const talked = await talkInChannel(
        run,
        step,
        made,
        failures,
        notes,
        dropped.map(({ path }) => path),
      )
      await run.exclusive(() => channelRowsKeepHover(run.page, failures))
      // A thread its agent makes naming where it runs stays in the
      // channel.
      const thread =
        talked && (await awaitThread(run, step, talked, failures, ` ${made.name}`))
      if (thread) {
        const { conversations } = await run.client.conversation.list({})
        const listed = conversations.find((each) => each.conversationId === thread)
        if (listed?.channelId !== made.channelId)
          failures.push(
            `a thread made in ${made.name} naming its place is in ${listed?.channelId ?? "no channel"}`,
          )
      }
      // Forked from its row, the fork stays in the channel. (That it runs
      // where its source runs, not where the channel moved, is held by
      // the gateway's fork tests.)
      if (talked) await forkInChannel(run, made, talked, failures)
    }
    // Made in a folder chosen in the host's picker.
    const there = await makeChannel(run, failures, {
      name: `stress-chosen-r${step.index}-s${run.knobs.seed}`,
      folder: chosen,
    })
    if (there) {
      if (there.folderMade || there.folder !== realpathSync(chosen))
        failures.push(
          `the channel made in ${chosen} works in ${there.folder} (made: ${there.folderMade})`,
        )
      await talkInChannel(run, step, there, failures)
    }
  } finally {
    // Back to the main conversation, in the default channel.
    await run.page
      .locator(`${css.sidebar} nav`)
      .getByText("Conversations", { exact: true })
      .first()
      .click({ timeout: 10_000 })
      .catch(() => {})
    await openStressConversation(run.page, run.main.id, run.main.title)
  }
}

/**
 * The pointer on a row's settings, beside its control, leaves the row its
 * hover fill: the frame owns hover, so moving onto the action does not drop
 * it. The fill at rest is read first; the hover fill is the one the control
 * moves to under the pointer. Each is read once it stops changing. Answers
 * whether there was a hover fill to compare.
 */
async function rowFillBesideItsSettings(page, row, name, failures) {
  const control = row.locator(":scope > [data-size]")
  const read = () =>
    control.evaluate((it) => ({
      fill: getComputedStyle(it).backgroundColor,
      hovered: Boolean(
        it.closest('[data-slot="sidebar-menu-item-row"]')?.matches(":hover"),
      ),
      animating: it
        .getAnimations()
        .some(
          (animation) =>
            ["running", "pending"].includes(animation.playState) &&
            animation.effect?.getComputedTiming().iterations !== Infinity,
        ),
    }))
  const settled = async () => {
    let last = null
    return (
      (await waitFor(async () => {
        const now = await read()
        if (now.animating) {
          last = null
          return null
        }
        const same = last !== null && now.fill === last.fill
        last = now
        return same ? now : null
      }, 5_000)) ??
      last ??
      (await read())
    )
  }
  await page.mouse.move(600, 400)
  const atRest = (await settled()).fill
  await control.hover({ timeout: 10_000 })
  // Waits past any transition delay for the fill to leave its rest.
  if (!(await waitFor(async () => (await read()).fill !== atRest, 2_000))) {
    // A selected row keeps one fill under the pointer and away from it, so
    // there is nothing to tell apart.
    log(
      `channel ${name} has the same fill at rest and pointed at, so its hover was not compared`,
    )
    return false
  }
  let onControl = await settled()
  // WebKit can drop :hover if a concurrent sidebar update shifts layout under
  // the stationary pointer; re-hover the control once before taking the baseline.
  if (!onControl.hovered || onControl.fill === atRest) {
    await control.hover({ timeout: 10_000 })
    await waitFor(async () => (await read()).fill !== atRest, 2_000)
    onControl = await settled()
  }
  await row.locator("[data-channel-settings-open]").hover({ timeout: 10_000 })
  const beside = await settled()
  if (beside.fill !== onControl.fill)
    failures.push(
      `channel ${name} pointed at its settings loses the row's hover fill: ${beside.fill}, not ${onControl.fill}`,
    )
  return true
}

/**
 * With two channels in the sidebar one is not selected, so its hover fill
 * differs from its rest and can be weighed beside its settings. The columns
 * layout's check: the tree draws channels as branches without these rows.
 */
async function channelRowsKeepHover(page, failures) {
  const rows = page
    .locator(`${css.sidebar} ${css.kitRowFrame}`)
    .filter({ has: page.locator("[data-channel-settings-open]") })
  const count = await rows.count()
  if (count < 2) {
    if (!(await page.locator(`${css.sidebar} [data-row="channel"]`).count()))
      failures.push(`the sidebar shows ${count} channel rows with settings, not 2`)
    return
  }
  let compared = false
  for (let index = 0; index < count && !compared; index++) {
    const row = rows.nth(index)
    const name = (await row.locator(":scope > [data-size]").textContent())?.trim() ?? ""
    compared = await rowFillBesideItsSettings(page, row, name, failures)
  }
  await page.mouse.move(600, 400)
  if (!compared)
    failures.push(`no channel row of ${count} has a hover fill apart from its rest fill`)
}

/** Forks `sourceId`, a conversation in channel `made`, from its row's More
 * menu, and checks the fork is listed in that channel. */
async function forkInChannel(run, made, sourceId, failures) {
  const listed = new Set(
    (await run.client.conversation.list({})).conversations.map(
      (each) => each.conversationId,
    ),
  )
  await choose(run.page, sourceId, "Fork")
  const fork = await waitFor(async () => {
    const { conversations } = await run.client.conversation.list({})
    return conversations.find((each) => !listed.has(each.conversationId))
  }, 15_000)
  if (!fork) {
    failures.push(`the gateway never listed a fork of a chat in ${made.name}`)
    return
  }
  run.checked.push(fork.conversationId)
  if (fork.channelId !== made.channelId)
    failures.push(
      `a fork of a chat in ${made.name} is in ${fork.channelId ?? "no channel"}`,
    )
}
