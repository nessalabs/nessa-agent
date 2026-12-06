import { spawn } from "node:child_process"
import { readFileSync } from "node:fs"
import { connect } from "node:net"
import { randomUUID } from "node:crypto"
import { setTimeout as sleep } from "node:timers/promises"
import { STRESS } from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import {
  exited,
  startLocalGateway,
} from "../../../../scripts/mcp-test-server/local-gateway.mjs"
import { connectClient, scriptedLaunch, waitFor } from "../lib/gateway-stack.mjs"
import { freePort } from "../lib/server.mjs"
import { groupWithPeople, refusal } from "../lib/stress-groups.mjs"
import { prompt, setWindowLinking } from "../lib/stress-shared.mjs"

export const plan = {
  knob: "guestShares",
  needs: ["modelProvider"],
  default: 1,
  what: "a chat on a person's own gateway, shared with a teammate of the organization and offered to them through the organization's gateway, is reached from the teammate's own gateway over the organization's relay: the teammate's reach signs a guest session, dials it on their gateway and opens the bridged session there with their own credential; shared to read they read it and their comment and send are refused, to comment their note is kept and their send refused, to use they drive it; a stopped share refuses their next read, a team share ends for them once they leave the team and the bridge is refreshed, the personal gateway going away shows away and coming back shows it live again, and unlinking the personal gateway from the organization ends the reach",
  after: 341,
}

const LIVE_MS = 90_000

export default async function guestShareStep(run, step, failures) {
  await setWindowLinking(run, true)
  try {
    await guestShare(run, step, failures)
  } finally {
    await setWindowLinking(run, false).catch((error) => {
      failures.push(`linking was not turned back off: ${error.message ?? error}`)
    })
  }
}

async function guestShare(run, step, failures) {
  const group = await groupWithPeople(run, step, "gs")
  const started = []
  let reaches
  try {
    const [owner, teammate] = group.people
    const keys = await owner.client.org.keys()
    const relay = await startRelay(run, keys)
    started.push(relay)
    const personal = await startGateway(run, "guest-share-personal")
    started.push(personal)
    const laptop = await startGateway(run, "guest-share-laptop")
    started.push(laptop)
    await linkTo(personal, owner, keys, relay.address)
    await linkTo(laptop, teammate, keys, relay.address)
    const { gatewayKey } = await personal.client.org.gatewayProof({
      organizationId: keys.organizationId,
      person: owner.principalId,
    })

    const chatId = randomUUID()
    const said = prompt(run, STRESS.reply, step, " guest-share hello")
    await personal.client.conversation.create({
      conversationId: chatId,
      agent: run.stack.agent,
    })
    await personal.client.conversation.submit(
      personal.client.conversation.prepare(chatId, said),
    )
    const resource = { kind: "conversation", id: chatId }
    const person = {
      kind: "person",
      id: teammate.principalId,
      organizationId: keys.organizationId,
    }
    const requestId = (what) => `gs${step.index}-${what}-s${run.knobs.seed}`
    await personal.client.shares.grant({
      requestId: requestId("read"),
      resource,
      subject: person,
      access: "read",
    })
    await owner.client.shares.offer({
      requestId: requestId("offer"),
      gatewayKey,
      subject: { kind: "person", id: teammate.principalId },
      title: "Launch plan",
    })

    const { guestReaches } = await import("@nessa/client")
    const views = new Map()
    reaches = guestReaches({
      org: teammate.client,
      laptop: laptop.client,
      connect: laptop.connect,
      changed: (key, view) => views.set(key, view),
    })
    const readOffers = async () => reaches.read(await teammate.client.shares.offers())
    await readOffers()
    const live = async (what) => {
      const session = await waitFor(
        async () =>
          views.get(gatewayKey)?.shown === "live" ? views.get(gatewayKey).session : null,
        LIVE_MS,
      )
      if (!session)
        failures.push(
          `${what}: the reach shows ${views.get(gatewayKey)?.shown ?? "nothing"}, not live`,
        )
      return session
    }
    let session = await live("the first reach")
    if (!session) return

    const received = await session.shares.received()
    if (!received.shares.some((share) => share.resource.id === chatId))
      failures.push(
        "share.received over the bridge does not list the chat shared with the teammate",
      )
    const read = await waitFor(async () => {
      const view = await session.conversation.read(chatId)
      return view.messages?.length ? view : null
    }, 30_000)
    if (!read) failures.push("the teammate cannot read the shared chat over the bridge")

    const remark = prompt(run, "guest comment", step)
    const noteAtRead = await refusal(
      session.conversation.message(chatId, remark, "record_only"),
    )
    if (noteAtRead === "allowed")
      failures.push("a chat shared to read took the teammate's comment")
    const sendAtRead = await refusal(
      session.conversation.submit(session.conversation.prepare(chatId, remark)),
    )
    if (sendAtRead === "allowed")
      failures.push("a chat shared to read took the teammate's send")

    await personal.client.shares.grant({
      requestId: requestId("comment"),
      resource,
      subject: person,
      access: "comment",
    })
    const noted = await waitFor(
      async () =>
        (await refusal(session.conversation.message(chatId, remark, "record_only"))) ===
        "allowed",
      30_000,
    )
    if (!noted) failures.push("a chat shared to comment refused the teammate's comment")
    const kept = await waitFor(async () => {
      const view = await personal.client.conversation.read(chatId)
      return view.notes?.find((note) => note.text === remark)
    }, 30_000)
    if (!kept)
      failures.push(
        "the teammate's comment is not kept beside the chat on the personal gateway",
      )
    else if (kept.deliveryState !== "recorded")
      failures.push(`the teammate's comment was ${kept.deliveryState}, not recorded`)

    const used = await personal.client.shares.grant({
      requestId: requestId("use"),
      resource,
      subject: person,
      access: "use",
    })
    const driving = prompt(run, STRESS.reply, step, " guest-share drive")
    const drove = await waitFor(async () => {
      const answer = await refusal(
        session.conversation.submit(session.conversation.prepare(chatId, driving)),
      )
      return answer === "allowed" || answer === "forbidden" ? answer : null
    }, 30_000)
    if (run.stack.agent === "codex") {
      if (drove !== "forbidden")
        failures.push(
          `driving a guest chat whose agent runs on a subscription: ${drove}, not forbidden`,
        )
    } else if (drove !== "allowed") {
      failures.push(`a chat shared to use refused the teammate's send: ${drove}`)
    } else {
      const shown = await waitFor(async () => {
        const view = await personal.client.conversation.read(chatId)
        return JSON.stringify(view.messages ?? []).includes(driving)
      }, 60_000)
      if (!shown) failures.push("the teammate's turn never reached the personal gateway")
    }

    await personal.client.shares.revoke({
      requestId: requestId("revoke"),
      resource,
      subject: person,
      expectedRevision: used.revision,
    })
    const stopped = await waitFor(
      async () => (await refusal(session.conversation.read(chatId))) !== "allowed",
      30_000,
    )
    if (!stopped) failures.push("a stopped share still lets the teammate read the chat")

    const team = { kind: "group", id: group.groupId, organizationId: keys.organizationId }
    await personal.client.shares.grant({
      requestId: requestId("team"),
      resource,
      subject: team,
      access: "read",
    })
    const reachedByTeam = await waitFor(
      async () => (await refusal(session.conversation.read(chatId))) === "allowed",
      30_000,
    )
    if (!reachedByTeam)
      failures.push("a chat shared with the teammate's team is not readable by them")
    const { revision } = await group.admin.groups.list()
    await group.admin.groups.removeMember(revision, group.groupId, teammate.membershipId)
    const fresh = await teammate.client.org.attestSession({
      gatewayKey,
      guestKey: (await laptop.client.guest.key()).guestKey,
    })
    await laptop.client.guest.dial({ gatewayKey, statement: fresh.statement })
    const leftTeam = await waitFor(
      async () => (await refusal(session.conversation.read(chatId))) !== "allowed",
      30_000,
    )
    if (!leftTeam)
      failures.push(
        "after leaving the team and a refreshed bridge, the teammate still reads the team's chat",
      )
    const { revision: back } = await group.admin.groups.list()
    await group.admin.groups.addMember(back, group.groupId, teammate.membershipId)

    personal.client.close()
    await personal.gateway.restart("SIGTERM", async () => {
      const away = await waitFor(
        async () => views.get(gatewayKey)?.shown === "away",
        60_000,
      )
      if (!away)
        failures.push(
          `with the personal gateway gone the reach shows ${views.get(gatewayKey)?.shown}, not away`,
        )
    })
    personal.client = await connectClient(personal.gateway, personal.instance)
    session = await live("after the personal gateway came back")

    await personal.client.org.unlink()
    const ended = await waitFor(
      async () => views.get(gatewayKey)?.shown === "ended",
      60_000,
    )
    if (!ended)
      failures.push(
        `after the personal gateway left the organization the reach shows ${views.get(gatewayKey)?.shown}, not ended`,
      )
    await readOffers()
    if (views.get(gatewayKey)?.shown !== "ended")
      failures.push(
        "an offers read that still names the gateway restarted an ended reach",
      )
  } finally {
    await reaches?.stop().catch(() => {})
    for (const each of started.reverse()) await each.close().catch(() => {})
    await group.close()
  }
}

export async function linkTo(gateway, person, keys, relay) {
  const { gatewayKey, proof, provedAtMs } = await gateway.client.org.gatewayProof({
    organizationId: keys.organizationId,
    person: person.principalId,
  })
  const registration = await person.client.org.attestGateway({
    gatewayKey,
    proof,
    provedAtMs,
  })
  await gateway.client.org.link({
    organizationId: keys.organizationId,
    organizationName: keys.organizationName,
    keys: keys.keys,
    registration: registration.statement,
    relay,
  })
}

export async function startGateway(run, instance) {
  const port = await freePort()
  const listen = await freePort()
  const launch = scriptedLaunch(run.stack.agent, { scenario: run.stack.scenario })
  const gateway = await startLocalGateway({
    stage: "ci",
    agent: run.stack.agent,
    port,
    instance,
    agentArgv: launch.command.argv,
    stagedRuntime: launch.command.stagedRuntime,
    semanticArgs: launch.command.semanticArgs,
    model: launch.command.model,
    mcpServers: [],
    signedOut: true,
    native: { enabled: true, listenAddress: `127.0.0.1:${listen}` },
  })
  try {
    const started = {
      gateway,
      instance,
      client: await connectClient(gateway, instance),
      connect: {
        stage: "ci",
        url: `${gateway.url.replace(/^http/, "ws")}/session`,
        role: "surface",
        surface: { kind: "panel", instance: `${instance}-window` },
        client: { id: `${instance}-window`, version: "0.1.0", platform: "node" },
        profile: "product",
        auth: { credential: readFileSync(gateway.token, "utf8").trim() },
      },
      close: async () => {
        started.client.close()
        await gateway.stop()
      },
    }
    return started
  } catch (error) {
    await gateway.stop()
    throw error
  }
}

export async function startRelay(run, keys, address = undefined) {
  address ??= `127.0.0.1:${await freePort()}`
  const relay = spawn(
    run.stack.gateway.executable,
    [
      "relay",
      "serve",
      "--listen",
      address,
      "--org",
      keys.organizationId,
      "--org-keys",
      keys.keys.join(","),
    ],
    { env: run.stack.gateway.environment, stdio: ["ignore", "ignore", "pipe"] },
  )
  let said = ""
  relay.stderr.setEncoding("utf8")
  relay.stderr.on("data", (chunk) => {
    said += chunk
  })
  const [host, port] = address.split(":")
  const listening = await waitFor(
    () =>
      new Promise((resolve) => {
        if (relay.exitCode !== null) return resolve(false)
        const socket = connect(Number(port), host)
        socket.once("connect", () => {
          socket.destroy()
          resolve(true)
        })
        socket.once("error", () => resolve(false))
      }),
    15_000,
  )
  if (!listening) {
    relay.kill("SIGKILL")
    throw new Error(`the org relay never listened: ${said.slice(-400)}`)
  }
  return {
    address,
    close: async () => {
      relay.kill("SIGTERM")
      if (!(await exited(relay, 5_000))) relay.kill("SIGKILL")
      await sleep(0)
    },
  }
}
