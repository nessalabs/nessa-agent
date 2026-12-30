import { expect, it } from "vitest"
import { isViewCall, type AgentView } from "../../../conversation"
import { keysOfChat, keysStatus } from "./chat-keys"

const asks = (name: string, change: Partial<AgentView> = {}): AgentView => ({
  viewId: name,
  version: "1.0",
  state: "open",
  kind: "key",
  key: { name, service: "Acme", why: "to test" },
  fallback: name,
  ...change,
})
const saved = (name: string, inSession: boolean) =>
  ({ name, lastFour: "1234", keptIn: "vault", inSession }) as const

it("[CHATSECRET-005|test|asked-had-and-other] sorts keys into asked for, had and other", () => {
  const items = [saved("HAD", true), saved("OTHER", false)]
  const views = [
    asks("HAD"),
    asks("NEW"),
    asks("OTHER"),
    asks("NEW", { viewId: "later" }),
  ]
  const keys = keysOfChat({ items, vaultLocked: false }, views)
  expect(keys.asked.map(({ viewId }) => viewId)).toEqual(["later", "OTHER"])
  expect(keys.has.map(({ name }) => name)).toEqual(["HAD"])
  expect(keys.others.map(({ name }) => name)).toEqual(["OTHER"])
  expect(keysStatus(keys)).toBe("2 asked for")
  expect(keysStatus(keysOfChat(undefined, []))).toBeUndefined()
})

it("[CHATSECRET-002|test|an-answered-ask-asks-no-more] stops asking once answered or ended", () => {
  for (const change of [
    { state: "answered", pressed: "not_now" },
    { state: "ended" },
    { version: "1.1" },
    { version: "2.10" },
  ] as const)
    expect(keysOfChat(undefined, [asks("A", change)]).asked).toEqual([])
  expect(keysOfChat(undefined, [asks("A", { version: "10.0" })]).asked).toHaveLength(1)
})

it("[CHATSECRET-001|test|the-ask-is-its-card] an ask that worked is not listed as a step", () => {
  const mcp = { server: "nessa-secrets", tool: "ask_for_secret" }
  expect(isViewCall({ mcp, status: "completed" })).toBe(true)
  expect(isViewCall({ mcp, status: "failed" })).toBe(false)
  expect(isViewCall({ mcp: { ...mcp, tool: "run_with_secrets" } })).toBe(false)
})
