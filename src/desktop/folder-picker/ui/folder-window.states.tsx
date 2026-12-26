import type { Feature, State } from "@nessalabs/lightbox"
import type { MachineFoldersSource } from "../application/ports"
import {
  sampleBox,
  sampleMachineFolders,
  sampleMachines,
  type SampleFolder,
} from "../testing"
import type { PickerMachine } from "../model/picker-machines"
import FolderWindow from "./folder-window"

export default {
  title: "Shared/Folder window",
  about:
    "Choosing a folder on a computer: the usual places, columns, a cloud machine, a folder with a great many things in it, one that can't be opened, and a computer that doesn't answer.",
  widths: [1280, 700],
} satisfies Feature

const now = Date.UTC(2026, 11, 26, 20)

const machines: readonly [PickerMachine, PickerMachine] = [
  { machineId: "local", name: "This Mac", about: "This computer", cloud: false },
  { machineId: "boat", name: "Boat", about: "Your cloud computer", cloud: true },
]

const projects = [
  { name: "Desktop app", path: "/Users/saurav/code/desktop-app" },
  { name: "Support agent", path: "/Users/saurav/code/support-agent" },
]

function choosing({
  source = sampleMachineFolders({ now }),
  start = { machineId: "local", path: "/Users/saurav/code" },
  asks,
}: {
  source?: MachineFoldersSource
  start?: { machineId: string; path?: string }
  asks?: string
} = {}): State {
  return {
    render: () => (
      <div style={{ height: 680 }}>
        <FolderWindow
          source={source}
          machines={machines}
          projects={(id) => (id === "local" ? projects : [])}
          start={start}
          asks={asks}
          now={now}
          onChoose={() => {}}
          onCancel={() => {}}
        />
      </div>
    ),
  }
}

const crowded: SampleFolder = Object.fromEntries(
  Array.from({ length: 300 }, (_, at) => [
    `run-${String(at).padStart(4, "0")}-with-a-name-too-long-for-one-column`,
    {},
  ]),
)

export const Opened = choosing()

export const Asked = choosing({ asks: "Where is the code this should get faster?" })

export const Cloud = choosing({ start: { machineId: "boat" } })

export const Crowded = choosing({
  source: sampleMachineFolders({
    now,
    machine: (id) =>
      id === "local"
        ? {
            home: "/Users/saurav",
            files: { ...sampleMachines.local?.files, runs: crowded },
          }
        : sampleBox,
  }),
  start: { machineId: "local", path: "/Users/saurav/runs" },
})

export const Closed = choosing({
  start: { machineId: "local", path: "/Users/saurav/Documents/Taxes" },
})

export const Unanswered = choosing({
  source: sampleMachineFolders({ machine: () => undefined }),
  start: { machineId: "local" },
})
