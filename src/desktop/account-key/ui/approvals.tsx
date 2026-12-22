import { Suspense, useCallback, useReducer, useState, type ReactNode } from "react"
import { PortalContainerProvider } from "@nessa-ui/react/lib/portal-container"
import { CloudSourcesOf, type CloudSources } from "../../cloud"
import { lazySurface, SurfaceBoundary } from "../../lazy/lazy-surface"
import { askingReplacedReducer, notAsking } from "../model/replaced"
import { ReplacedAsked } from "./replaced-asked"
import "./account-key.css"

export const waitingApprovalsSurface = lazySurface(
  "Approve a computer",
  () => import("./waiting-approvals"),
)

export function AccountKeyApprovals({
  sources,
  children,
}: {
  sources: CloudSources | undefined
  children: ReactNode
}) {
  const [layer, setLayer] = useState<HTMLElement | null>(null)
  const [off, setOff] = useState(false)
  const [isInFront, setIsInFront] = useState(false)
  const [replaced, tellReplaced] = useReducer(askingReplacedReducer, notAsking)
  const asks = useCallback(() => {
    tellReplaced({ type: "opened_elsewhere" })
    return (version: number | undefined) =>
      tellReplaced({ type: "closed_elsewhere", version })
  }, [])
  return (
    <ReplacedAsked.Provider value={asks}>
      {children}
      <div
        ref={setLayer}
        className="account-key-layer"
        aria-live={isInFront ? undefined : "off"}
      />
      {layer && sources?.accountKey && !off ? (
        <PortalContainerProvider container={layer}>
          <CloudSourcesOf sources={sources}>
            <ReplacedAsked.Provider value={unheard}>
              <SurfaceBoundary place="overlay" onClose={() => setOff(true)}>
                <Suspense fallback={null}>
                  <waitingApprovalsSurface.Surface
                    replaced={replaced}
                    tellReplaced={tellReplaced}
                    onInFront={setIsInFront}
                  />
                </Suspense>
              </SurfaceBoundary>
            </ReplacedAsked.Provider>
          </CloudSourcesOf>
        </PortalContainerProvider>
      ) : null}
    </ReplacedAsked.Provider>
  )
}

const unheard = () => () => {}
