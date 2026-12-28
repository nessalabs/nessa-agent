import { Suspense, useContext, useMemo, useRef, useState } from "react"
import { MachineFoldersContext } from "../../folder-picker/ui/machine-folders-context"
import { SurfaceBoundary, lazySurface } from "../../lazy/lazy-surface"
import { BoatContext, RentedMachinesContext } from "../../settings/ui/settings-wiring"
import type { FramePicks } from "../adapters/frame-bridge-driver"
import type { AppPick as Ask } from "../model/app-pick"
import type { PickAnswer } from "../model/frame-bridge"

const chooseFolder = lazySurface(
  "Choose a folder",
  () => import("../../folder-picker/ui/choose-folder"),
)
const chooseModel = lazySurface("Choose a model", () => import("./choose-model"))
const connectAccount = lazySurface(
  "Connect an account",
  () => import("../../settings/ui/connect-account"),
)

interface Picking {
  readonly ask: Ask
  readonly answer: (answer: PickAnswer) => void
}

export function useAppPicks() {
  const folders = useContext(MachineFoldersContext) !== undefined
  const [picking, setPicking] = useState<Picking | null>(null)
  const boat = useContext(BoatContext) !== undefined
  const machines = useContext(RentedMachinesContext) !== undefined
  const canPick = useRef<(ask: Ask) => boolean>(() => false)
  canPick.current = (ask) =>
    ask.kind === "folder"
      ? folders
      : ask.kind === "model" || (ask.service === "boat" ? boat : machines)
  const picks = useMemo<FramePicks>(
    () => ({
      ask: (ask, answer) => {
        if (!canPick.current(ask)) return answer({ kind: "refused", code: "unavailable" })
        setPicking({ ask, answer })
      },
      dropped: () => setPicking(null),
    }),
    [],
  )
  const closed = (mine: Picking) => setPicking((now) => (now === mine ? null : now))
  return { picks, picking, closed }
}

export function AppPick({
  picking,
  closed,
}: {
  picking: Picking
  closed: (picking: Picking) => void
}) {
  const { ask, answer } = picking
  const settle = (given: PickAnswer) => {
    closed(picking)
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
        ) : ask.kind === "account" ? (
          <connectAccount.Surface
            service={ask.service}
            onDone={(connected) =>
              settle({
                kind: "picked",
                picked: connected ? { service: ask.service } : null,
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
