import { SAYS, STRESS } from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { EGRESS } from "../../../../scripts/mcp-test-server/scenarios/stress/enterprise.mjs"
import { createHash } from "node:crypto"
import { request as plainRequest } from "node:http"
import { join } from "node:path"
import { connect as tlsConnect } from "node:tls"
import { turnEnded } from "../../../../scripts/mcp-test-server/evidence.mjs"
import {
  PHRASES,
  SAID,
} from "../../../../scripts/mcp-test-server/scenarios/enterprise/P2-5.mjs"
import { CannotRun } from "../lib/cli.mjs"
import { egressExecutable, startEgress } from "../lib/egress-process.mjs"
import { startFakeGithub } from "../lib/fake-github.mjs"
import { FormBrowser } from "../lib/form-browser.mjs"
import { connectClient, waitFor } from "../lib/gateway-stack.mjs"
import { SANDBOX_AGENT, startSandboxGateway } from "../lib/sandbox-gateway.mjs"
import { freePort } from "../lib/server.mjs"
import { composerControls, css } from "../lib/selectors.mjs"
import { selectedStressConversation } from "../lib/stress-conversation.mjs"
import { explain, makeChannel } from "../lib/stress-shared.mjs"

export const plan = {
  knob: "sandboxEgresses",
  default: 0,
  needs: ["modelProvider"],
  what: "as root only (the Sandbox isolation step of the stress job runs it): a sandbox turn, run as its own user behind the runner's firewall in a network namespace of its own, installs a package from the registry through the runner's proxy and cannot reach the registry directly; a host outside the chat's policy is refused by the proxy, cannot be reached directly either, and both connections are recorded by the gateway; a team chat's sandboxed turn reaches the model through the runner, its workload certificate and the egress with a token minted for that turn and paid with the team's key; a second message queued behind it calls the model with a token minted for its own turn, never the first turn's; and the first token sent to the egress without the sandbox's certificate is refused; and in that team chat, whose profile attaches a github_app connector of the organization's GitHub App, a git fetch of the organization's repository goes through the runner's proxy with an installation token GitHub handed out for that installation, and gets nothing without the runner's credential helper",
  after: 357,
}

const GITHUB_OWNER = "stress-org"

const INSTANCE = "sandbox-egress"
const TURN_UIDS = [20_000, 20_999]

function claimsOf(token) {
  const [, body] = token.split(".")
  try {
    return JSON.parse(Buffer.from(body ?? "", "base64url").toString("utf8"))
  } catch {
    return null
  }
}

async function reported(stack, conversationId, text, label, say, marker) {
  let turn
  await waitFor(async () => {
    const view = await stack.client.conversation.read(conversationId)
    turn = view.messages.find((each) => each.userText === text)
    return turn && turnEnded(turn.status)
  }, 180_000)
  if (turn?.status !== "completed") {
    say(
      `the turn "${label}" ended ${turn?.status ?? "never"}: ${JSON.stringify(turn ?? null).slice(0, 2000)}`,
    )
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
  const lines = whole.slice(at + marker.length).split("\n")
  return {
    whole,
    execution: turn.executionId,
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

async function said(stack, conversationId, phrase, label, say, marker = SAYS.egress) {
  const text = `${phrase} ${label}`
  if (!(await stack.type(conversationId, text))) {
    say(`the window's composer kept "${label}" after Send`)
    return null
  }
  return reported(stack, conversationId, text, label, say, marker)
}

const unescaped = (text) =>
  text
    .replaceAll("&quot;", '"')
    .replaceAll("&#39;", "'")
    .replaceAll("&lt;", "<")
    .replaceAll("&gt;", ">")
    .replaceAll("&amp;", "&")

function formOf(html) {
  const action = /<form method=post action="([^"]+)"/.exec(html)?.[1]
  const fields = new URLSearchParams()
  for (const [, name, value] of html.matchAll(
    /<input type=hidden name=(\w+) value="([^"]*)">/g,
  ))
    fields.set(name, unescaped(value))
  return action ? { action: unescaped(action), fields } : null
}

async function registeredApp(admin, github) {
  const asked = await admin.team.registerGithubApp(GITHUB_OWNER)
  if (asked.status === "registered") return true
  const browser = new FormBrowser()
  const post = (url, fields) =>
    browser.get(url, { method: "POST", body: fields.toString() })
  const started = await post(asked.startUrl, new URLSearchParams({ action: "confirm" }))
  const manifest = formOf(started.text)
  if (!manifest) return false
  manifest.fields.set("action", "confirm")
  const named = new URL(manifest.action)
  const onGithub = new URL(`${named.pathname}${named.search}`, github.base).toString()
  const create = formOf((await post(onGithub, manifest.fields)).text)
  if (!create) return false
  const created = await post(new URL(create.action, onGithub).toString(), create.fields)
  if (!created.location) return false
  const delivered = await browser.get(created.location)
  if (!delivered.location) return false
  const shown = await browser.get(
    new URL(delivered.location, created.location).toString(),
  )
  const confirm = formOf(shown.text)
  if (!confirm) return false
  confirm.fields.set("action", "confirm")
  await post(new URL(confirm.action, created.location).toString(), confirm.fields)
  return (await admin.team.githubApp()).registered === true
}

async function teamProject(run, stack, step, github, say) {
  const fake = run.stack.fixtures.modelProvider
  const admin = await connectClient(stack.gateway, INSTANCE)
  try {
    const base = `stress-se${step.index ?? 0}-s${run.knobs.seed}`
    const listed = await admin.groups.list()
    const root = listed.groups.find((each) => each.parentId == null)
    if (!root) throw new CannotRun("the sandbox gateway lists no root group")
    const teamName = `${base} team`
    const team = await admin.groups.create(listed.revision, root.id, teamName)
    const session = await stack.client.auth.session()
    await admin.groups.addMember(
      (await admin.groups.list()).revision,
      team.groupId,
      session.membershipId,
    )
    const { revision } = await admin.team.profiles(team.groupId)
    const profileName = `${base} profile`
    await admin.team.saveProfile(revision, {
      ownerId: team.groupId,
      name: profileName,
      agent: SANDBOX_AGENT,
      model: run.stack.profile.model,
    })
    if (!(await registeredApp(admin, github))) {
      say("the organization's GitHub App was not registered on the sandbox gateway")
      return null
    }
    const installation = github.install(GITHUB_OWNER)
    const connector = await admin.team.createConnector(
      (await admin.team.connectors()).revision,
      {
        ownerId: team.groupId,
        kind: "github_app",
        name: `${base} repositories`,
        installationId: installation,
      },
    )
    const profiles = await admin.team.profiles(team.groupId)
    const profile = profiles.profiles.find((each) => each.name === profileName)
    await admin.team.attachConnector(
      profiles.revision,
      profile?.profileId,
      connector.connectorId,
    )
    const account = await admin.modelAccounts.get(team.groupId)
    const keyName = `${base}-team`
    await admin.modelAccounts.setKey(
      keyName,
      account.revision,
      team.groupId,
      "anthropic",
      fake.key(keyName),
    )
    const problems = []
    const channel = await makeChannel(
      { ...run, page: stack.page, client: stack.client },
      problems,
      {
        name: `${base} project`,
        owner: teamName,
        coordinator: false,
      },
    )
    for (const problem of problems) say(problem)
    return channel ? { keyName, installation } : null
  } finally {
    admin.close()
  }
}

async function startTeamChat(stack, text) {
  const home = stack.page.locator(`${css.focusedPane} ${css.paneHome}`)
  await home.locator(css.field).waitFor({ timeout: 15_000 })
  await home.locator(css.field).fill(text)
  await home.getByRole(...composerControls.send).click({ timeout: 10_000 })
  return waitFor(() => selectedStressConversation(stack.page, text), 30_000)
}

function withoutCertificate(port, token) {
  return new Promise((resolve) => {
    const socket = tlsConnect({
      host: "127.0.0.1",
      port,
      servername: "egress.local.nessa.internal",
      rejectUnauthorized: false,
    })
    let answer = ""
    const body = JSON.stringify({ model: "claude-fake-1", max_tokens: 16, messages: [] })
    socket.on("secureConnect", () =>
      socket.write(
        `POST /anthropic/v1/messages HTTP/1.1\r\nhost: egress\r\nx-api-key: ${token}\r\ncontent-type: application/json\r\nanthropic-version: 2023-06-01\r\ncontent-length: ${body.length}\r\nconnection: close\r\n\r\n${body}`,
      ),
    )
    socket.on("data", (chunk) => {
      answer += chunk
    })
    socket.setTimeout(15_000, () => socket.destroy())
    socket.on("error", () => resolve({ refused: true, answer }))
    socket.on("close", () => resolve({ refused: !answer.startsWith("HTTP/"), answer }))
  })
}

function asLocalWorkload(url, token) {
  return new Promise((resolve, reject) => {
    const body = JSON.stringify({ model: "claude-fake-1", max_tokens: 16, messages: [] })
    const asked = plainRequest(
      `${url}/anthropic/v1/messages`,
      {
        method: "POST",
        headers: {
          "x-api-key": token,
          "content-type": "application/json",
          "anthropic-version": "2023-06-01",
        },
      },
      (response) => {
        response.resume()
        response.on("end", () => resolve(response.statusCode))
      },
    )
    asked.on("error", reject)
    asked.end(body)
  })
}

async function gitFetchUsesInstallationToken(stack, step, github, team, say) {
  const before = stack.gitRequests().length
  const fetched = await said(
    stack,
    team.conversationId,
    STRESS.egressFetch,
    `fetch ${step.slot}`,
    say,
  )
  if (!fetched) return
  if (fetched.fetch !== "0" || fetched.marker !== EGRESS.fetched)
    say(`the organization's repository was not fetched: ${JSON.stringify(fetched.whole)}`)
  if (fetched.bare === "0")
    say("git reached the repository without the runner's credential helper")
  const handed = new Set(
    github
      .installationTokens()
      .filter((each) => each.installation === team.installation)
      .map((each) => createHash("sha256").update(each.token).digest("hex")),
  )
  const answered = stack
    .gitRequests()
    .slice(before)
    .filter((each) => each.sha256)
  if (!answered.length) say("the repository's host never saw a credential")
  for (const each of answered)
    if (each.user !== "x-access-token" || !handed.has(each.sha256))
      say(
        `git sent ${each.user} with a password GitHub never handed out for installation ${team.installation}`,
      )
  const recorded = await waitFor(
    () =>
      stack
        .egressConnections()
        .some((each) => each.host === EGRESS.github && each.port === 443 && each.allowed),
    20_000,
  )
  if (!recorded) say("the gateway did not record the connection to the repository's host")
}

async function turnTokenNeedsWorkloadIdentity(run, stack, step, egress, github, say) {
  const fake = run.stack.fixtures.modelProvider
  const made = await teamProject(run, stack, step, github, say)
  if (!made) return null
  const { keyName } = made
  const before = fake.seen().length
  const text = `${PHRASES.sandboxTurnToken} token ${step.index ?? 0}`
  const conversationId = await startTeamChat(stack, text)
  if (!conversationId) {
    say("the team chat's first message was never listed")
    return null
  }
  const next = `${PHRASES.sandboxNextTurn} ${step.index ?? 0}`
  if (!(await stack.type(conversationId, next))) {
    say("the window's composer kept the next turn's message after Send")
    return { conversationId, installation: made.installation }
  }
  const answer = await reported(
    stack,
    conversationId,
    text,
    "token",
    say,
    SAID.sandboxTurnToken,
  )
  if (!answer) return { conversationId, installation: made.installation }
  if (answer.status !== "200") {
    say(
      `the sandboxed team turn's model call answered ${answer.status}: ${JSON.stringify(answer.whole)}\n${egress.log().split("\n").slice(-20).join("\n")}`,
    )
    return { conversationId, installation: made.installation }
  }
  const reached = fake
    .seen()
    .slice(before)
    .find((each) => each.providerRequestId === answer.provider)
  if (!reached) say("the provider never saw the sandboxed turn's model call")
  else if (reached.account !== keyName)
    say(`the sandboxed turn was paid with ${reached.account}, not the team's key`)
  const token = answer.token ?? ""
  if (!token.startsWith("nt1.")) {
    say(`the sandboxed turn's helper printed no turn token: ${JSON.stringify(token)}`)
    return { conversationId, installation: made.installation }
  }
  if (claimsOf(token)?.turn !== answer.execution)
    say(`the first turn's token names ${claimsOf(token)?.turn}, not ${answer.execution}`)
  const following = await reported(
    stack,
    conversationId,
    next,
    "next turn",
    say,
    SAID.sandboxNextTurn,
  )
  if (!following) return { conversationId, installation: made.installation }
  if (following.status !== "200")
    say(`the next turn's model call answered ${following.status}`)
  if (following.token === token)
    say("the next turn called the model with the first turn's token")
  if (claimsOf(following.token ?? "")?.turn !== following.execution)
    say(
      `the next turn's token names ${claimsOf(following.token ?? "")?.turn}, not ${following.execution}`,
    )
  const seen = fake.seen().length
  const bare = await withoutCertificate(egress.workloadPort, token)
  if (!bare.refused)
    say(
      `the egress answered the turn's token without a workload certificate: ${bare.answer.split("\r\n")[0]}`,
    )
  const local = await asLocalWorkload(egress.url, token)
  if (local !== 401)
    say(
      `the egress's local listener answered the sandboxed turn's token ${local}, not 401`,
    )
  if (fake.seen().length !== seen)
    say("a turn token without the sandbox's certificate reached the provider")
  return { conversationId, installation: made.installation }
}

export default async function sandboxEgressStep(run, step, failures) {
  const say = (message) => failures.push(`sandboxEgress: ${message}`)
  const workloadPort = await freePort()
  const github = await startFakeGithub()
  let stack
  try {
    stack = await startSandboxGateway(run, {
      name: "sandboxEgress",
      instance: INSTANCE,
      isolated: true,
      forward: [workloadPort],
      environment: ({ scratch }) => ({
        ...run.stack.fixtures.modelProvider.environment,
        NESSA_MODEL_EGRESS_URL: `https://127.0.0.1:${workloadPort}`,
        NESSA_GITHUB_APP: github.app(join(scratch, "github-app.json"), {
          webUrl: `https://${EGRESS.github}`,
        }),
      }),
    })
  } catch (error) {
    await github.close()
    if (error instanceof CannotRun) throw error
    say(`the sandbox gateway did not start: ${explain(error)}`)
    return
  }
  let egress = null
  try {
    try {
      egress = await startEgress({
        executable: egressExecutable(),
        environment: stack.gateway.environment,
        port: await freePort(),
        workloadPort,
        provider: run.stack.fixtures.modelProvider,
      })
      egress.workloadPort = workloadPort
    } catch (error) {
      if (error instanceof CannotRun) throw error
      say(`the egress did not start: ${explain(error)}`)
      return
    }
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
    const team = await turnTokenNeedsWorkloadIdentity(
      run,
      stack,
      step,
      egress,
      github,
      say,
    )
    if (team) await gitFetchUsesInstallationToken(stack, step, github, team, say)
  } catch (error) {
    say(explain(error))
  } finally {
    await egress?.stop()
    await stack.close()
    await github.close()
  }
}
