import { dirname, join } from "node:path"
import { mkdirSync, rmSync, writeFileSync } from "node:fs"
import { readiness, waitForReadiness } from "../lib/stress-shared.mjs"
import signInRefusalStep from "./signInRefusal.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "signIns",
  default: 1,
  what: "turns the agent refuses for sign-in, alternately by the harness's own expired-login frame and by ACP's -32000, each showing the sign-in card once with no retry and followed by another message",
  shuffled: 60,
  replyAfter: true,
  make: (knobs) =>
    Array.from({ length: knobs.signIns }, (_, at) => ({
      kind: "signIn",
      expired: at % 2 === 0,
    })),
}

/**
 * signIn: the agent refuses the turn for sign-in, by its harness's own
 * expired-login frame or ACP's -32000; the turn fails once and
 * is not resumed, the run was on this computer, every run is
 * (ADR 1417), the card offers this computer's sign-in and Try
 * again; the next message retires it
 */
export default async function signInStep(run, step, failures) {
  // Background turns on the same agent would replace the refusal being
  // checked, so they are drained and held for the whole step.
  await run.exclusive(() => signInWithEvidence(run, step, failures))
}

/** The `signIn` step, run while no background turn is in flight. */
async function signInWithEvidence(run, step, failures) {
  // The machine holds a credential the agent then refuses, as an expired
  // login does: setup says sign in until the credential changes or a turn
  // works (docs/state/services/gateway/agent-sign-in-evidence.md).
  run.readinessBaseline = await readiness(run)
  const credential = agentCredentialsFile(run)
  mkdirSync(dirname(credential), { recursive: true })
  writeFileSync(credential, JSON.stringify({ stress: "refused" }))
  try {
    const before = await waitForReadiness(run, "ready")
    if (before !== "ready")
      failures.push(`with a credential on the machine setup said ${before}, not ready`)
    await signInRefusalStep(run, step, failures)
    const refused = await waitForReadiness(run, "needs-authentication")
    if (refused !== "needs-authentication")
      failures.push(
        `after a sign-in refusal setup said ${refused}, not needs-authentication`,
      )
    // Codex signs in with this file, so rewriting it is signing in again.
    // Claude's turns here use the key the gateway holds, so a new file is
    // not a new sign-in and the refusal still stands.
    writeFileSync(credential, JSON.stringify({ stress: "signed in again" }))
    const wanted = run.stack.agent === "codex" ? "ready" : "needs-authentication"
    const again = await waitForReadiness(run, "ready")
    if (again !== wanted)
      failures.push(
        `after the credentials file changed setup said ${again}, not ${wanted}`,
      )
  } finally {
    rmSync(credential, { force: true })
  }
}

/** Where the stack's agent keeps its credentials file under the gateway's home. */
function agentCredentialsFile(run) {
  const home = join(run.stack.gateway.directory, "home")
  return run.stack.agent === "codex"
    ? join(home, ".codex", "auth.json")
    : join(home, ".claude", ".credentials.json")
}
