import { expect, it } from "vitest"
import machines from "../../../../protocol/product/areas/machines/schema.json"
import published from "./generated/setup-limits.ts?raw"
import { LONGEST_COMMAND_BYTES, MOST_COMMANDS } from "./generated/setup-limits"
import { setupNames, writtenCommands } from "./worktree-setups"

const at = (folder: string) => ({ folder, commands: ["npm ci"], isOn: true })

it("[WTSETUP-008|unit|own-commands] takes one command from each line", () => {
  expect(writtenCommands(" npm ci \r\n\nmake database\n")).toEqual({
    kind: "commands",
    commands: ["npm ci", "make database"],
  })
  expect(writtenCommands(" \n ")).toEqual({ kind: "none" })
  expect(writtenCommands("a\n".repeat(8)).kind).toBe("commands")
  expect(writtenCommands("a\n".repeat(9)).kind).toBe("too-many")
  expect(writtenCommands("a".repeat(1_000)).kind).toBe("commands")
  expect(writtenCommands("é".repeat(501)).kind).toBe("too-long")
})

it("[WTSETUP-008|unit|on-and-off] names folders apart when their last part is the same", () => {
  expect(setupNames([at("/a/web"), at("/b/web"), at("C:\\code\\api"), at("/")])).toEqual([
    "a/web",
    "b/web",
    "api",
    "/",
  ])
})

it("[WTSETUP-008|unit|own-commands] takes its limits from the gateway, and the contract has the same", async () => {
  const { renderSetupLimits } =
    await import("../../../../scripts/generate-worktree-setup-limits.mjs")
  expect(published).toBe(renderSetupLimits())
  const { commands } = machines.$defs.WorktreesSetSetupParams.properties
  expect(commands.maxItems).toBe(MOST_COMMANDS)
  expect(commands.items["x-utf8MaxBytes"]).toBe(LONGEST_COMMAND_BYTES)
})
