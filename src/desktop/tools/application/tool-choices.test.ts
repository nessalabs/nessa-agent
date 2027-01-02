import { expect, it, vi } from "vitest"
import type { ProjectTools } from "@nessa/client/internal"
import { sampleTools } from "../adapters/sample-tools"
import type { ToolsSource } from "./ports"
import { toolChoices } from "./tool-choices"

const never = () => () => {}

it("[PROJTOOLS-003|test|not-read-yet] reads again when the gateway that was away answers", async () => {
  const kept = sampleTools()
  let isAway = true
  const source: ToolsSource = {
    ...kept,
    read: (place) => (isAway ? Promise.reject(new Error("away")) : kept.read(place)),
  }
  const runs = new Map<string, () => void>()
  const choices = toolChoices(source, (gatewayId, run) => {
    runs.set(gatewayId, run)
    return () => void runs.delete(gatewayId)
  })
  const at = choices.at("box", "shop")
  const stop = at.subscribe(() => {})
  await expect(at.read()).rejects.toThrow("away")
  expect(at.snapshot()).toBeUndefined()
  isAway = false
  runs.get("box")?.()
  await vi.waitFor(() => expect(at.snapshot()?.effective.services).toBe("helps"))
  stop()
  expect(runs.size).toBe(0)
})

it("[PROJTOOLS-008|test|an-older-answer] keeps the newest choice when an older answer comes late", async () => {
  const kept = sampleTools()
  const gates: (() => void)[] = []
  const slow: ToolsSource = {
    ...kept,
    read: async (place) => {
      const told = await kept.read(place)
      await new Promise<void>((open) => gates.push(open))
      return told
    },
  }
  const at = toolChoices(slow, never).at("local", "shop")
  const stop = at.subscribe(() => {})
  await vi.waitFor(() => expect(gates).toHaveLength(1))
  const chosen = at.choose("keys", "off")
  gates[0]?.()
  await chosen
  expect(at.snapshot()?.effective.keys).toBe("off")
  stop()
})

it("[PROJTOOLS-008|test|the-page] reads a project that shows again when the usual choice changes", async () => {
  const choices = toolChoices(sampleTools(), never)
  const project = choices.at("local", "shop")
  const other = vi.fn()
  const stop = [project.subscribe(other), choices.at("box", "shop").subscribe(() => {})]
  await vi.waitFor(() => expect(project.snapshot()?.effective.api).toBe("helps"))
  await choices.at("local").choose("api", "always")
  await vi.waitFor(() => expect(project.snapshot()?.effective.api).toBe("always"))
  await choices.letSuggest("local", false)
  await vi.waitFor(() => expect(project.snapshot()?.suggestions).toBe(false))
  for (const each of stop) each()
})

it("asks again after an answer that never came, and when the window gets attention", async () => {
  let attention = () => {}
  const kept = sampleTools()
  const read = vi
    .fn<(place: Parameters<ToolsSource["read"]>[0]) => Promise<ProjectTools>>(kept.read)
    .mockRejectedValueOnce(new Error("away"))
  const stopped = vi.fn()
  const at = toolChoices({ ...kept, read }, (_, run) => {
    attention = run
    return stopped
  }).at("local")
  const stop = at.subscribe(() => {})
  await vi.waitFor(() => expect(read).toHaveBeenCalledTimes(1))
  expect(at.snapshot()).toBeUndefined()
  attention()
  await vi.waitFor(() => expect(at.snapshot()?.suggestions).toBe(true))
  stop()
  expect(stopped).toHaveBeenCalledTimes(1)
})
