import { Suspense, useContext, useMemo, useRef, useState } from "react"
import { MachineFoldersContext } from "../../folder-picker/ui/machine-folders-context"
import { SurfaceBoundary, lazySurface } from "../../lazy/lazy-surface"
import type { FramePicks } from "../adapters/frame-bridge-driver"
import type { AppPick as Ask } from "../model/app-pick"
import type { PickAnswer } from "../model/frame-bridge"

const chooseFolder = lazySurface(
  "Choose a folder",
  () => import("../../folder-picker/ui/choose-folder"),
)
const chooseModel = lazySurface("Choose a model", () => import("./choose-model"))

interface Picking {
  readonly ask: Ask
  readonly answer: (answer: PickAnswer) => void
}

export function useAppPicks() {
  const folders = useContext(MachineFoldersContext) !== undefined
  const [picking, setPicking] = useState<Picking | null>(null)
  const canPick = useRef(folders)
  canPick.current = folders
  const picks = useMemo<FramePicks>(
    () => ({
      ask: (ask, answer) => {
        if (ask.kind === "folder" && !canPick.current)
          return answer({ kind: "refused", code: "unavailable" })
        setPicking({ ask, answer })
      },
      dropped: () => setPicking(null),
    }),
    [],
  )
  return { picks, picking, closed: () => setPicking(null) }
}

export function AppPick({
  picking: { ask, answer },
  closed,
}: {
  picking: Picking
  closed: () => void
}) {
  const settle = (given: PickAnswer) => {
    closed()
    answer(given)
  }
  return (
    <SurfaceBoundary
      place="overlay"
      onClose={() => settle({ kind: "refused", code: "unavailable" })}
    >
      <Suspense fallback={null}>
        {ask.kind === "folder" ? (
          <chooseFolder.Surface
            asks={ask.asks}
            here={ask.here}
            start={ask.start && { machineId: ask.start.machine, path: ask.start.path }}
            onDone={(chosen) =>
              settle({
                kind: "picked",
                picked: chosen && {
                  machine: chosen.machineId,
                  machineName: chosen.machineName,
                  path: chosen.path,
                },
              })
            }
          />
        ) : (
          <chooseModel.Surface
            value={ask.value}
            onDone={(picked) => settle({ kind: "picked", picked })}
          />
        )}
      </Suspense>
    </SurfaceBoundary>
  )
}
