import type { DefinitionRuns } from "../model/definition"
import { mainFile, type Saved } from "../model/definition"
import type { Changed, DefinitionsGateway, ToSave } from "./ports"

export async function saveAndUse(
  gateway: Pick<DefinitionsGateway, "save" | "use">,
  item: Pick<Saved, "kind" | "name" | "inUse">,
  what: ToSave,
): Promise<Changed> {
  const saved = await gateway.save(item, what)
  if (!saved.ok || saved.now.inUse === saved.now.version) return saved
  return gateway.use(item, saved.now.version, item.inUse)
}

export const runWith = (
  gateway: Pick<DefinitionsGateway, "save" | "use">,
  agent: Saved,
  runs: DefinitionRuns,
  note: string,
): Promise<Changed> =>
  saveAndUse(gateway, agent, {
    files: [{ path: mainFile("agent") }],
    baseVersion: agent.inUse,
    ifLatest: agent.latest,
    note,
    runs,
  })
