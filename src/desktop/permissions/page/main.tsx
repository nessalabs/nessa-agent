import React, { useEffect, useState } from "react"
import {
  closePermissionGrant,
  dragPermissionGuide,
  onPermissionGuideView,
  recordWindowFailure,
  type GuideView,
} from "../../../host"
import { recordedWindow } from "../../../diagnostics/recorded-window"
import { useMotionInEffect } from "../../adapters/motion-preference"
import "@fontsource-variable/geist"
import "@fontsource-variable/geist-mono"
import "../../styles.css"
import { pillPicture } from "../ui/drag-picture"
import { DropTarget, GuideCard } from "../ui/grant-guide"

const recorded = recordedWindow(recordWindowFailure)

type Surface = "guide" | "target"

function surfaceOf(search: string): Surface {
  return new URLSearchParams(search).get("surface") === "target" ? "target" : "guide"
}

function appOf(search: string): string {
  return new URLSearchParams(search).get("app") || "Nessa"
}

function GrantPage({ app, surface }: { app: string; surface: Surface }) {
  useMotionInEffect()
  const [view, setView] = useState<GuideView | null>(null)
  useEffect(() => {
    let stop: (() => void) | null = null
    let stopped = false
    void onPermissionGuideView(setView).then(
      (unlisten) => (stopped ? unlisten() : (stop = unlisten)),
      (error: unknown) =>
        console.warn("The permission guide cannot hear its host", error),
    )
    return () => {
      stopped = true
      stop?.()
    }
  }, [])
  return (
    <div className="grant-page dark" data-surface={surface}>
      {!view?.isPlaced ? null : surface === "target" ? (
        <DropTarget view={view} />
      ) : (
        <GuideCard
          app={app}
          view={view}
          paint={pillPicture}
          onDrag={(picture) => {
            void dragPermissionGuide(picture).then((failure) => {
              if (failure) console.warn("The badge could not be dragged", failure)
            })
          }}
          onClose={() => void closePermissionGrant(null).catch(() => {})}
        />
      )}
    </div>
  )
}

const container = document.getElementById("root")
if (!container) throw new Error("missing #root")

recorded.rootIn(container).render(
  <React.StrictMode>
    <GrantPage
      app={appOf(window.location.search)}
      surface={surfaceOf(window.location.search)}
    />
  </React.StrictMode>,
)
