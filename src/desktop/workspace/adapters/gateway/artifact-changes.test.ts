import { describe, expect, it, vi } from "vitest"
import { following, Refusal, type ArtifactsFollowed } from "@nessa/client/internal"
import { FakeFollowGateway } from "../../../../../packages/nessa-client/src/ports/follow-link-fake"
import { artifactIn } from "../../testing"
import { type ArtifactChange } from "../../model/artifacts"
import { qualifyEntityId } from "../../model/gateway-id"
import {
  artifactChangeHub,
  longestFollowWaitMs,
  type ArtifactFollowClient,
} from "./artifact-changes"

const conversationId = "6f0c3c1e-6a8f-4f4e-9b38-1c5f1b0a2d11"
const artifactId = "a".repeat(32)

type Link = FakeFollowGateway<ArtifactsFollowed, unknown>

const refused = (code: string) =>
  new Refusal("artifacts.follow", code, "no", { message: code, listed: true })

function gateway() {
  const opened: { artifactId: string; conversationId?: string; link: Link }[] = []
  const waits: { ms: number; run: () => void }[] = []
  let answer: (link: Link) => void = (link) => stands(link, 1)
  const connect = (): ArtifactFollowClient => ({
    artifacts: {
      follow: (followed, { sessionId: through, ...options } = {}) => {
        const link: Link = new FakeFollowGateway()
        link.whenOpened = () => queueMicrotask(() => answer(link))
        opened.push({ artifactId: followed, conversationId: through, link })
        return following(link, { after: () => () => undefined, chance: () => 0 }, options)
      },
    },
  })
  let client = connect()
  const hub = artifactChangeHub({
    clientOf: async () => client,
    after: (ms, run) => {
      const wait = { ms, run }
      waits.push(wait)
      return () => void waits.splice(waits.indexOf(wait), 1)
    },
    retryMs: 1_000,
  })
  return {
    hub,
    opened,
    waits,
    answers: (next: (link: Link) => void) => {
      answer = next
    },
    passWait: () => waits.shift()?.run(),
    reconnect: () => {
      client = connect()
    },
  }
}

const stands = (link: Link, change: number) =>
  link.tell({ whole: true, change: { version: 1, revision: change } })
const refuses = (code: string) => (link: Link) =>
  link.end({ again: false, refusal: refused(code) })
const settle = () => new Promise<void>((resolve) => setTimeout(resolve, 0))

const alone = { gatewayId: "gw-2", artifactId }

describe("an artifact followed by itself", () => {
  it("[ARTIFACT-023|test|one-follow-for-all-who-look] is followed once for everyone who looks at it, and let go with the last", async () => {
    const { hub, opened } = gateway()
    const first: ArtifactChange[] = []
    const stops = [
      hub.follow(alone, (change) => first.push(change)),
      hub.follow(alone, () => undefined),
    ]
    await vi.waitFor(() =>
      expect(first).toEqual([{ kind: "changed", key: alone, change: 1 }]),
    )
    expect(opened).toHaveLength(1)
    stops[0]?.()
    stops[0]?.()
    await settle()
    expect(opened[0]?.link.served.size).toBe(1)
    stops[1]?.()
    expect(opened[0]?.link.served.size).toBe(0)
    hub.follow(alone, () => undefined)
    await vi.waitFor(() => expect(opened).toHaveLength(2))
  })

  it("[ARTIFACT-023|test|made-in-a-chat] is followed by itself also when it belongs to a chat, which may not be shown", async () => {
    const { hub, opened } = gateway()
    hub.follow(artifactIn(conversationId, artifactId), () => undefined)
    hub.follow({ gatewayId: "local", artifactId }, () => undefined)
    await vi.waitFor(() => expect(opened).toHaveLength(1))
    expect(opened[0]?.artifactId).toBe(artifactId)
  })

  it("[ARTIFACT-023|test|followed-again] is followed again after the connection was lost, waiting longer each time it is refused", async () => {
    const { hub, opened, waits, answers, passWait } = gateway()
    const heard: ArtifactChange[] = []
    const stop = hub.follow(alone, (change) => heard.push(change))
    await vi.waitFor(() => expect(heard).toHaveLength(1))
    answers(refuses("follow_limit_reached"))
    opened[0]?.link.giveUp(new Error("closed"))
    const waited: number[] = []
    for (let turn = 0; turn < 8; turn += 1) {
      await vi.waitFor(() => expect(waits).toHaveLength(1))
      waited.push(waits[0]!.ms)
      passWait()
    }
    expect(waited).toEqual([
      1_000,
      2_000,
      4_000,
      8_000,
      16_000,
      32_000,
      longestFollowWaitMs,
      longestFollowWaitMs,
    ])
    await vi.waitFor(() => expect(waits).toHaveLength(1))
    answers((link) => stands(link, 9))
    passWait()
    await vi.waitFor(() =>
      expect(heard.at(-1)).toEqual({ kind: "changed", key: alone, change: 9 }),
    )
    opened.at(-1)?.link.giveUp(new Error("closed"))
    await vi.waitFor(() => expect(waits.map(({ ms }) => ms)).toEqual([1_000]))
    stop()
    expect(waits).toEqual([])
  })

  it("[ARTIFACT-023|test|refused-and-asked-again] asks again after a refusal, on the same connection or the next, for everyone who looks", async () => {
    const { hub, opened, waits, answers, passWait, reconnect } = gateway()
    const heard: ArtifactChange[] = []
    answers(refuses("not_signed_in"))
    hub.follow(alone, (change) => heard.push(change))
    await vi.waitFor(() => expect(waits.map(({ ms }) => ms)).toEqual([1_000]))
    hub.follow(alone, (change) => heard.push(change))
    reconnect()
    passWait()
    await vi.waitFor(() => expect(waits.map(({ ms }) => ms)).toEqual([2_000]))
    answers((link) => stands(link, 7))
    passWait()
    const change = { kind: "changed", key: alone, change: 7 }
    await vi.waitFor(() => expect(heard).toEqual([change, change]))
    expect(opened).toHaveLength(3)
  })

  it("[ARTIFACT-023|test|left-while-it-connects] leaves nothing waiting when the last one leaves before there is a connection", async () => {
    const waits: (() => void)[] = []
    const opened = vi.fn()
    const arrivals: ((client?: ArtifactFollowClient) => void)[] = []
    const hub = artifactChangeHub({
      clientOf: () =>
        new Promise((resolve, reject) => {
          arrivals.push((client) =>
            client ? resolve(client) : reject(new Error("not reachable")),
          )
        }),
      after: (_, run) => {
        waits.push(run)
        return () => undefined
      },
      retryMs: 1_000,
    })
    const heard = vi.fn()
    hub.follow(alone, heard)()
    hub.follow(alone, heard)()
    arrivals[0]!()
    arrivals[1]!({ artifacts: { follow: opened } })
    await settle()
    expect(waits).toEqual([])
    expect(opened).not.toHaveBeenCalled()
    expect(heard).not.toHaveBeenCalled()
  })

  it("[ARTIFACT-023|test|gone] is not followed again once it is gone or out of reach", async () => {
    const { hub, opened, waits } = gateway()
    const heard: ArtifactChange[] = []
    hub.follow(alone, (change) => heard.push(change))
    await vi.waitFor(() => expect(heard).toHaveLength(1))
    stands(opened[0]!.link, 2)
    await vi.waitFor(() => expect(heard).toHaveLength(2))
    expect(heard.at(-1)).toEqual({ kind: "changed", key: alone, change: 2 })
    refuses("artifact_not_found")(opened[0]!.link)
    await vi.waitFor(() => expect(heard.at(-1)).toEqual({ kind: "removed", key: alone }))
    expect(waits).toEqual([])
  })

  it("[ARTIFACT-023|test|heard-through-its-chat] a guest follows it through the chat that was shared with them", async () => {
    const { hub, opened } = gateway()
    const heard: ArtifactChange[] = []
    const key = artifactIn(qualifyEntityId("guest:k.1", conversationId), artifactId)
    hub.follow(key, (change) => heard.push(change))
    await vi.waitFor(() => expect(heard).toHaveLength(1))
    expect(opened).toMatchObject([{ artifactId, conversationId }])
    stands(opened[0]!.link, 2)
    await vi.waitFor(() => expect(heard).toHaveLength(2))
    expect(heard.at(-1)).toEqual({ kind: "changed", key, change: 2 })
  })

  it("[ARTIFACT-023|test|taken-out-of-its-chat] is followed by itself once its chat no longer has it", async () => {
    const { hub, opened, waits } = gateway()
    const heard: ArtifactChange[] = []
    const key = artifactIn(conversationId, artifactId)
    hub.follow(key, (change) => heard.push(change))
    await vi.waitFor(() => expect(heard).toHaveLength(1))
    refuses("artifact_not_found")(opened[0]!.link)
    await vi.waitFor(() => expect(heard).toHaveLength(2))
    expect(opened.map((follow) => follow.conversationId)).toEqual([
      conversationId,
      undefined,
    ])
    refuses("invalid_request")(opened[1]!.link)
    await vi.waitFor(() => expect(heard.at(-1)).toEqual({ kind: "removed", key }))
    expect(waits).toEqual([])
  })
})
