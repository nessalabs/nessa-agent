import { notesTab, sintra, tripTab } from "./own-tabs"
import {
  fullShelf,
  initial,
  nextVersion,
  type BrowserPage,
  type MockState,
  type OpenTab,
} from "./model"

export type Place = "chat" | "agent-ask" | "app" | "doc" | "library" | "settings"

export interface Scene {
  readonly place: Place
  readonly state?: Partial<MockState>
}

const live: Partial<MockState> = { step: "live" }
const unpublished = initial.published.filter((each) => each.id !== "trip-planner")
const fresh: Partial<MockState> = { step: "new", published: unpublished }
const browser = (page: BrowserPage, more: Partial<MockState> = {}): Scene => ({
  place: "app",
  state: { ...live, browser: page, ...more },
})

const sintraTab: OpenTab = {
  id: "web-sintra",
  kind: "web",
  title: "Sintra in a day",
  page: sintra,
}

const inTabs = (...tabs: readonly OpenTab[]) => ({ tabs, front: tabs[0]?.id ?? null })

export const scenes: Readonly<Record<string, Scene>> = {
  "publish-chat": { place: "app", state: fresh },
  "publish-new": { place: "app", state: { ...fresh, dialog: "app" } },
  "publish-live": { place: "app", state: { ...live, dialog: "app" } },
  "publish-update": {
    place: "app",
    state: {
      ...live,
      dialog: "app",
      versions: [nextVersion, ...initial.versions],
    },
  },
  "publish-versions": {
    place: "app",
    state: { ...live, dialog: "app", tab: "versions" },
  },
  "publish-down": { place: "app", state: { ...live, dialog: "app", step: "down" } },
  "publish-agent": { place: "agent-ask", state: fresh },
  "publish-sign-in": {
    place: "app",
    state: { ...fresh, dialog: "app", step: "signin" },
  },

  "open-join": browser("join"),
  "open-together": browser("app", { guest: "Maya" }),
  "open-view-only": browser("view", { guest: "Rita" }),
  "open-offline": browser("offline", { guest: "Maya" }),
  "open-full": browser("full"),
  "open-removed": browser("removed"),
  "open-gone": browser("gone"),

  "people-list": { place: "app", state: { ...live, dialog: "app", tab: "people" } },
  "people-history": {
    place: "app",
    state: { ...live, dialog: "app", tab: "people", history: true },
  },

  "doc-live": { place: "doc", state: { ...live, docLive: true } },
  "doc-share": { place: "doc", state: { ...live, docLive: true, dialog: "doc" } },
  "doc-guest-join": { place: "doc", state: { ...live, browser: "doc-join" } },
  "doc-guest": { place: "doc", state: { ...live, browser: "doc", guest: "Tom" } },

  "build-builders": {
    place: "app",
    state: { ...live, dialog: "app", tab: "builders", draft: true },
  },
  "build-draft": { place: "app", state: { ...live, draft: true } },
  "build-merge": {
    place: "app",
    state: { ...live, dialog: "app", step: "behind", live: 4 },
  },
  "build-copy": browser("remix", { guest: "Ken", remix: true }),

  "limits-usage": { place: "settings", state: live },
  "limits-reached": {
    place: "app",
    state: { step: "full", dialog: "app", published: fullShelf },
  },
  "limits-paused": {
    place: "app",
    state: { ...fresh, step: "paused", dialog: "app", paused: true },
  },

  "settings-all": {
    place: "settings",
    state: {
      ...live,
      settingsPage: "appearance",
      onlyHere: { "box:cmd-click-beside": false },
    },
  },
  "settings-one": {
    place: "settings",
    state: {
      ...live,
      settingsPage: "workspace",
      environment: "box",
      onlyHere: { "box:cmd-click-beside": false },
    },
  },
  "settings-closed": {
    place: "settings",
    state: { ...live, settingsPage: "appearance", bareSettings: true },
  },

  "tab-app": { place: "library", state: { ...live, ...inTabs(tripTab, notesTab) } },
  "tab-doc": {
    place: "library",
    state: { ...live, ...inTabs(notesTab), tabEditing: true },
  },
  "tab-chat": {
    place: "library",
    state: { ...live, ...inTabs(tripTab, notesTab), tabChat: true },
  },
  "tab-new-chat": {
    place: "library",
    state: { ...live, ...inTabs(tripTab), tabChat: true, chatGone: true },
  },
  "tab-web": {
    place: "library",
    state: {
      ...live,
      ...inTabs(notesTab, sintraTab),
      beside: sintraTab.id,
      tabEditing: true,
    },
  },

  "library-published": { place: "library", state: { ...live, cloud: "published" } },
  "library-live": { place: "library", state: { ...live, cloud: "live" } },
  "library-copies": { place: "library", state: { ...live, cloud: "copies" } },
  "library-asleep": { place: "library", state: { ...live, library: "asleep" } },
  "library-copy": {
    place: "library",
    state: { ...live, ...inTabs(notesTab), library: "asleep", copyOpen: true },
  },
  "library-offer": {
    place: "library",
    state: { ...live, keepCopies: false, cloudCopies: [] },
  },
  "library-password": {
    place: "library",
    state: {
      ...live,
      cloud: "copies",
      dialog: "password",
      keepCopies: false,
      cloudCopies: [],
    },
  },
  "library-new-computer": { place: "library", state: { ...live, library: "locked" } },
  "library-web-unlock": {
    place: "library",
    state: { ...live, library: "asleep", browser: "web-locked" },
  },
  "library-web": {
    place: "library",
    state: { ...live, library: "asleep", browser: "web" },
  },
}
