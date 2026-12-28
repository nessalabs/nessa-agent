import { expect, it, vi } from "vitest"
import { gatewayMachineFolders } from "./machine-folders"

it("[APPPICK-005|unit|lost-answer] asks again as the same request when an answer was lost, and as a new one otherwise", async () => {
  const createMachineFolder = vi.fn()
  let ids = 0
  const source = gatewayMachineFolders(
    async () => ({ machines: { createMachineFolder } }) as never,
    () => `id-${++ids}`,
  )
  const made = { name: "Speed", path: "/code/Speed", kind: "folder", repository: false }
  createMachineFolder.mockRejectedValueOnce(new Error("lost"))
  expect(await source.create("local", "/code", "Speed")).toEqual({
    ok: false,
    why: "unanswered",
  })
  createMachineFolder.mockResolvedValue(made)
  expect(await source.create("local", "/code", "Speed")).toMatchObject({ ok: true })
  await source.create("local", "/code", "Speed")
  expect(createMachineFolder.mock.calls.map(([, options]) => options.requestId)).toEqual([
    "id-1",
    "id-1",
    "id-2",
  ])
})
