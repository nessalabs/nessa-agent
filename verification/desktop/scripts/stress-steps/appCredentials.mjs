import { STRESS } from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { connectApp, waitFor } from "../lib/gateway-stack.mjs"
import { existsSync, readFileSync, readdirSync } from "node:fs"
import { join } from "node:path"
import { randomUUID } from "node:crypto"
import { INSTANCE, prompt, settled } from "../lib/stress-shared.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "appCredentials",
  default: 1,
  what: "installed apps that sign in with their own credential: the owner issues it after install with exactly the capabilities the package requests; the app connects with @nessa/client and sees, creates and runs only its own conversations, never the owner's; every method outside its capabilities is forbidden and journaled as denied; uninstalling revokes it and its open session is closed, its entry and end in the session journal",
  after: 140,
}

/**
 * appCredentials: an installed app that asks for list, read, create,
 * stop and send is issued a credential holding exactly those (the
 * audit records it), connects with @nessa/client, and sees
 * none of the owner's conversations, cannot read the main
 * one, starts its own (in auto, never full) and runs a turn in
 * it, which the owner's list does not show. Methods outside
 * its capabilities (apps, rename, delete, a full-access chat)
 * are forbidden; a second app holding only list cannot create.
 * Uninstalling the first revokes its credential: its open
 * session ends and it cannot sign in again
 */
export default async function appCredentialsStep(run, step, failures) {
  const base = `stress-c${step.index}-s${run.knobs.seed}`
  const namespace = join(run.stack.gateway.directory, "ci", "instances", INSTANCE)
  const records = (dir) => () =>
    (existsSync(dir) ? readdirSync(dir) : []).map((name) =>
      JSON.parse(readFileSync(join(dir, name), "utf8")),
    )
  const audit = records(join(namespace, "conversations", "audit", "apps"))
  const sessions = records(join(namespace, "conversations", "audit", "sessions"))
  // The starter, asking for `capabilities`, installed by the owner as
  // Settings does once its dialog is answered Install.
  const install = async (appId, capabilities) => {
    const made = await run.client.apps.starter(appId, "1.0.0")
    const manifest = JSON.parse(Buffer.from(made.package.manifest, "base64").toString())
    manifest.requestedCapabilities = capabilities
    const pkg = {
      ...made.package,
      manifest: Buffer.from(JSON.stringify(manifest)).toString("base64"),
    }
    const review = await run.client.apps.review(pkg)
    await run.client.apps.install(pkg, review.digest, randomUUID())
    return review
  }
  // The gateway's code, through any client error that wraps it.
  const refusal = (promise) =>
    promise.then(
      () => "allowed",
      (error) => {
        const said = []
        for (let each = error; each; each = each.cause)
          said.push(each.code ?? each.message ?? String(each))
        return said.join(" · ")
      },
    )
  const appId = `${base}-full`
  const review = await install(appId, ["send", "stop", "list", "read", "create"])
  if (review.requestedCapabilities.join() !== "list,read,create,stop,send")
    failures.push(`the review names ${review.requestedCapabilities} in its fixed order`)
  const issued = await run.client.apps.issueCredential(appId, randomUUID())
  if (issued.capabilities.join() !== "list,read,create,stop,send")
    failures.push(`the credential holds ${issued.capabilities}, not what was requested`)
  if (
    !audit().some(
      (record) =>
        record.kind === "app_credential" &&
        record.appId === appId &&
        record.phase === "issued",
    )
  )
    failures.push("the apps audit has no issued credential record")

  const app = await connectApp(run.stack.gateway, INSTANCE, issued.credential)
  try {
    const principal = app.productSession.principalId
    if (!principal.startsWith("app:"))
      failures.push(`the app signed in as ${principal}, not as an app of its own`)
    const theirs = await app.conversation.list({})
    if (theirs.conversations.some((row) => row.conversationId === run.main.id))
      failures.push("the app lists the owner's conversation")
    const read = await refusal(app.conversation.read(run.main.id))
    if (read === "allowed") failures.push("the app read the owner's conversation")
    // Nor can it act on the owner's chat with ids it learned elsewhere:
    // stop the owner's turn, message the chat, or ask after a message.
    const { executionTargets } = await import("@nessa/client")
    const [target] = executionTargets(await run.client.conversation.read(run.main.id))
    for (const [what, attempt] of [
      ["stop", () => app.conversation.stop(target)],
      [
        "send",
        () =>
          app.conversation.submit(
            app.conversation.prepare(run.main.id, "an app writing in the owner's chat"),
          ),
      ],
      ["messageStatus", () => app.conversation.messageStatus(run.main.id, randomUUID())],
    ]) {
      if (!target && what === "stop") continue
      // Refused the way reading it is, not for some other reason (a
      // finished turn, say) that would pass whether or not it may.
      // The gateway's own code is the last in the chain.
      const code = (said) => said.split(" · ").at(-1)
      const answer = await refusal(attempt())
      if (code(answer) !== code(read))
        failures.push(`the app's ${what} on the owner's chat was ${answer}, not ${read}`)
    }

    // Its own conversation: started in auto, never full, and it runs.
    const own = randomUUID()
    const full = await refusal(
      app.conversation.create({ conversationId: randomUUID(), approvalMode: "full" }),
    )
    if (!/forbidden/.test(full))
      failures.push(`a full-access chat by the app was ${full}, not forbidden`)
    // Not swept by the rest check: the owner cannot read it.
    await app.conversation.create({ conversationId: own, agent: run.stack.agent })
    const text = prompt(run, STRESS.reply, step, " from an app")
    await app.conversation.submit(app.conversation.prepare(own, text))
    await settled({ ...run, client: app }, own, new Set(), text, "completed", failures)
    const view = await app.conversation.read(own)
    if (view.approvalMode !== "auto")
      failures.push(`the app's chat started in ${view.approvalMode}, not auto`)
    const listed = await app.conversation.list({})
    if (!listed.conversations.some((row) => row.conversationId === own))
      failures.push("the app does not list the conversation it started")
    const owners = await run.client.conversation.list({})
    if (owners.conversations.some((row) => row.conversationId === own))
      failures.push("the owner's list shows the app's own conversation")

    // Outside its capabilities: refused, whatever the client asks.
    for (const [what, attempt] of [
      ["apps.installed", () => app.apps.installed()],
      ["conversation.rename", () => app.conversation.rename(own, "renamed")],
      ["conversation.delete", () => app.conversation.delete(own)],
    ]) {
      const answer = await refusal(attempt())
      if (!/forbidden/.test(answer))
        failures.push(`the app's ${what} was ${answer}, not forbidden`)
    }

    // A second app holding only list cannot create.
    const listOnly = `${base}-list`
    await install(listOnly, ["list"])
    const narrow = await run.client.apps.issueCredential(listOnly, randomUUID())
    const lister = await connectApp(run.stack.gateway, INSTANCE, narrow.credential)
    try {
      await lister.conversation.list({})
      const created = await refusal(
        lister.conversation.create({ conversationId: randomUUID() }),
      )
      if (!/forbidden/.test(created))
        failures.push(`a list-only app's create was ${created}, not forbidden`)
      if (
        (await lister.conversation.list({})).conversations.some(
          (row) => row.conversationId === own,
        )
      )
        failures.push("one app lists another app's conversation")
    } finally {
      lister.close()
      await run.client.apps.uninstall(listOnly, randomUUID())
    }

    // The owner sees what it is doing, as its own: one chat, then that
    // chat running. Stop ends the run, and leaves the chat.
    const activity = async () =>
      (await run.client.apps.installed()).find((each) => each.appId === appId)
    const runningNow = (count) =>
      waitFor(async () => ((await activity())?.running === count ? true : null), 20_000)
    const waiting = prompt(run, STRESS.wait, step, " from an app")
    await app.conversation.submit(app.conversation.prepare(own, waiting))
    if (!(await runningNow(1)))
      failures.push(
        `the owner sees the app ${JSON.stringify(await activity())}, not 1 running`,
      )
    if ((await activity())?.conversations !== 1)
      failures.push(
        `the owner counts ${JSON.stringify(await activity())}, not the app's 1 chat`,
      )
    const stopped = await run.client.apps.stop(appId, randomUUID())
    if (stopped !== 1) failures.push(`apps.stop stopped ${stopped}, not the app's 1 run`)
    await settled({ ...run, client: app }, own, new Set(), waiting, "cancelled", failures)
    if (!(await runningNow(0)))
      failures.push(`after Stop the app still runs ${JSON.stringify(await activity())}`)

    // Several of its chats run at once, far under its limit (Cedar
    // app_use.limits, 32 at a time, checked by the policy tests); a call
    // while they run is not held back.
    for (let index = 0; index < 3; index += 1) {
      const id = randomUUID()
      await app.conversation.create({ conversationId: id, agent: run.stack.agent })
      await app.conversation.submit(
        app.conversation.prepare(
          id,
          prompt(run, STRESS.wait, step, ` from an app, ${index}`),
        ),
      )
    }
    if (!(await runningNow(3)))
      failures.push(`the app's 3 runs show as ${JSON.stringify(await activity())}`)
    if ((await refusal(app.conversation.list({}))) !== "allowed")
      failures.push("an app running 3 chats could not list them")

    // Revoking it stops everything it left running, not only its session.
    await run.client.apps.revokeCredentials(appId, randomUUID())
    if (!(await runningNow(0)))
      failures.push(
        `after a revoke the app still runs ${JSON.stringify(await activity())}`,
      )
    if (
      !audit().some(
        (record) =>
          record.kind === "app_conversations" &&
          record.appId === appId &&
          record.phase === "stopped",
      )
    )
      failures.push("the apps audit has no record of the revoke stopping its runs")

    // Uninstalling revokes: the open session ends, and the credential
    // signs in no more.
    await run.client.apps.uninstall(appId, randomUUID())
    const after = await refusal(app.conversation.list({}))
    if (after === "allowed")
      failures.push("an uninstalled app's open session still lists")
    const again = await refusal(
      connectApp(run.stack.gateway, INSTANCE, issued.credential).then((client) =>
        client.close(),
      ),
    )
    if (again === "allowed")
      failures.push("an uninstalled app's credential still signs in")
    if (
      !audit().some(
        (record) =>
          record.kind === "app_credential" &&
          record.appId === appId &&
          record.phase === "revoked",
      )
    )
      failures.push("the apps audit has no revoked credential record")
    // Its chats went with it: the same app installed again starts with
    // none.
    if (
      !audit().some(
        (record) =>
          record.kind === "app_conversations" &&
          record.appId === appId &&
          record.phase === "erased",
      )
    )
      failures.push("the apps audit has no record of uninstall deleting the app's chats")
    const journaled = (event) =>
      sessions().filter(
        (record) =>
          record.kind === "session" &&
          record.sessionKind === "app" &&
          record.principalId === principal &&
          record.event === event,
      )
    if (journaled("entered").length === 0)
      failures.push("the session journal has no entered record for the app's socket")
    const denied = new Set(journaled("denied").map((record) => record.method))
    for (const method of ["apps.installed", "conversation.rename", "conversation.delete"])
      if (!denied.has(method))
        failures.push(`the session journal has no denied record for the app's ${method}`)
    if (!(await waitFor(() => journaled("ended").length > 0 || null, 10_000)))
      failures.push("the session journal has no ended record for the app's closed socket")
    await install(appId, ["list"])
    if ((await activity())?.conversations !== 0)
      failures.push(`the app installed again keeps ${JSON.stringify(await activity())}`)
    await run.client.apps.uninstall(appId, randomUUID())
  } finally {
    app.close()
  }
}
