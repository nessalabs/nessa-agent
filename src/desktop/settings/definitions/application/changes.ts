import { mainFile, type DefinitionRuns, type Saved } from "../model/definition"
import type { Changed, ToSave } from "./ports"

export const needsUse = (saved: Changed): saved is Extract<Changed, { ok: true }> =>
  saved.ok && saved.now.inUse !== saved.now.version

export const runningWith = (
  agent: Saved,
  runs: DefinitionRuns,
  note: string,
): ToSave => ({
  files: [{ path: mainFile("agent") }],
  baseVersion: agent.inUse,
  ifLatest: agent.latest,
  note,
  runs,
})
