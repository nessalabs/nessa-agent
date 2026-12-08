import { spawn } from "node:child_process"
import { repoRoot } from "../../../../scripts/mcp-test-server/local-gateway.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "accountLaunchRounds",
  default: 1,
  what: "launch on an account: the fixture agent, composed as the gateway composes a chat's agent on a seeded folder account, runs a turn in that account's folder and is handed none of the gateway's own sign-ins, while the same launch on default runs in the agent's own home and is handed them; on an API key account it is handed that account's key alone, read at each start, so a key set between two starts is the second start's key and a deleted key leaves it none",
  after: 905,
}

const TESTS = [
  "a_launch_on_a_folder_account_runs_in_that_accounts_folder",
  "a_launch_on_a_key_account_is_handed_its_own_key_read_at_each_start",
]

/**
 * The launch tests, run with the fixture agent. CI builds it beside the
 * gateway (`cargo test -p nessa-server --features fixture-agent --lib
 * --no-run`), so this only runs them. Their evidence is the one line each prints.
 */
function launchTest() {
  return new Promise((resolve) => {
    const child = spawn(
      "cargo",
      [
        "test",
        "-p",
        "nessa-server",
        "--features",
        "fixture-agent",
        "--lib",
        "--",
        "--exact",
        ...TESTS.map((test) => `composition::agent::launch_configuration_tests::${test}`),
        "--nocapture",
      ],
      { cwd: repoRoot, stdio: ["ignore", "pipe", "pipe"] },
    )
    let out = ""
    let said = ""
    child.stdout.setEncoding("utf8")
    child.stdout.on("data", (chunk) => {
      out += chunk
    })
    child.stderr.setEncoding("utf8")
    child.stderr.on("data", (chunk) => {
      said += chunk
    })
    const timer = setTimeout(() => child.kill("SIGKILL"), 600_000)
    child.on("close", (code) => {
      clearTimeout(timer)
      resolve({ code, out, said: said.slice(-600) })
    })
  })
}

/**
 * accountLaunch: a chat's agent launched on a folder account runs in that
 * account's folder with none of the gateway's sign-ins; on default it runs
 * in its own home and is handed them. On an API key account it is handed
 * that account's key alone, as the key is at each start.
 */
export default async function accountLaunchStep(_run, _step, failures) {
  const say = (text) => failures.push(`accountLaunch: ${text}`)
  const { code, out, said } = await launchTest()
  const line = out.split("\n").find((text) => text.startsWith("account-launch "))
  if (!line) {
    say(`the launch test printed no evidence (exit ${code}): ${said}`)
    return
  }
  const evidence = JSON.parse(line.slice("account-launch ".length))
  if (evidence.home !== evidence.folder)
    say(`the agent ran in ${evidence.home}, not the account's folder ${evidence.folder}`)
  if (evidence.leaked.length)
    say(`a launch on the account was handed ${evidence.leaked.join(", ")}`)
  if (evidence.defaultHome !== "default")
    say(`a launch on default ran in ${evidence.defaultHome}, not the agent's own home`)
  if (!evidence.defaultSignIns.length)
    say(
      "the control launch on default was handed no sign-in, so the check above proves nothing",
    )
  const keyed = out.split("\n").find((text) => text.startsWith("account-key-launch "))
  if (!keyed) say(`the key launch test printed no evidence (exit ${code}): ${said}`)
  else {
    const key = JSON.parse(keyed.slice("account-key-launch ".length))
    if (key.home !== key.folder)
      say(`a key account's agent ran in ${key.home}, not its folder ${key.folder}`)
    if (key.first.length !== 1 || !key.first[0].endsWith(":1111"))
      say(
        `the first start on a key account was handed ${key.first.join(", ") || "nothing"}`,
      )
    if (key.second.length !== 1 || !key.second[0].endsWith(":2222"))
      say(
        `the start after the key changed was handed ${key.second.join(", ") || "nothing"}, not the new key`,
      )
    if (key.removed.length)
      say(`a start after the key was deleted was handed ${key.removed.join(", ")}`)
  }
  if (code !== 0) say(`the launch tests failed (exit ${code}): ${said}`)
}
