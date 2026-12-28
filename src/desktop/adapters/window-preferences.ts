import { useLayoutEffect } from "react"
import { parseFlag, parseOptIn } from "../model/window-preferences"
import { parsePanel, serializePanel } from "../model/right-panel"
import { storedPreference } from "./stored-preference"

const flag = (key: string, event: string) =>
  storedPreference({
    key: `nessa.desktop.${key}`,
    event: `nessa:${event}`,
    parse: parseFlag,
  })

export const useGreetingPreference = flag("greeting", "desktop-greeting").usePreference
const driftPreference = flag("drifting-light", "desktop-drifting-light")
export const useDriftPreference = driftPreference.usePreference
export const useBesidePreference = flag(
  "cmd-click-beside",
  "desktop-cmd-click-beside",
).usePreference
export const useRunningFirstPreference = flag(
  "running-first",
  "desktop-running-first",
).usePreference

export const pictureInConversationsPreference = flag(
  "picture-in-conversations",
  "desktop-picture-in-conversations",
)
export const usePictureInConversationsPreference =
  pictureInConversationsPreference.usePreference

export const useSubagentsPreview = flag("subagents", "desktop-subagents").usePreference

export function useDriftInEffect(): void {
  const [drift] = useDriftPreference()
  useLayoutEffect(() => {
    document.documentElement.dataset.drift = drift === "on" ? "drifting" : "still"
  }, [drift])
}

export const usePanelPreference = storedPreference({
  key: "nessa.desktop.right-panel",
  event: "nessa:desktop-right-panel",
  parse: parsePanel,
  serialize: serializePanel,
}).usePreference

export const useNewTabRecentsPreference = storedPreference({
  key: "nessa.desktop.new-tab-recents",
  event: "nessa:desktop-new-tab-recents",
  parse: parseOptIn,
}).usePreference
