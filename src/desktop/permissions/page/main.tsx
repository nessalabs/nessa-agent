import React, { useEffect, useRef, useState } from "react"
import { createRoot } from "react-dom/client"
import {
  closePermissionGrant,
  dragPermissionGuide,
  onPermissionGuideView,
  type GuideView,
} from "../../../host"
import { useMotionInEffect } from "../../adapters/motion-preference"
import "@fontsource-variable/geist"
import "@fontsource-variable/geist-mono"
import "../../styles.css"
import { dragPicture, pillPicture, type PillPicture } from "../ui/drag-picture"
import { DropTarget, GuideCard } from "../ui/grant-guide"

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
  const pill = useRef<PillPicture | null>(null)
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
          onPress={(chip) => (pill.current = pillPicture(chip))}
          onDrag={(grab) => {
            const picture = pill.current && dragPicture(grab, pill.current)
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

createRoot(container).render(
  <React.StrictMode>
    <GrantPage
      app={appOf(window.location.search)}
      surface={surfaceOf(window.location.search)}
    />
  </React.StrictMode>,
)
