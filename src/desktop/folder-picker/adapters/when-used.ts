import type { MachineFoldersSource } from "../application/ports"

export function machineFoldersWhenUsed(
  load: () => Promise<MachineFoldersSource>,
): MachineFoldersSource {
  let loading: Promise<MachineFoldersSource> | undefined
  const source = () =>
    (loading ??= load().catch((cause: unknown) => {
      loading = undefined
      throw cause
    }))
  const refused = () => ({ ok: false, why: "unanswered" }) as const
  return {
    places: (machineId) => source().then((from) => from.places(machineId), refused),
    list: (machineId, path) =>
      source().then((from) => from.list(machineId, path), refused),
    search: (machineId, path, words) =>
      source().then((from) => from.search(machineId, path, words), refused),
    create: (machineId, path, name) =>
      source().then((from) => from.create(machineId, path, name), refused),
  }
}
