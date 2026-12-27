import {
  MachineEntryKind,
  refusalCode,
  type ClientGroups,
  type MachineEntry,
} from "@nessa/client/internal"
import type { Answered, MachineFoldersSource } from "../../application/ports"
import type { FolderEntry, FolderRefusal } from "../../model/folder-view"

export const mostListed = 5_000

function whyOf(cause: unknown): FolderRefusal {
  switch (refusalCode(cause)) {
    case "path_not_found":
      return "gone"
    case "not_a_folder":
    case "invalid_request":
      return "notAFolder"
    case "folder_denied":
    case "not_allowed":
      return "denied"
    case "folder_exists":
      return "taken"
    case "folder_name_refused":
      return "nameRefused"
    case "not_supported":
      return "notSupported"
    default:
      return "unanswered"
  }
}

const entryOf = ({
  name,
  path,
  kind,
  repository,
  changedAtMs,
}: MachineEntry): FolderEntry => ({
  name,
  path,
  folder: kind === MachineEntryKind.Folder,
  repository,
  ...(changedAtMs === undefined ? {} : { changedAtMs }),
})

export function gatewayMachineFolders(
  clientOf: (machineId: string) => Promise<Pick<ClientGroups, "machines">>,
  newId: () => string,
): MachineFoldersSource {
  const unanswered = new Map<string, string>()
  const ask = async <Value>(
    machineId: string,
    call: (machines: ClientGroups["machines"]) => Promise<Value>,
  ): Promise<Answered<Value>> => {
    try {
      return { ok: true, value: await call((await clientOf(machineId)).machines) }
    } catch (cause) {
      return { ok: false, why: whyOf(cause) }
    }
  }
  return {
    places: (machineId) =>
      ask(
        machineId,
        async (machines) => (await machines.listMachineFolderPlaces()).items,
      ),
    list: (machineId, path) =>
      ask(machineId, async (machines) => {
        const first = await machines.listMachineFolders({ path })
        const entries = first.items.map(entryOf)
        let after = first.next
        while (after !== undefined && entries.length < mostListed) {
          const page = await machines.listMachineFolders({ path, after })
          entries.push(...page.items.map(entryOf))
          after = page.next
        }
        return {
          path: first.path,
          entries,
          more: after !== undefined,
        }
      }),
    search: (machineId, path, words) =>
      ask(machineId, async (machines) => {
        const { items, truncated } = await machines.searchMachineFolder({ path, words })
        return { entries: items.map(entryOf), more: truncated }
      }),
    create: async (machineId, path, name) => {
      const wanted = JSON.stringify([machineId, path, name])
      const requestId = unanswered.get(wanted) ?? newId()
      const made = await ask(machineId, async (machines) =>
        entryOf(await machines.createMachineFolder({ path, name }, { requestId })),
      )
      if (!made.ok && made.why === "unanswered") unanswered.set(wanted, requestId)
      else unanswered.delete(wanted)
      return made
    },
  }
}
