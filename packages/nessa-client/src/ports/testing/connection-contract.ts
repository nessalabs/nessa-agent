import { describe, expect, it } from "vitest"
import type { Connection, Link, SendNews } from "../connection.js"

export type ConnectionHarness = () => {
  connection: Connection
  down(): Promise<void>
  up(): Promise<void>
  close(): void
  answer(runId: string, payload: unknown): void
  say(event: string, payload: unknown): void
}

function senderOf(link: Link) {
  if (link.status !== "connected") throw new Error(`the connection is ${link.status}`)
  return link.sender
}

export type LastingHarness = () => Pick<
  ReturnType<ConnectionHarness>,
  "connection" | "close" | "answer"
>

export function lastingConnectionContract(name: string, make: LastingHarness): void {
  describe(`${name} keeps what holds for every connection`, () => {
    it("shows whether it is up or closed for good", () => {
      const { connection, close } = make()
      expect(connection.look().status).toBe("connected")
      close()
      expect(connection.look()).toEqual({ status: "closed" })
    })

    it("counts each registration of one handler", () => {
      const { connection, close } = make()
      let told = 0
      const handler = () => {
        told += 1
      }
      connection.onChange(handler)
      connection.onChange(handler)
      connection.onChange(handler)()
      close()
      expect(told).toBe(2)
    })

    it("shows the new state to a handler it tells", () => {
      const { connection, close } = make()
      const seen: string[] = []
      connection.onChange(() => seen.push(connection.look().status))
      close()
      expect(seen).toEqual(["closed"])
      connection.onChange(() => seen.push("told after closing"))
      close()
      expect(seen).toEqual(["closed"])
    })

    it("tells each send once, under a run ID of its own", () => {
      const { connection, answer } = make()
      const sender = senderOf(connection.look())
      const heard: [string, SendNews["type"]][] = []
      const first = sender.send("a", {}, ({ type }) => heard.push(["first", type]))
      const second = sender.send("b", {}, ({ type }) => heard.push(["second", type]))
      expect(first.runId).not.toBe(second.runId)
      answer(second.runId, {})
      answer(second.runId, {})
      answer(first.runId, {})
      expect(heard).toEqual([
        ["second", "answered"],
        ["first", "answered"],
      ])
    })

    it("tells a send its first news only, whichever comes first", () => {
      const { connection, answer, close } = make()
      const sender = senderOf(connection.look())
      const heard: string[] = []
      const first = sender.send("a", {}, ({ type }) => heard.push(`first ${type}`))
      const second = sender.send("b", {}, ({ type }) => heard.push(`second ${type}`))
      answer(first.runId, {})
      close()
      answer(second.runId, {})
      expect(heard).toEqual(["first answered", "second lost"])
    })

    it("tells a send after closing that it was not sent", () => {
      const { connection, close } = make()
      const sender = senderOf(connection.look())
      close()
      const heard: SendNews[] = []
      sender.send("a", {}, (news) => heard.push(news))
      expect(heard).toMatchObject([{ type: "not_sent", reason: "not_connected" }])
    })

    it("tells nothing about a send that was forgotten, answered or closed", () => {
      const { connection, answer, close } = make()
      const heard: string[] = []
      const sender = senderOf(connection.look())
      const hear = ({ type }: SendNews) => heard.push(type)
      const answered = sender.send("a", {}, hear)
      const closed = sender.send("b", {}, hear)
      answered.forget()
      closed.forget()
      answer(answered.runId, {})
      close()
      expect(heard).toEqual([])
    })
  })
}

export function connectionContract(name: string, make: ConnectionHarness): void {
  lastingConnectionContract(name, make)
  describe(`${name} keeps the connection's contract`, () => {
    it("shows whether it is up, down or closed for good", async () => {
      const { connection, down, up, close } = make()
      expect(connection.look().status).toBe("connected")
      await down()
      expect(connection.look().status).toBe("not_connected")
      await up()
      expect(connection.look().status).toBe("connected")
      close()
      expect(connection.look()).toEqual({ status: "closed" })
    })

    it("counts each registration of one handler, and stops each once", async () => {
      const { connection, down, up } = make()
      let told = 0
      const handler = () => {
        told += 1
      }
      const first = connection.onChange(handler)
      const second = connection.onChange(handler)
      await down()
      const both = told
      expect(both).toBeGreaterThanOrEqual(2)
      first()
      first()
      await up()
      expect(told).toBeGreaterThan(both)
      const one = told
      second()
      await down()
      expect(told).toBe(one)
    })

    it("keeps one sender while it stays up, and has another after it was down", async () => {
      const { connection, down, up } = make()
      const sender = senderOf(connection.look())
      expect(senderOf(connection.look())).toBe(sender)
      await down()
      await up()
      expect(senderOf(connection.look())).not.toBe(sender)
    })

    it("tells an event to who listens for it, in order, also after it was down", async () => {
      const { connection, down, up, say } = make()
      const heard: unknown[] = []
      const stop = connection.onEvent("a", (payload) => heard.push(payload))
      say("a", 1)
      say("b", 2)
      say("a", 3)
      await down()
      await up()
      say("a", 4)
      stop()
      say("a", 5)
      expect(heard).toEqual([1, 3, 4])
    })

    it("tells nothing about a send that was forgotten", async () => {
      const { connection, answer, down } = make()
      const heard: string[] = []
      const sent = senderOf(connection.look()).send("a", {}, ({ type }) =>
        heard.push(type),
      )
      sent.forget()
      answer(sent.runId, {})
      await down()
      expect(heard).toEqual([])
    })

    it("tells every open send that the connection was lost, and no answer after", async () => {
      const { connection, answer, down } = make()
      const sender = senderOf(connection.look())
      const heard: string[] = []
      const first = sender.send("a", {}, ({ type }) => heard.push(type))
      sender.send("b", {}, ({ type }) => heard.push(type))
      await down()
      answer(first.runId, {})
      expect(heard).toEqual(["lost", "lost"])
    })
  })
}
