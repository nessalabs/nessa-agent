import {
  askSessionId,
  notesArtifactId,
  tripArtifactId,
  tripSessionId,
} from "./sample-ids"
import { mockState, initial, setMock, type MockState } from "./model"
import { scenes, type Place } from "./scenes"

export interface WindowHands {
  readonly openArtifact: (sessionId: string, artifactId: string) => void
  readonly closeView: () => void
  readonly openChat: (sessionId: string) => void
  readonly askDelete: (sessionId: string | null) => void
  readonly openSettings: (page: string) => void
  readonly showLibrary: () => void
  readonly leaveLibrary: () => void
  readonly closeSettings: () => void
  readonly showApp: (appId: string) => void
}

let hands: WindowHands | undefined

export function openMountedApp(appId: string) {
  hands?.closeSettings()
  hands?.showApp(appId)
}

function go(place: Place) {
  if (!hands) return
  hands.askDelete(null)
  if (place !== "settings") hands.closeSettings()
  if (place === "library") {
    hands.closeView()
    hands.showLibrary()
  } else hands.leaveLibrary()
  if (place === "chat" || place === "agent-ask" || place === "delete-chat")
    hands.closeView()
  if (place === "chat" || place === "delete-chat") hands.openChat(tripSessionId)
  if (place === "delete-chat") hands.askDelete(tripSessionId)
  if (place === "agent-ask") hands.openChat(askSessionId)
  if (place === "app") hands.openArtifact(tripSessionId, tripArtifactId)
  if (place === "doc") hands.openArtifact(tripSessionId, notesArtifactId)
  if (place === "settings") hands.openSettings(mockState().settingsPage)
}

export function showScene(name: string, more: Partial<MockState> = {}) {
  const scene = scenes[name]
  if (!scene) return
  const next = { ...initial, ...scene.state, ...more, scene: name }
  const late = scene.place === "settings" && next.dialog !== null
  setMock(late ? { ...next, dialog: null } : next)
  if (late)
    window.setTimeout(() => {
      if (mockState().scene === name) setMock({ dialog: next.dialog })
    }, 500)
  go(scene.state?.browser && scene.place !== "library" ? "chat" : scene.place)
  announce(name)
}

function announce(name: string) {
  if (window.parent !== window)
    window.parent.postMessage({ nessaMock: "scene", name }, "*")
}

export function startScenes(given: WindowHands) {
  hands = given
  const listen = (event: MessageEvent) => {
    const data: unknown = event.data
    if (typeof data !== "object" || data === null || !("nessaMock" in data)) return
    if (data.nessaMock === "show" && "name" in data && typeof data.name === "string")
      showScene(data.name)
  }
  window.addEventListener("message", listen)
  const asked = window.location.hash.slice(1)
  showScene(Object.hasOwn(scenes, asked) ? asked : "publish-chat")
  if (window.parent !== window) window.parent.postMessage({ nessaMock: "ready" }, "*")
  return () => window.removeEventListener("message", listen)
}
