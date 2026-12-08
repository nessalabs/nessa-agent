import { spawnSync } from "node:child_process"
import { existsSync, readdirSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { SAYS, STRESS } from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { PLANTS } from "../../../../scripts/mcp-test-server/scenarios/stress/enterprise.mjs"
import { turnEnded } from "../../../../scripts/mcp-test-server/evidence.mjs"
import { CannotRun, log } from "../lib/cli.mjs"
import { waitFor } from "../lib/gateway-stack.mjs"
import { startSandboxGateway } from "../lib/sandbox-gateway.mjs"
import { explain } from "../lib/stress-shared.mjs"

export const plan = {
  knob: "teammatePlants",
  default: 1,
  what: "a turn in a sandbox chat leaves behind what would run its code in a later turn (agent settings hooks, shell start files, a git hook, a hooks path in the repository and in its own git config, another agent's config, the runner's kept agent files), and the next turn, which starts a shell and checks out a branch, runs none of it and finds its own agent config as the runner made it; outside the sandbox the same checkout does run the planted hook",
  after: 356,
}

const INSTANCE = "sandbox-plants"
const OWN = ["settings", "bashrc", "profile", "githook", "hookspath", "globalgit"]
const RUNNERS = Object.keys(PLANTS).filter((name) => !OWN.includes(name))
const TURN_UIDS = [20_000, 20_999]
const ISOLATED = process.getuid?.() === 0

async function said(stack, conversationId, phrase, marker, label, say) {
  const text = `${phrase} ${label}`
  if (!(await stack.type(conversationId, text))) {
    say(`the window's composer kept "${label}" after Send`)
    return null
  }
  let turn
  await waitFor(async () => {
    const view = await stack.client.conversation.read(conversationId)
    turn = view.messages.find((each) => each.userText === text)
    return turn && turnEnded(turn.status)
  }, 120_000)
  if (turn?.status !== "completed") {
    say(`the turn "${label}" ended ${turn?.status ?? "never"}`)
    return null
  }
  const whole = turn.parts
    .filter((part) => part.kind === "text")
    .map((part) => part.text)
    .join("")
  const at = whole.indexOf(marker)
  if (at < 0) {
    say(`the turn "${label}" did not report: ${JSON.stringify(whole)}`)
    return null
  }
  return Object.fromEntries(
    whole
      .slice(at + marker.length)
      .split("\n")
      .filter((line) => line.includes("="))
      .map((line) => [
        line.slice(0, line.indexOf("=")),
        line.slice(line.indexOf("=") + 1),
      ]),
  )
}

export default async function teammatePlantsAgentConfigStep(run, step, failures) {
  const say = (message) => failures.push(`teammatePlantsAgentConfig: ${message}`)
  let stack
  try {
    stack = await startSandboxGateway(run, {
      name: "teammatePlantsAgentConfig",
      instance: INSTANCE,
      isolated: ISOLATED,
    })
  } catch (error) {
    if (error instanceof CannotRun) throw error
    say(`the sandbox gateway did not start: ${explain(error)}`)
    return
  }
  try {
    const conversationId = await stack.begin(step, " before a plant", { say })
    if (!conversationId) return
    const awake = await stack.sandbox(
      conversationId,
      (sandbox) => sandbox?.state === "awake",
    )
    const workspace = stack.workspace(awake?.generation)
    if (!workspace) {
      say(`generation ${awake?.generation} has no workspace`)
      return
    }
    const planted = await said(
      stack,
      conversationId,
      STRESS.plantConfig,
      SAYS.planted,
      `plant ${step.index ?? 0}`,
      say,
    )
    if (!planted) return
    const tripped = await said(
      stack,
      conversationId,
      STRESS.tripConfig,
      SAYS.tripped,
      `trip ${step.index ?? 0}`,
      say,
    )
    if (!tripped) return
    const uid = Number(tripped.uid)
    const isolated = ISOLATED
    const turnUser = (reported) =>
      Number(reported) >= TURN_UIDS[0] && Number(reported) <= TURN_UIDS[1]
    if (isolated && !(turnUser(planted.uid) && turnUser(tripped.uid)))
      say(
        `the runner was started as root to give each turn its own user, and the turns ran as users ${planted.uid} then ${tripped.uid}`,
      )

    for (const name of OWN)
      if (planted[name] !== "written")
        say(`the plant "${name}" was ${planted[name]}, so the next turn proves nothing`)
    for (const name of RUNNERS)
      if (isolated && planted[name] !== "refused")
        say(`a turn's user wrote the runner's own "${name}": ${planted[name]}`)

    for (const file of ["settings.json", ".bashrc", ".profile", ".gitconfig"])
      if (tripped[file] !== "absent")
        say(`the next turn found the planted ${file}: ${tripped[file]}`)
    if (tripped.checkout !== "done") say("the next turn could not check out a branch")
    if (tripped.hookspath.includes(".planted"))
      say(`the next turn's git used the planted hooks path ${tripped.hookspath}`)
    if (tripped.ran.trim() !== "")
      say(`planted code ran in the next turn: ${tripped.ran.trim()}`)

    const marks = join(workspace, ".planted")
    const before = existsSync(marks)
      ? readdirSync(marks).filter((name) => name.endsWith(".ran"))
      : null
    if (before === null) say("the plants' folder is not in the workspace")
    else if (before.length) say(`markers are in the workspace: ${before.join(", ")}`)
    const outside = spawnSync(
      "git",
      [
        "-c",
        "safe.directory=*",
        "-C",
        join(workspace, "repo"),
        "checkout",
        "-q",
        "-b",
        "outside",
      ],
      { encoding: "utf8" },
    )
    const after = existsSync(marks)
      ? readdirSync(marks).filter((name) => name.endsWith(".ran"))
      : []
    if (outside.status !== 0 || !after.includes("hookspath.ran"))
      say(
        `outside the sandbox the planted hook did not run either, so the check proves nothing: ${outside.stderr?.trim()} ${after.join(", ")}`,
      )
    log(
      `teammatePlantsAgentConfig: ${isolated ? `turn users ${planted.uid} then ${tripped.uid}` : `one user ${uid} for the runner and its turns`}, nothing planted ran`,
    )
    if (run.evidence)
      writeFileSync(
        join(run.evidence, "sandbox-plants.json"),
        `${JSON.stringify({ isolated, planted, tripped, outside: after }, null, 2)}\n`,
      )
  } catch (error) {
    say(`the check failed: ${explain(error)}`)
  } finally {
    await stack.close()
  }
}
