import React, { useEffect, useState } from "react"
import {
  dragCallPill,
  onCallPillPicture,
  pressCallPill,
  recordWindowFailure,
  type CallPicture,
} from "../../../host"
import { recordedWindow } from "../../../diagnostics/recorded-window"
import { useMotionInEffect } from "../../adapters/motion-preference"
import "../../styles.css"
import { CallPill } from "./call-pill"

const recorded = recordedWindow(recordWindowFailure)

function CallPillPage() {
  useMotionInEffect()
  const [picture, setPicture] = useState<CallPicture | null>(null)
  useEffect(() => {
    let stop: (() => void) | null = null
    let stopped = false
    void onCallPillPicture(setPicture).then(
      (unlisten) => (stopped ? unlisten() : (stop = unlisten)),
      (error: unknown) => console.warn("The call pill cannot hear its call", error),
    )
    return () => {
      stopped = true
      stop?.()
    }
  }, [])
  return (
    <div className="call-pill-page" data-surface="call">
      {picture ? (
        <CallPill
          picture={picture}
          onPress={(press) =>
            void pressCallPill(press).catch((error: unknown) =>
              console.warn("The call pill cannot reach its call", error),
            )
          }
          onDrag={() => void dragCallPill().catch(() => {})}
        />
      ) : null}
    </div>
  )
}

const container = document.getElementById("root")
if (!container) throw new Error("missing #root")

recorded.rootIn(container).render(
  <React.StrictMode>
    <CallPillPage />
  </React.StrictMode>,
)
