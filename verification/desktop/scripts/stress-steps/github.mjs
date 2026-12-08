import {
  FAKE_ACCOUNT,
  FAKE_AVATAR,
  FAKE_REPOSITORY,
  GITHUB_AVATARS,
} from "../lib/fake-github.mjs"
import { SAYS, STRESS } from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { SHELL_REASON } from "../../../../scripts/mcp-test-server/scenarios/stress/desktop.mjs"
import { css, keys, names } from "../lib/selectors.mjs"
import { existsSync, readFileSync, readdirSync } from "node:fs"
import { join } from "node:path"
import { openAccounts } from "../lib/settings-pages.mjs"
import { openStressConversation } from "../lib/stress-conversation.mjs"
import { randomUUID } from "node:crypto"
import { unlockVault } from "../lib/vault.mjs"
import { waitFor } from "../lib/gateway-stack.mjs"
import {
  INSTANCE,
  closeSettings,
  expectShown,
  explain,
  followIssues,
  issueCall,
  prompt,
  send,
  settled,
  titleOf,
} from "../lib/stress-shared.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "githubs",
  default: 1,
  what: "times GitHub is connected through a fake GitHub, an agent reads through the broker without receiving the sign-in, then disconnected",
  shuffled: 560,
}

/**
 * github: GitHub is connected in Settings › Connections › Accounts
 * against a fake GitHub on this machine: the row shows the
 * code GitHub handed out and where to enter it, and once the
 * fake approves it shows the account's picture (GitHub's
 * avatar host answered by the page), its login and
 * "Connected", its actions out only under the pointer or
 * keyboard focus; the sign-in is a private
 * file the gateway never logs; agents and shell commands have
 * no Nessa GitHub token or git helper while connected or after
 * Disconnect. A source-authorized gateway tool reads a fixed
 * repository with the connected token. A project made with
 * the fake repository as its issue source mirrors its issues
 * read-only (pull requests left out, a closed one closed),
 * follows a title changed on GitHub after issue.sync, and
 * refuses an issue of its own. The audit holds each sign-in
 * step and no token
 */
export default async function githubStep(run, step, failures) {
  const github = run.stack.github
  if (!github) {
    failures.push("the stack was started without the fake GitHub")
    return
  }
  const namespace = join(run.stack.gateway.directory, "ci", "instances", INSTANCE)
  const signIn = join(namespace, "github", "sign-in.json")
  const row = run.page.locator(css.github)
  const state = () => row.getAttribute("data-github-state").catch(() => null)
  // Each state the person sees, kept with the evidence.
  const shot = (name) =>
    run.evidence
      ? run.page
          .screenshot({ path: join(run.evidence, `github-${name}.png`) })
          .catch(() => {})
      : undefined
  // GitHub's avatar host, answered here: which pictures were asked for.
  const avatars = []
  const pictures = `${GITHUB_AVATARS}/**`
  const answer = (route) => {
    avatars.push(route.request().url())
    return route.fulfill({ contentType: "image/png", body: FAKE_AVATAR })
  }
  await run.page.route(pictures, answer)
  // Answered until the step ends: its Disconnect reopens the signed-in row.
  try {
    await run.exclusive(async () => {
      const needsUnlock = (await run.client.vault.status()).state === "locked"
      await openAccounts(run.page)
      if (needsUnlock) await run.page.locator('[data-vault-dialog="unlock"]').waitFor()
      await unlockVault(run.page, {
        screenshot: run.evidence
          ? join(run.evidence, `vault-unlock-settings-${run.engine}.png`)
          : undefined,
        expectedContainer: "[data-settings-layers]",
      })
      if (!(await waitFor(async () => (await state()) === "signed-out", 30_000))) {
        failures.push(`GitHub was ${await state()} before Connect`)
        return
      }
      await shot("signed-out")
      await row.getByRole("button", { name: names.githubConnect }).click()
      await unlockVault(run.page)
      const code = row.locator("[data-github-code]")
      const shown = await waitFor(
        async () =>
          github.userCode() !== null &&
          (await code.getAttribute("data-github-code").catch(() => null)) ===
            github.userCode(),
        30_000,
      )
      if (!shown) {
        failures.push(
          `the row did not show the code GitHub handed out (${github.userCode()})`,
        )
        return
      }
      await shot("connecting")
      const open = await row.locator("[data-github-open]").getAttribute("href")
      if (open !== github.verificationUri)
        failures.push(`Open GitHub goes to ${open}, not ${github.verificationUri}`)
      // The person enters the code on GitHub: the gateway's next poll takes it.
      github.approve()
      const connected = await waitFor(
        async () =>
          (await state()) === "connected" &&
          (await row.textContent()).includes(`@${FAKE_ACCOUNT.login}`) &&
          (await row.locator(css.githubStatus).textContent()) === "Connected",
        30_000,
      )
      if (!connected) {
        failures.push(`the row is ${await state()} after GitHub approved the code`)
        return
      }
      // The picture is GitHub's, asked for by the account's id: the page was
      // answered above, so it loads here with nothing leaving the machine.
      const avatar = run.page.locator(`${css.githubAvatar} img`)
      const pictured = await waitFor(
        () =>
          avatar
            .evaluate((image) => image.complete && image.naturalWidth > 0)
            .catch(() => false),
        10_000,
      )
      if (!pictured) failures.push("the row did not draw the account's picture")
      run.githubAvatarRequested ||= avatars.some((url) =>
        url.includes(`/u/${FAKE_ACCOUNT.id}?`),
      )
      if (!run.githubAvatarRequested)
        failures.push(
          `the picture was not asked for by id: ${avatars.join(", ") || "none"}`,
        )
      // At rest the actions are out of sight; the pointer or focus brings them.
      const opacity = (selector) =>
        row.locator(selector).evaluate((node) => getComputedStyle(node).opacity)
      const shows = (actions) =>
        waitFor(
          async () =>
            (await opacity(css.githubActions)) === (actions ? "1" : "0") &&
            (await opacity(css.githubStatus)) === (actions ? "0" : "1"),
          5_000,
        )
      await run.page.mouse.move(1, 1)
      if (!(await shows(false))) failures.push("the actions show with the row at rest")
      // Hidden is out of reach too: what is under Disconnect's spot at rest is not it.
      const hit = await row
        .getByRole("button", { name: names.githubDisconnect })
        .evaluate((node) => {
          const box = node.getBoundingClientRect()
          const under = document.elementFromPoint(
            box.x + box.width / 2,
            box.y + box.height / 2,
          )
          return Boolean(under?.closest(".settings-github-actions"))
        })
      if (hit) failures.push("the hidden actions take the pointer at rest")
      await shot("connected")
      await row.hover()
      if (!(await shows(true)))
        failures.push("the actions did not show under the pointer")
      await shot("connected-hover")
      await run.page.mouse.move(1, 1)
      if (!(await shows(false)))
        failures.push("the actions still show once the pointer leaves")
      // Both actions are native tab stops. WebKit on macOS walks plain Tab
      // through fields only; Option+Tab (Alt+Tab here) walks every control.
      // The backward chord reaches Choose repositories, and the forward
      // chord returns. Focus in the row is what shows the actions.
      const disconnect = row.getByRole("button", { name: names.githubDisconnect })
      const focused = (locator) =>
        locator.evaluate((node) => node === document.activeElement)
      await disconnect.focus()
      await run.page.keyboard.press(keys.previousControl[run.engine])
      if (!(await focused(row.locator("[data-github-repositories]"))))
        failures.push(
          "backward control navigation from Disconnect did not reach Choose repositories",
        )
      await run.page.keyboard.press(keys.nextControl[run.engine])
      if (!(await focused(disconnect)))
        failures.push(
          "forward control navigation from Choose repositories did not reach Disconnect",
        )
      if (!(await shows(true)))
        failures.push("the actions did not show with focus in the row")
      await shot("connected-focus")
      const repositories = await row
        .locator("[data-github-repositories]")
        .getAttribute("href")
      if (repositories !== github.installUrl)
        failures.push(
          `Choose repositories goes to ${repositories}, not ${github.installUrl}`,
        )
      await closeSettings(run.page)
    })
    if (failures.length) return
    if (existsSync(signIn)) failures.push("GitHub sign-in leaked into a plaintext file")
    // A preceding restart replaces run.client; stack.client still names the
    // original closed session. Read through this run's current connection.
    const persisted = await run.client.github.status()
    if (persisted.state !== "connected")
      failures.push("the OS-held sign-in is unavailable")
    if (run.stack.gateway.log().includes(github.token))
      failures.push("the gateway logged the GitHub token")
    await githubAgent(run, step, " connected", "token=none git=none", failures)
    await githubAgent(run, step, " connected", "token=none git=none", failures, true)
    const priorRepositoryReads = github.calls.repository
    await githubReadAgent(run, step, failures)
    if (github.calls.repository !== priorRepositoryReads + 1)
      failures.push(
        `the broker made ${github.calls.repository - priorRepositoryReads} repository reads, not one`,
      )
    if (failures.length) return
    await githubIssueSource(run, step, failures)
    if (failures.length) return
    await run.exclusive(async () => {
      await openAccounts(run.page)
      // The actions are out of reach until the pointer is over the row, as a person's is.
      await row.hover()
      await row.getByRole("button", { name: names.githubDisconnect }).click()
      if (!(await waitFor(async () => (await state()) === "signed-out", 30_000)))
        failures.push(`the row is ${await state()} after Disconnect`)
      await closeSettings(run.page)
    })
    if (failures.length) return
    if (existsSync(signIn)) failures.push("Disconnect left the sign-in file")
    await githubAgent(run, step, " disconnected", "token=none git=none", failures)
    await githubAgent(run, step, " disconnected", "token=none git=none", failures, true)
    // Each step of both is on record, and no record holds the token.
    const audit = join(namespace, "conversations", "audit", "github")
    const records = existsSync(audit) ? readdirSync(audit) : []
    for (const event of [
      "connect-requested",
      "connected",
      "disconnect-requested",
      "disconnected",
    ])
      if (!records.some((name) => name.endsWith(`-${event}.json`)))
        failures.push(`the audit has no ${event} record`)
    if (
      records.some((name) =>
        readFileSync(join(audit, name), "utf8").includes(github.token),
      )
    )
      failures.push("an audit record holds the GitHub token")
  } finally {
    await run.page.unroute(pictures, answer)
  }
}

/**
 * A new conversation's agent, opened now, says what GitHub sign-in it was
 * started with; `said` is what it must say. A sign-in is read when an agent
 * opens, so only a new one shows a change.
 */
async function githubAgent(run, step, extra, said, failures, shell = false) {
  const conversationId = randomUUID()
  run.checked.push(conversationId)
  const text = prompt(run, shell ? STRESS.githubShell : STRESS.github, step, extra)
  await run.client.conversation.create({ conversationId, agent: run.stack.agent })
  await run.client.conversation.submit(
    run.client.conversation.prepare(conversationId, text),
  )
  const { turn } = await settled(
    run,
    conversationId,
    new Set(),
    text,
    "completed",
    failures,
  )
  if (!turn) return
  const answer = (turn.parts ?? []).map((part) => part.text ?? "").join("")
  const where = shell ? SAYS.githubShell : SAYS.github
  if (answer !== `${where}${said}`)
    failures.push(
      `an agent started${extra} says ${JSON.stringify(answer)}${shell ? " from its shell tool" : ""}, not ${said}`,
    )
  if (shell && extra === " connected")
    await shellReasonShown(run, conversationId, failures)
}

/**
 * The shell call's row reads as the reason the agent gave it, not as the
 * tool's name, and its command stays under Input. The gateway carried the
 * reason with the call's arguments, so the row is drawn from what the shell
 * was actually asked.
 */
async function shellReasonShown(run, conversationId, failures) {
  const view = await run.client.conversation.read(conversationId)
  const call = view.tools.find(
    (tool) => tool.mcp?.server === "nessa" && tool.mcp?.tool === "shell",
  )
  if (!call) {
    failures.push("the shell call is not in its conversation's view")
    return
  }
  let carried
  try {
    carried = JSON.parse(call.mcp.argumentsJson ?? call.input)
  } catch {
    carried = null
  }
  const args = carried?.arguments && carried?.tool ? carried.arguments : carried
  if (args?.reason !== SHELL_REASON)
    failures.push(`the shell call kept the reason ${JSON.stringify(args?.reason)}`)
  await run.exclusive(async () => {
    const page = run.page
    try {
      await openStressConversation(
        page,
        conversationId,
        await titleOf(run, conversationId),
      )
      const message = page.locator('.workspace-message[data-role="agent"]').last()
      const line = message.locator('[data-slot="tool-trace-line"]')
      await line.waitFor({ timeout: 15_000 })
      if ((await line.getAttribute("aria-expanded")) === "false")
        await line.evaluate((element) => element.click())
      const row = message.locator('[data-slot="tool-trace-step"]').filter({
        hasText: SHELL_REASON,
      })
      const shown = await row
        .waitFor({ timeout: 10_000 })
        .then(() => true)
        .catch(() => false)
      if (run.evidence)
        await message.screenshot({
          path: join(run.evidence, `shell-reason-${run.engine ?? "window"}.png`),
        })
      if (!shown) {
        failures.push(
          `the shell call's row does not read ${JSON.stringify(SHELL_REASON)}: ${JSON.stringify(
            await message.locator('[data-slot="tool-trace-step"]').allTextContents(),
          )}`,
        )
        return
      }
      const label = await row.first().evaluate((element) => {
        const column = element.children[1]
        const part = [...(column?.children ?? [])].find(
          (each) => !each.classList.contains("sr-only"),
        )
        return part?.textContent ?? ""
      })
      if (label !== SHELL_REASON)
        failures.push(`the shell call's row is labelled ${JSON.stringify(label)}`)
    } finally {
      await openStressConversation(page, run.main.id, run.main.title).catch(() => {})
    }
  })
}

/**
 * A project that takes its issues from GitHub (nessa-agent#1540): made by
 * `channel.create` naming the fake repository, armed once the channel is
 * made, and synced with no window open on it. Its issues are the
 * repository's, read-only: only open ones are mirrored (a pull request and
 * an issue already closed are not), a person's own top-level issue is
 * refused, and a title changed and a close on GitHub are followed after
 * `issue.sync`, with GitHub's clock ten minutes behind this machine's. The
 * picker's `github.repositories` lists what the installation reaches.
 */
async function githubIssueSource(run, step, failures) {
  const github = run.stack.github
  const call = (method, params) => issueCall(run, method, params)
  const refusal = (method, params) =>
    call(method, params).then(
      () => null,
      (error) => error?.code ?? explain(error),
    )
  const repository = FAKE_REPOSITORY.fullName
  let made
  try {
    made = await call("channel.create", {
      requestId: `stress-issues-${run.knobs.seed}-${step.index}`,
      name: `Issues r${step.index}`,
      agent: run.stack.agent,
      model: "stress-model",
      coordinator: false,
      issues: { kind: "github", repository },
    })
  } catch (error) {
    failures.push(
      `channel.create with a GitHub issue source was refused: ${explain(error)}`,
    )
    return
  }
  const project = made.channel.channelId
  if (made.issues?.kind !== "github" || made.issues?.repositoryId !== FAKE_REPOSITORY.id)
    failures.push(`channel.create answered the source ${JSON.stringify(made.issues)}`)
  if (made.issues?.state !== "armed")
    failures.push(
      `the source is ${made.issues?.state} once its channel is made, not armed`,
    )
  const mirrors = async () =>
    (await call("issue.list", { projectId: project, includeClosed: true })).issues
  const byNumber = (issues, number) =>
    issues.find((issue) => issue.external?.[0]?.reference?.endsWith(`#${number}`))
  let issues = []
  const synced = await waitFor(async () => {
    const source = await call("issue.readSource", { projectId: project })
    if (source.sync.lastOutcome !== "complete") return false
    issues = await mirrors()
    return issues.length >= 1
  }, 30_000)
  if (!synced) {
    const source = await call("issue.readSource", { projectId: project }).catch(explain)
    failures.push(
      `the project's first sync did not end with its mirrors: ${JSON.stringify(source)}, ${issues.length} issues`,
    )
    return
  }
  const open = byNumber(issues, 1)
  if (issues.length !== 1 || !open)
    failures.push(
      `the project mirrors ${JSON.stringify(issues.map((issue) => issue.external))}, not only open issue 1`,
    )
  if (open?.title !== "Export button does nothing on Safari" || open?.status === "done")
    failures.push(
      `issue 1 mirrors as ${JSON.stringify(open && [open.title, open.status])}`,
    )
  if (open?.description?.includes("\r"))
    failures.push("the mirror kept GitHub's carriage returns")
  const own = await refusal("issue.create", { projectId: project, title: "Mine" })
  if (own !== "issue_project_external")
    failures.push(`a person's own issue in a GitHub project answered ${own}`)
  github.editIssue(1, {
    title: "Export works on Safari again",
    state: "closed",
    state_reason: "completed",
  })
  const status = await call("issue.sync", { projectId: project })
  if (!["idle", "syncing"].includes(status.status?.state))
    failures.push(`issue.sync answered the runner ${status.status?.state}`)
  let followed
  const changed = await waitFor(async () => {
    followed = byNumber(await mirrors(), 1)
    return (
      followed?.title === "Export works on Safari again" && followed?.status === "done"
    )
  }, 30_000)
  if (!changed)
    failures.push(
      `the mirror is ${JSON.stringify(followed && [followed.title, followed.status])} after GitHub renamed and closed it`,
    )
  if ((await mirrors()).length !== 1) failures.push("a second sync opened another mirror")
  const listed = await run.client.wire
    .request("github.repositories", {})
    .catch((error) => {
      failures.push(`github.repositories was refused: ${explain(error)}`)
      return null
    })
  if (listed && (!listed.complete || !listed.repositories?.length))
    failures.push(`github.repositories answered ${JSON.stringify(listed)}`)
  if (listed && listed.installUrl !== github.installUrl)
    failures.push(`the picker installs at ${listed.installUrl}, not ${github.installUrl}`)
  if (followed) await githubLinkedWork(run, project, followed.issueId, failures)
}

/**
 * The issue's linked GitHub work (`issue.readGithub`): the mirrored issue,
 * the pull request its timeline names, that pull request's check runs, its
 * commit status and review. A second cached read asks GitHub nothing; once
 * the running check passes, a read that asks GitHub now shows it, sending
 * back the ETag of each part it holds (GitHub answers the unchanged ones
 * 304), and the project's feed says the issue's GitHub work changed
 * (`issue.githubChanged`).
 */
async function githubLinkedWork(run, project, issueId, failures) {
  const github = run.stack.github
  const read = (refresh) =>
    issueCall(run, "issue.readGithub", { issue: issueId, refresh })
  const changes = []
  const off = run.client.wire.onEvent("issue.githubChanged", (payload) =>
    changes.push(payload),
  )
  const feed = await followIssues(run, project)
  try {
    const first = await read("cached")
    const pull = first.pullRequests?.[0]
    if (
      first.pullRequests?.length !== 1 ||
      pull?.reference !== `${FAKE_REPOSITORY.fullName}#3` ||
      pull?.roll !== "running" ||
      pull?.review !== "approved" ||
      pull?.reviewers?.[0] !== "stress-reviewer" ||
      pull?.conflicts !== false ||
      pull?.checks?.length !== 3 ||
      !pull?.checks?.some(
        (check) => check.name === "ci/legacy" && check.state === "passed",
      )
    )
      failures.push(
        `issue.readGithub answered the pull requests ${JSON.stringify(first.pullRequests)}`,
      )
    const linked = first.issues?.[0]
    if (
      first.issues?.length !== 1 ||
      linked?.reference !== `${FAKE_REPOSITORY.fullName}#1` ||
      !linked?.closed
    )
      failures.push(
        `issue.readGithub answered the issues ${JSON.stringify(first.issues)}`,
      )
    if (!first.fresh) failures.push("the first linked-work read is not fresh")
    const asked = github.calls.linked
    const again = await read("cached")
    if (github.calls.linked !== asked)
      failures.push(
        `a cached read asked GitHub ${github.calls.linked - asked} more times`,
      )
    if (again.readAt !== first.readAt)
      failures.push("a cached read did not answer the held read")
    github.finishChecks()
    await new Promise((resolve) => setTimeout(resolve, 10_500))
    const unchanged = github.calls.notModified
    const now = await read("now")
    if (github.calls.notModified === unchanged)
      failures.push(
        "a read now sent no ETag back: GitHub answered every unchanged part in full",
      )
    if (now.pullRequests?.[0]?.roll !== "passed")
      failures.push(
        `after the check passed, a read now shows ${JSON.stringify(now.pullRequests?.[0])}`,
      )
    if (!(now.readAt > first.readAt))
      failures.push("a read now kept the older read's time")
    const told = await waitFor(
      async () =>
        changes.some(
          (each) =>
            each?.subscriptionId === feed.reply.subscriptionId &&
            each?.issueId === issueId,
        ),
      30_000,
    )
    if (!told)
      failures.push(
        `the feed did not say the issue's GitHub work changed: ${JSON.stringify(changes)}`,
      )
  } catch (error) {
    failures.push(`issue.readGithub was refused: ${explain(error)}`)
  } finally {
    off()
    await feed.stop()
  }
}

/** The gateway uses its sign-in for a bounded repository GET, then returns no token. */
async function githubReadAgent(run, step, failures) {
  const text = prompt(run, STRESS.githubRead, step, " connected")
  const seen = await send(run, run.main.id, text, failures)
  const { turn } = await settled(run, run.main.id, seen, text, "completed", failures)
  if (!turn) return
  const answer = (turn.parts ?? []).map((part) => part.text ?? "").join("")
  if (answer !== `${SAYS.githubRead}nessalabs/nessa-agent`)
    failures.push(`the brokered repository read says ${JSON.stringify(answer)}`)
  await expectShown(run.page, `${SAYS.githubRead}nessalabs/nessa-agent`, failures)
}
