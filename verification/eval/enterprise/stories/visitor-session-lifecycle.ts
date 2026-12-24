import assert from "node:assert/strict"
import { generateKeyPairSync, randomUUID, sign } from "node:crypto"
import { readFileSync } from "node:fs"
import {
  enterprise,
  enterpriseOf,
  mock,
  person,
  story,
  waitFor,
} from "../../src/index.ts"
import { newChat } from "../../src/client-steps.ts"

type RpcFrameResult = {
  readonly ok: boolean
  readonly payload?: Record<string, unknown>
  readonly error?: { readonly code?: string }
}

type RpcSocket = {
  readonly challenge: Promise<string>
  readonly closed: Promise<void>
  request(method: string, params: Record<string, unknown>): Promise<RpcFrameResult>
  close(): void
}

function pushLenPrefixed(parts: Buffer[], value: string): void {
  const bytes = Buffer.from(value, "utf8")
  const len = Buffer.alloc(2)
  len.writeUInt16BE(bytes.length, 0)
  parts.push(len, bytes)
}

function dialProofBytes(
  origin: string,
  nonceHex: string,
  personId: string,
  offerRevision: number,
): Buffer {
  const parts: Buffer[] = [Buffer.from("nessa-visitor-dial/v1", "utf8")]
  pushLenPrefixed(parts, origin)
  parts.push(Buffer.from(nonceHex, "hex"))
  parts.push(Buffer.from([0x01]))
  pushLenPrefixed(parts, personId)
  const rev = Buffer.alloc(8)
  rev.writeBigUInt64BE(BigInt(offerRevision), 0)
  parts.push(rev)
  return Buffer.concat(parts)
}

async function openRpcSocket(url: string, abort: AbortSignal): Promise<RpcSocket> {
  const socket = new WebSocket(url)
  const pending = new Map<
    string,
    {
      resolve: (value: RpcFrameResult) => void
      reject: (reason: unknown) => void
    }
  >()
  let closedReason: Error | undefined
  let resolveChallenge!: (nonce: string) => void
  let rejectChallenge!: (reason: unknown) => void
  let challengeSettled = false
  const challenge = new Promise<string>((resolve, reject) => {
    resolveChallenge = resolve
    rejectChallenge = reject
  })
  let resolveClosed!: () => void
  const closed = new Promise<void>((resolve) => {
    resolveClosed = resolve
  })

  const failAll = (reason: Error) => {
    if (closedReason) return
    closedReason = reason
    if (!challengeSettled) {
      challengeSettled = true
      rejectChallenge(reason)
    }
    for (const waiter of pending.values()) waiter.reject(reason)
    pending.clear()
    resolveClosed()
  }

  const opened = new Promise<void>((resolve, reject) => {
    socket.addEventListener("open", () => resolve(), { once: true })
    socket.addEventListener(
      "error",
      () => reject(new Error(`websocket failed: ${url}`)),
      {
        once: true,
      },
    )
  })

  socket.addEventListener("message", (event) => {
    const raw = typeof event.data === "string" ? event.data : String(event.data)
    const frame = JSON.parse(raw) as Record<string, unknown>
    if (frame.type === "event" && !challengeSettled) {
      const payload = frame.payload as Record<string, unknown> | undefined
      if (payload && typeof payload.nonce === "string") {
        challengeSettled = true
        resolveChallenge(payload.nonce)
      }
      return
    }
    if (frame.type === "res" && typeof frame.id === "string") {
      const waiter = pending.get(frame.id)
      if (!waiter) return
      pending.delete(frame.id)
      waiter.resolve({
        ok: frame.ok === true,
        payload:
          frame.payload && typeof frame.payload === "object"
            ? (frame.payload as Record<string, unknown>)
            : undefined,
        error:
          frame.error && typeof frame.error === "object"
            ? (frame.error as { readonly code?: string })
            : undefined,
      })
    }
  })

  socket.addEventListener("close", () => {
    failAll(new Error(`websocket closed: ${url}`))
  })
  socket.addEventListener("error", () => {
    failAll(new Error(`websocket error: ${url}`))
  })

  if (abort.aborted) {
    socket.close()
    throw new Error("aborted")
  }
  const onAbort = () => {
    socket.close()
    failAll(new Error("aborted"))
  }
  abort.addEventListener("abort", onAbort, { once: true })

  await opened
  let nextId = 1
  return {
    challenge,
    closed,
    request(method, params) {
      if (closedReason) return Promise.reject(closedReason)
      const id = `req-${nextId++}`
      return new Promise<RpcFrameResult>((resolve, reject) => {
        pending.set(id, { resolve, reject })
        socket.send(JSON.stringify({ type: "req", id, method, params }))
      })
    },
    close() {
      abort.removeEventListener("abort", onAbort)
      if (
        socket.readyState === WebSocket.OPEN ||
        socket.readyState === WebSocket.CONNECTING
      ) {
        socket.close()
      }
      failAll(new Error("closed by caller"))
    },
  }
}

const ROSTER_WARM_UP_ADVANCE_MS = 335_000

export default story(
  {
    rule: "VISIT-006",
    scenario: "visitor-opens-shared-chat",
    needs: [
      "world.local",
      "enterprise.authority",
      "enterprise.link",
      "agent.mock",
      "clock.warp.wall",
      "clock.warp.monotonic",
    ],
    world: {
      gateway: enterprise({ joined: true, secondOrg: true }),
      people: { owner: person({ role: "owner" }) },
      agents: { codex: mock.codex() },
    },
  },
  async ({ world, people, agents, abort }) => {
    const harness = enterpriseOf(world)
    let ownerASocket: RpcSocket | undefined
    let visitorSocket: RpcSocket | undefined
    try {
      assert.ok(harness.secondOrg, "enterprise world includes a second organization")
      const ownerA = await people.owner.client()
      const ownerB = await harness.secondOrg.owner()

      const statusA = await waitFor(
        () => ownerA.organization.getEnterprise(),
        (status) =>
          status.organizations.filter((org) => org.state === "joined").length >= 2,
        abort,
        "org A sees both joined organizations",
      )
      const orgA = statusA.organizations.find((org) => org.yours)
      assert.ok(orgA, "org A identifies itself")

      const statusB = await waitFor(
        () => ownerB.organization.getEnterprise(),
        (status) =>
          status.organizations.filter((org) => org.state === "joined").length >= 2,
        abort,
        "org B sees both joined organizations",
      )
      const orgB = statusB.organizations.find((org) => org.yours)
      assert.ok(orgB, "org B identifies itself")

      const directory = await waitFor(
        () => ownerB.organization.searchEnterprisePeople({ query: "" }),
        (page) =>
          page.items.some((entry) =>
            entry.organizations.some((org) => org.organization === orgA.organizationId),
          ),
        abort,
        "org B directory lists org A person",
      )
      const personA = directory.items.find((entry) =>
        entry.organizations.some((org) => org.organization === orgA.organizationId),
      )
      assert.ok(personA, "org A person is visible in org B directory")

      const conversationId = randomUUID()
      await newChat(ownerB, { sessionId: conversationId, agent: agents.codex.kind })
      const resource = { kind: "session" as const, id: conversationId }
      const subject = {
        kind: "person" as const,
        id: personA.person,
        organizationId: orgA.organizationId,
      }

      const granted = await ownerB.sharing.setShare(
        { resource, subject, access: "use" },
        { requestId: `${conversationId}-grant` },
      )
      assert.equal(granted.applied, true, "cross-org enterprise share grant commits")

      const listed = await ownerB.sharing.listShares({ resource })
      assert.ok(
        listed.items.some(
          (share) =>
            share.subject.id === subject.id &&
            share.subject.organizationId === subject.organizationId,
        ),
        "cross-org share appears in resource share list",
      )

      await world.clock.warp("wall", ROSTER_WARM_UP_ADVANCE_MS)
      await world.clock.warp("monotonic", ROSTER_WARM_UP_ADVANCE_MS)

      await waitFor(
        () => ownerA.organization.getEnterprise(),
        (status) => status.view.fresh && status.view.issuedAtMs > statusA.view.issuedAtMs,
        abort,
        "org A refreshes enterprise view past warm-up",
      )
      await waitFor(
        () => ownerB.organization.getEnterprise(),
        (status) => status.view.fresh && status.view.issuedAtMs > statusB.view.issuedAtMs,
        abort,
        "org B refreshes enterprise view past warm-up",
      )

      const { publicKey, privateKey } = generateKeyPairSync("ed25519")
      const windowKey = publicKey
        .export({ type: "spki", format: "der" })
        .subarray(-32)
        .toString("hex")

      assert.ok(world.gateway, "enterprise world exposes org A gateway")
      ownerASocket = await openRpcSocket(
        `${world.gateway.url.replace(/^http/, "ws")}/connection`,
        abort,
      )
      const ownerNonce = await ownerASocket.challenge
      const ownerAuth = await ownerASocket.request("connection.authenticate", {
        minVersion: 1,
        maxVersion: 1,
        nonce: ownerNonce,
        credential: readFileSync(world.gateway.ownerTokenFile, "utf8").trim(),
        client: { id: "eval-visitor-vouch" },
        surface: { kind: "panel", instance: "eval-visitor-vouch" },
      })
      assert.equal(ownerAuth.ok, true, "org A owner authenticates for visitors.attest")

      const vouchRes = await ownerASocket.request("visitors.attest", {
        toward: orgB.organizationId,
        windowKey,
      })
      assert.equal(
        vouchRes.ok,
        true,
        `org A vouches visitor statement toward org B (got ${JSON.stringify(vouchRes)})`,
      )
      const statement = String(vouchRes.payload?.statement ?? "")
      const origin = String(vouchRes.payload?.origin ?? "")
      assert.ok(statement.length > 0, "visitor statement is non-empty")

      visitorSocket = await openRpcSocket(
        `${harness.secondOrg.url.replace(/^http/, "ws")}/visitor/session`,
        abort,
      )
      const visitorNonce = await visitorSocket.challenge
      const offerRevision = 1
      const proofMessage = dialProofBytes(
        origin,
        visitorNonce,
        personA.person,
        offerRevision,
      )
      const signature = sign(null, proofMessage, privateKey).toString("hex")

      const proveRes = await visitorSocket.request("visitor.prove", {
        windowKey,
        subject: { kind: "person", person: personA.person },
        offerRevision,
        signature,
      })
      assert.equal(
        proveRes.ok,
        true,
        `org B accepts visitor.prove dial proof (got ${JSON.stringify(proveRes)})`,
      )

      const admitRes = await visitorSocket.request("connection.authenticate", {
        credential: statement,
      })
      assert.equal(
        admitRes.ok,
        true,
        `org B admits visitor session (got ${JSON.stringify(admitRes)})`,
      )
      assert.equal(admitRes.payload?.kind, "visitor", "admitted session kind is visitor")

      const receivedRes = await visitorSocket.request("shares.listReceived", {})
      assert.equal(receivedRes.ok, true, "visitor reads shares.listReceived")
      const receivedShares = Array.isArray(receivedRes.payload?.shares)
        ? (receivedRes.payload.shares as Array<Record<string, unknown>>)
        : []
      assert.ok(
        receivedShares.some((share) => {
          const res = share.resource as Record<string, unknown> | undefined
          return res?.kind === "conversation" && res?.id === conversationId
        }),
        "shared conversation appears in visitor shares.listReceived",
      )

      const readRes = await visitorSocket.request("sessions.get", {
        sessionId: conversationId,
      })
      assert.equal(readRes.ok, true, "visitor reads shared conversation")

      const sendRes = await visitorSocket.request("sessions.send", {
        sessionId: conversationId,
        requestId: `${conversationId}-visitor-send`,
        turnId: randomUUID(),
        text: "hello from visitor",
        attachments: [],
        files: [],
      })
      assert.equal(sendRes.ok, true, "visitor sends message in shared conversation")

      const revoked = await ownerB.sharing.revokeShare(
        { resource, subject },
        { requestId: `${conversationId}-revoke` },
      )
      assert.equal(revoked.applied, true, "cross-org enterprise share revoke commits")

      let postRevokeAccessAllowed = false
      try {
        const afterRevoke = await visitorSocket.request("sessions.get", {
          sessionId: conversationId,
        })
        postRevokeAccessAllowed = afterRevoke.ok
      } catch {
        postRevokeAccessAllowed = false
      }
      assert.equal(
        postRevokeAccessAllowed,
        false,
        "visitor access ends after cross-org share revocation",
      )
    } finally {
      visitorSocket?.close()
      ownerASocket?.close()
      await harness.calm()
    }
  },
)
