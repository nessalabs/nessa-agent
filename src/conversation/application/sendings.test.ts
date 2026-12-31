import { expect, it, vi } from "vitest"
import { cardOf, sendingSaid, type SendingEnded } from "../model/sending"
import { createSendings } from "./sendings"

const text = {
  sessionId: "session",
  viewId: "view",
  version: "1.0",
  text: "Running late",
}

it("[CHATVIEW-044|test|one-press-one-text] sends a text once however often it is pressed", async () => {
  let answer = (_: SendingEnded) => {}
  const send = vi.fn(
    () => new Promise<SendingEnded>((resolve) => void (answer = resolve)),
  )
  const sendings = createSendings(send)
  const told = vi.fn()
  sendings.subscribe(told)
  const first = sendings.send(text)
  expect(sendings.of(cardOf(text))).toEqual({ kind: "sending" })
  expect(await sendings.send(text)).toEqual({ kind: "sending" })
  answer({ kind: "sent", text: "Running late" })
  expect(await first).toEqual({ kind: "sent", text: "Running late" })
  expect(await sendings.send(text)).toEqual({ kind: "sent", text: "Running late" })
  expect(send).toHaveBeenCalledTimes(1)
  expect(told).toHaveBeenCalledTimes(2)
})

it("[CHATVIEW-044|test|not-sent] says what stood in the way, and asks again for the same card", async () => {
  const send = vi
    .fn()
    .mockResolvedValueOnce({ kind: "notSent", why: "refused" })
    .mockRejectedValueOnce(new Error("away"))
    .mockResolvedValueOnce({ kind: "sent", text: "Running late" })
  const sendings = createSendings(send)
  const refused = await sendings.send(text)
  expect(sendingSaid(refused)).toMatch(/^Not sent. Allow Automation/)
  const unsure = await sendings.send(text)
  expect(sendingSaid(unsure)).toMatch(/Check Messages/)
  expect(await sendings.send(text)).toEqual({ kind: "sent", text: "Running late" })
  expect(send).toHaveBeenLastCalledWith(text)
  expect(sendingSaid(sendings.of(cardOf(text)))).toMatch(/^Sent/)
})
