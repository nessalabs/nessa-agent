import type {
  Answered,
  FolderPlaceKind,
  MachineFoldersSource,
} from "../../application/ports"
import type { FolderEntry, FolderRefusal } from "../../model/folder-view"

export interface SampleFolder {
  readonly [name: string]: SampleFolder | "file" | "repository" | "closed"
}

export interface SampleMachine {
  readonly home: string
  readonly files: SampleFolder
}

const day = 86_400_000

const usual: readonly (readonly [FolderPlaceKind, string])[] = [
  ["desktop", "Desktop"],
  ["documents", "Documents"],
  ["downloads", "Downloads"],
]

const repository: SampleFolder = {
  docs: {},
  scripts: {},
  src: { model: {}, startup: {}, ui: {} },
  "package.json": "file",
  "README.md": "file",
}

export const sampleMachines: Readonly<Record<string, SampleMachine>> = {
  local: {
    home: "/Users/saurav",
    files: {
      code: {
        "brand-site": "repository",
        "desktop-app": "repository",
        "home-lab": "repository",
        "support-agent": "repository",
        "workflow-scripts": "repository",
      },
      Desktop: { Screenshots: {}, "Launch notes.md": "file" },
      Documents: { Taxes: "closed", Writing: {}, "Budget.xlsx": "file" },
      Downloads: { "invoice-1204.pdf": "file" },
      Pictures: { "2026": {} },
    },
  },
}

export const sampleBox: SampleMachine = {
  home: "/home/nessa",
  files: {
    code: { "desktop-app": "repository", "support-agent": "repository" },
    datasets: { "tickets-2026": {}, "labels.csv": "file" },
    runs: { "nightly-build": {}, "open-faster": {} },
  },
}

export function sampleMachineFolders({
  machine = (id) => (Object.hasOwn(sampleMachines, id) ? sampleMachines[id] : sampleBox),
  now = 0,
}: {
  readonly machine?: (machineId: string) => SampleMachine | undefined
  readonly now?: number
} = {}): MachineFoldersSource {
  const made = new Map<string, string[]>()

  const refused = (why: FolderRefusal) => ({ ok: false, why }) as const

  const contentsAt = (
    machineId: string,
    path: string,
  ): Answered<readonly FolderEntry[]> => {
    const on = machine(machineId)
    if (!on) return refused("unanswered")
    const parts = path.split("/").filter(Boolean)
    const home = on.home.split("/").filter(Boolean)
    const added = made.get(`${machineId} ${path}`) ?? []
    const isMade = [...made].some(([key, names]) =>
      names.some((name) => `${key}/${name}` === `${machineId} ${path}`),
    )
    let folder: SampleFolder = {}
    if (parts.length < home.length) {
      if (parts.some((part, at) => part !== home[at])) return refused("gone")
      folder = { [home[parts.length] ?? ""]: {} }
    } else if (!isMade) {
      if (home.some((part, at) => part !== parts[at])) return refused("gone")
      folder = on.files
      for (const part of parts.slice(home.length)) {
        const next = Object.hasOwn(folder, part) ? folder[part] : undefined
        if (next === undefined) return refused("gone")
        if (next === "file") return refused("notAFolder")
        if (next === "closed") return refused("denied")
        folder = next === "repository" ? repository : next
      }
    }
    const names = [
      ...Object.entries(folder),
      ...added.map((name) => [name, {}] as const),
    ].sort(([left], [right]) => (left.toLowerCase() < right.toLowerCase() ? -1 : 1))
    return {
      ok: true,
      value: names.map(([name, inside], at) => ({
        name,
        path: `/${[...parts, name].join("/")}`,
        folder: inside !== "file",
        repository: inside === "repository",
        changedAtMs: now - at * day,
      })),
    }
  }

  const below = (
    machineId: string,
    path: string,
    words: string,
  ): readonly FolderEntry[] => {
    const inside = contentsAt(machineId, path)
    if (!inside.ok) return []
    return [
      ...inside.value.filter(({ name }) => name.toLowerCase().includes(words)),
      ...inside.value.flatMap((entry) =>
        entry.folder ? below(machineId, entry.path, words) : [],
      ),
    ]
  }

  return {
    places: async (machineId) => {
      const on = machine(machineId)
      if (!on) return refused("unanswered")
      const name = on.home.split("/").at(-1) ?? on.home
      return {
        ok: true,
        value: [
          { kind: "home", name, path: on.home },
          ...usual
            .filter(([, folder]) => Object.hasOwn(on.files, folder))
            .map(([kind, folder]) => ({
              kind,
              name: folder,
              path: `${on.home}/${folder}`,
            })),
        ],
      }
    },
    list: async (machineId, path) => {
      const inside = contentsAt(machineId, path)
      if (!inside.ok) return inside
      return { ok: true, value: { path, entries: inside.value, more: false } }
    },
    search: async (machineId, path, words) => {
      const found = below(machineId, path, words.trim().toLowerCase())
      return { ok: true, value: { entries: found.slice(0, 60), more: found.length > 60 } }
    },
    create: async (machineId, path, name) => {
      const inside = contentsAt(machineId, path)
      if (!inside.ok) return inside
      if (/^\.|\/|^\s*$/.test(name)) return refused("nameRefused")
      if (inside.value.some((entry) => entry.name.toLowerCase() === name.toLowerCase()))
        return refused("taken")
      const key = `${machineId} ${path}`
      made.set(key, [...(made.get(key) ?? []), name])
      return {
        ok: true,
        value: { name, path: `${path}/${name}`, folder: true, repository: false },
      }
    },
  }
}
