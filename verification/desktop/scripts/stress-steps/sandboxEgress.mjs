import {
  EGRESS,
  SAYS,
  STRESS,
} from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { turnEnded } from "../../../../scripts/mcp-test-server/evidence.mjs"
import { CannotRun } from "../lib/cli.mjs"
import { waitFor } from "../lib/gateway-stack.mjs"
import { startSandboxGateway } from "../lib/sandbox-gateway.mjs"
import { explain } from "../lib/stress-shared.mjs"

export const plan = {
  knob: "sandboxEgresses",
  default: 0,
  what: "as root only (the Sandbox isolation step of the stress job runs it): a sandbox turn, run as its own user behind the runner's firewall in a network namespace of its own, installs a package from the registry through the runner's proxy and cannot reach the registry directly; a host outside the chat's policy is refused by the proxy, cannot be reached directly either, and both connections are recorded by the gateway",
  after: 357,
}

/**
 * Checks this step does not make yet. Each waits for the thread that wires
 * its minter into `composition/sandboxes.rs`, which then adds the check here.
 */
export const waiting = {
  gitFetchUsesInstallationToken:
    "P2-5b: a git fetch of the organization's repository uses an installation token (sandboxes.rs still wires NoGithubInstallations and NoProfileConnectors)",
  turnTokenNeedsWorkloadIdentity:
    "P2-5a: a turn token sent to an allowed host is refused without the workload certificate (sandboxes.rs still wires NoModelAccounts)",
}

const INSTANCE = "sandbox-egress"
const TURN_UIDS = [20_000, 20_999]

async function said(stack, conversationId, phrase, label, say) {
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
  }, 180_000)
  if (turn?.status !== "completed") {
    say(`the turn "${label}" ended ${turn?.status ?? "never"}`)
    return null
  }
  const whole = turn.parts
    .filter((part) => part.kind === "text")
    .map((part) => part.text)
    .join("")
  const at = whole.indexOf(SAYS.egress)
  if (at < 0) {
    say(`the turn "${label}" did not report: ${JSON.stringify(whole)}`)
    return null
  }
  const lines = whole.slice(at + SAYS.egress.length).split("\n")
  return {
    whole,
    ...Object.fromEntries(
      lines
        .filter((line) => line.includes("="))
        .map((line) => [
          line.slice(0, line.indexOf("=")),
          line.slice(line.indexOf("=") + 1),
        ]),
    ),
  }
}

export default async function sandboxEgressStep(run, step, failures) {
  const say = (message) => failures.push(`sandboxEgress: ${message}`)
  let stack
  try {
    stack = await startSandboxGateway(run, {
      name: "sandboxEgress",
      instance: INSTANCE,
      isolated: true,
    })
  } catch (error) {
    if (error instanceof CannotRun) throw error
    say(`the sandbox gateway did not start: ${explain(error)}`)
    return
  }
  try {
    const conversationId = await stack.begin(step, " before an install", { say })
    if (!conversationId) return

    const installed = await said(
      stack,
      conversationId,
      STRESS.egressInstall,
      `install ${step.slot}`,
      say,
    )
    if (!installed) return
    const uid = Number(installed.uid)
    if (!(uid >= TURN_UIDS[0] && uid <= TURN_UIDS[1]))
      say(`the turn ran as uid ${installed.uid}, not as a user of its own`)
    if (installed.install !== "0" || installed.marker !== EGRESS.marker)
      say(`the install through the proxy failed: ${JSON.stringify(installed.whole)}`)
    if (!installed.proxy?.startsWith("http://127.0.0.1:"))
      say(`the turn's proxy is ${JSON.stringify(installed.proxy)}, not the runner's`)
    if (installed.direct === "200" || !installed.directExit)
      say(
        `the turn reached the registry without the proxy: ${JSON.stringify(installed.whole)}`,
      )
    const fetched = stack
      .registryRequests()
      .filter((line) => line.startsWith(`${EGRESS.registry} GET `))
    if (!fetched.some((line) => line.endsWith(".tgz")))
      say(`the registry never served the package: ${JSON.stringify(fetched)}`)

    const outside = await said(
      stack,
      conversationId,
      STRESS.egressOutside,
      `outside ${step.slot}`,
      say,
    )
    if (!outside) return
    if (outside.connect !== "403" || outside.exit === "0")
      say(
        `the proxy did not refuse a host outside the policy: ${JSON.stringify(outside.whole)}`,
      )
    if (outside.directExit === "0")
      say("the turn reached a host outside the policy without the proxy")
    if (stack.registryRequests().some((line) => line.startsWith(`${EGRESS.outside} `)))
      say("a request reached the host outside the policy")

    const recorded = await waitFor(() => {
      const connections = stack.egressConnections()
      return (
        connections.some(
          (each) => each.host === EGRESS.registry && each.port === 443 && each.allowed,
        ) &&
        connections.some(
          (each) => each.host === EGRESS.outside && each.port === 443 && !each.allowed,
        )
      )
    }, 20_000)
    if (!recorded)
      say(
        `the gateway did not record the allowed and the refused connection: ${JSON.stringify(stack.egressConnections())}`,
      )
  } catch (error) {
    say(explain(error))
  } finally {
    await stack.close()
  }
}
