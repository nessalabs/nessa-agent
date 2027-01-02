import "../protocol/product-shapes-at-once.js"
import { expect, it } from "vitest"
import { checkedAnswer } from "../protocol/answer-rules.js"
import { checkedRequests } from "./checked-requests.js"

it("[GROUPS-007|test|as-it-was-sent] holds an answer to what was sent, whatever the caller did since", async () => {
  let arrive = (_answer: unknown) => {}
  const requests = checkedRequests(
    { request: () => new Promise((resolve) => (arrive = resolve)) },
    checkedAnswer,
  )
  const params = { agent: "claude", enabled: true, requestId: "r" }
  const changed = requests.request("agents.setNativeHooks", params)
  params.agent = "codex"
  const answer = { agent: "claude", enabled: true, requestId: "r" }
  arrive(answer)
  await expect(changed).resolves.toEqual(answer)
})
