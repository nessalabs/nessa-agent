import { Suspense, useContext, useState } from "react"
import { loadDevicesView } from "../../devices"
import { lazySurface, SurfaceBoundary } from "../../lazy/lazy-surface"
import { FoundSetting, SettingsPageChosen } from "./settings-controls"

const devicesSurface = lazySurface<{ phonesAsked?: number }>("Devices", loadDevicesView)

export function DevicesTab() {
  const found = useContext(FoundSetting) === "linked-devices"
  const chosen = useContext(SettingsPageChosen)
  const [asked, setAsked] = useState({ found, chosen, times: Number(found) })
  if (asked.found !== found || asked.chosen !== chosen)
    setAsked({ found, chosen, times: asked.times + Number(found) })
  return (
    <SurfaceBoundary place="inline">
      <Suspense fallback={null}>
        <devicesSurface.Surface phonesAsked={asked.times} />
      </Suspense>
    </SurfaceBoundary>
  )
}
