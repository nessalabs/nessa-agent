import { VoicePlace } from "@nessa/client/internal"
import { desktopEventBus } from "../../adapters/desktop-event-bus"
import { currentWorkspaceLayout } from "../../adapters/workspace-layout-preference"
import { parseBrowserInput } from "../../browser/browser-address"
import { searchEnginePreference, templateOf } from "../../browser/search-engine"
import { issuesActions } from "../../issues"
import { projectLanding } from "../../issues/adapters/store/link-landing"
import { openLibrary } from "../../library/open-library"
import { openSettings, openSettingsAbout } from "../../settings"
import type { DesktopStore } from "../../store"
import { openPlace } from "../../workspace/adapters/open-place"
import { showContent } from "../../workspace/adapters/store/commands"
import { panelLanding } from "../../workspace/adapters/store/link-commands"
import type { VoiceWindow, WindowActAnswer } from "../application/ports"

function pageAt(address: string): string | null {
  const parsed = parseBrowserInput(address, templateOf(searchEnginePreference.current()))
  if (parsed.kind === "invalid") return null
  return parsed.kind === "empty" ? "" : parsed.url
}

export function windowActs(
  store: Pick<DesktopStore, "dispatch" | "getState">,
): VoiceWindow {
  const showWorkspace = () => {
    desktopEventBus.emit("show-workspace")
    store.dispatch(showContent({ content: "panes" }))
  }
  const showList = (
    list: typeof issuesActions.allShown | typeof issuesActions.projectsListShown,
  ): WindowActAnswer => {
    if (currentWorkspaceLayout() !== "issues") return "not_available"
    showWorkspace()
    store.dispatch(list())
    return "opened"
  }
  const open: Readonly<
    Record<VoicePlace, (about: string) => WindowActAnswer | Promise<WindowActAnswer>>
  > = {
    [VoicePlace.Tasks]: () => showList(issuesActions.allShown),
    [VoicePlace.Projects]: () => showList(issuesActions.projectsListShown),
    [VoicePlace.Library]: () => {
      showWorkspace()
      openLibrary()
      return "opened"
    },
    [VoicePlace.Devices]: () => {
      showWorkspace()
      openPlace("devices")
      return "opened"
    },
    [VoicePlace.Settings]: async (about) => {
      if (about !== "")
        return (await openSettingsAbout(about)) ? "opened" : "nothing_found"
      openSettings()
      return "opened"
    },
  }
  return {
    openBrowserTab(address) {
      const url = pageAt(address)
      if (url === null) return "not_an_address"
      const landing =
        currentWorkspaceLayout() === "issues" ? projectLanding : panelLanding
      if (!landing.offered(store.getState())) return "not_available"
      showWorkspace()
      const page = { url, private: false, sessionId: null }
      return store.dispatch(landing.open(page)) === null ? "not_available" : "opened"
    },
    openPlace: async (place, about) => open[place](about),
  }
}
