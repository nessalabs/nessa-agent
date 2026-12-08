import { SAYS, STRESS } from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { css } from "../lib/selectors.mjs"
import { existsSync, readFileSync, readdirSync } from "node:fs"
import { join } from "node:path"
import { randomUUID } from "node:crypto"
import { waitFor } from "../lib/gateway-stack.mjs"
import { INSTANCE, prompt, send, settled } from "../lib/stress-shared.mjs"
import { sidebarParks } from "../lib/stress-shared/desktop.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "controls",
  default: 1,
  what: "turns where an agent changes the window with its tools: another conversation opened beside, the sidebar and right panel closed and opened, the Agents overview and back, a missing panel tab refused, a pane focused, then closed, and closed again refused; each change on record in the window-control audit",
  shuffled: 270,
}

export default async function controlStep(run, step, failures) {
  run.controlPane = undefined
  // A second conversation, for the agent in the main one to open beside it.
  const other = randomUUID()
  const first = prompt(run, STRESS.reply, step, " controlled")
  await run.client.conversation.create({
    conversationId: other,
    agent: run.stack.agent,
  })
  run.checked.push(other)
  await run.client.conversation.submit(run.client.conversation.prepare(other, first))
  await settled(run, other, new Set(), first, "completed", failures)
  if (failures.length) return
  const panes = () => run.page.locator(css.pane).count()
  const hidden = (selector) =>
    run.page.evaluate(
      (selector) => document.querySelector(selector)?.getAttribute("aria-hidden"),
      selector,
    )
  // Each change is the main conversation's agent calling the tool: the
  // window showing it carries it out by its own rules and says what came
  // of it once it shows it, so the tool's answer is already on screen.
  const asked = (phrase, args, extra, options) =>
    windowControl(run, phrase, args, step, extra, failures, options)

  // Folding the sidebar makes room for a pane beside, as ⌘B does.
  let said = await asked(STRESS.arrangeWindow, { sidebar: "closed" }, " fold")
  if (said?.window?.windows?.[0]?.sidebar !== "closed")
    failures.push(`arrange_window said ${JSON.stringify(said)}`)
  if (!(await waitFor(async () => (await hidden(css.sidebar)) === "true", 5_000)))
    failures.push("arrange_window left the sidebar shown")
  said = await asked(STRESS.openThread, { threadId: other, where: "beside" }, " open")
  // The publication the answer waited for comes from the store; the panes
  // are painted after it.
  const shows = (count) => waitFor(async () => (await panes()) === count, 5_000)
  if (said?.changed !== true || !(await shows(2)))
    failures.push(
      `open_thread beside said ${JSON.stringify(said)} with ${await panes()} panes on screen`,
    )
  if (failures.length) return
  said = await asked(STRESS.arrangeWindow, { panel: "open" }, " panel")
  if (said?.changed !== true)
    failures.push(`opening the panel said ${JSON.stringify(said)}`)
  if (!(await waitFor(async () => (await hidden(css.panel)) !== "true", 5_000)))
    failures.push("arrange_window left the right panel hidden")
  // Asked again, nothing changes, and the agent is told so.
  said = await asked(STRESS.arrangeWindow, { sidebar: "closed" }, " again")
  if (said?.changed !== false)
    failures.push(`a repeated arrange said ${JSON.stringify(said)}`)
  said = await asked(
    STRESS.arrangeWindow,
    { sidebar: "open", panel: "closed" },
    " unfold",
  )
  if (said?.changed !== true)
    failures.push(`arrange_window back said ${JSON.stringify(said)}`)
  await sidebarParks(run.page, failures, true)
  if (!(await waitFor(async () => (await hidden(css.panel)) === "true", 5_000)))
    failures.push("arrange_window left the right panel shown")
  if (failures.length) return
  // The Agents overview over the panes, then the panes again.
  await asked(STRESS.arrangeWindow, { view: "agents" }, " overview")
  if (
    !(await waitFor(
      async () => (await run.page.locator(css.overview).count()) === 1,
      5_000,
    ))
  )
    failures.push("arrange_window did not show the Agents overview")
  // The overview covers every composer, so this one turn is sent the way
  // another of the person's devices would send it: on the client.
  await asked(STRESS.arrangeWindow, { view: "panes" }, " panes", { covered: true })
  if (!(await shows(2)))
    failures.push(`back on the panes, ${await panes()} are on screen`)
  // A tab the focused chat's panel does not hold is refused, not guessed.
  said = await asked(
    STRESS.showPanelTab,
    { plugin: "stress", id: "no-such-tab" },
    " missing",
  )
  if (said?.error !== "tab_not_found")
    failures.push(`show_panel_tab of a missing tab said ${JSON.stringify(said)}`)
  said = await asked(STRESS.focusPane, { threadId: run.main.id }, " focus")
  const focused = said?.window?.windows?.[0]?.panes?.find((pane) => pane.focused)
  if (focused?.threadId !== run.main.id)
    failures.push(`focus_pane said ${JSON.stringify(said)}`)
  if (failures.length) return
  // Closing takes the other conversation's pane away; a second close finds
  // it no longer on screen.
  said = await asked(STRESS.closePane, { threadId: other }, " close")
  if (said?.changed !== true || !(await shows(1)))
    failures.push(`close_pane said ${JSON.stringify(said)} with ${await panes()} panes`)
  said = await asked(STRESS.closePane, { threadId: other }, " gone")
  if (said?.error !== "not_on_screen")
    failures.push(`closing a pane not on screen said ${JSON.stringify(said)}`)
  // Every change is on record: asked, then what came of it.
  const namespace = join(run.stack.gateway.directory, "ci", "instances", INSTANCE)
  const audit = join(namespace, "conversations", "audit", "window-control")
  const records = existsSync(audit)
    ? readdirSync(audit).map((name) =>
        JSON.parse(readFileSync(join(audit, name), "utf8")),
      )
    : []
  const closes = records.filter(
    (record) =>
      record.action?.kind === "close_pane" && record.action.conversationId === other,
  )
  const outcomes = closes.filter((record) => record.phase === "outcome")
  if (
    closes.filter((record) => record.phase === "requested").length < 1 ||
    !outcomes.some((record) => record.outcome?.outcome === "applied") ||
    !outcomes.some((record) => record.outcome?.code === "not_on_screen") ||
    closes.some((record) => record.severity !== "destructive")
  )
    failures.push(`the window-control audit holds ${JSON.stringify(closes)}`)
}

/**
 * Asks `conversationId`'s agent what the window shows, until what it says
 * meets `holds`, asked in the focused pane's composer. The window tells the
 * gateway what it shows on its own request, so the turn can start a moment
 * before the gateway has the change. Resolves with the answer that met
 * `holds`, else `null`; the window shows each answer.
 */
/**
 * The main conversation's agent calls a window tool (`phrase` names which)
 * with `args`, asked in its own pane's composer (on the client only when
 * `covered`, as nothing in the window can be typed in); what the tool
 * answered, its error included, or null.
 */
async function windowControl(run, phrase, args, step, extra, failures, options = {}) {
  const text = prompt(run, phrase, step, `${extra} args:${JSON.stringify(args)} :args`)
  // Typed into the main conversation's own pane, which a change may have
  // left unfocused: the pane the last answer said was its own (`you.pane`,
  // counted in reading order, as the panes are laid out), else the focused one.
  const panes = run.page.locator(css.pane)
  const own = run.controlPane
  const where = (
    own && own <= (await panes.count())
      ? panes.nth(own - 1)
      : run.page.locator(css.focusedPane)
  ).locator(css.conversationDock)
  let seen = new Set()
  if (options.covered)
    await run.client.conversation.submit(
      run.client.conversation.prepare(run.main.id, text),
    )
  else seen = await send(run, run.main.id, text, failures, undefined, where)
  const { turn } = await settled(run, run.main.id, seen, text, "completed", failures)
  if (!turn) return null
  const reply = (turn.parts ?? []).map((part) => part.text ?? "").join("")
  const at = reply.indexOf(SAYS.control)
  try {
    const said = JSON.parse(reply.slice(at + SAYS.control.length))
    run.controlPane = said?.window?.you?.shown ? said.window.you.pane : undefined
    return said
  } catch {
    failures.push(
      `the window tool turn did not say what came of it: ${reply.slice(0, 120)}`,
    )
    return null
  }
}
