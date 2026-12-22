import { notesTab, sintra, tripTab } from "./own-tabs"
import { freshSessionId, untitledIds } from "./sample-ids"
import {
  fullShelf,
  initial,
  nextVersion,
  type BrowserPage,
  type MockState,
  type OpenTab,
  type PageTab,
} from "./model"

export type Place =
  "chat" | "delete-chat" | "agent-ask" | "app" | "doc" | "library" | "settings"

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

const page = (id: string, pageTab: PageTab): Partial<MockState> => ({
  ...live,
  page: id,
  pageTab,
})

const sintraTab: OpenTab = {
  id: "web-sintra",
  kind: "web",
  title: "Sintra in a day",
  page: sintra,
}

const newTab: OpenTab = {
  id: "new-scene",
  kind: "new",
  title: "New tab",
  picking: false,
}
const blankTab: OpenTab = {
  id: untitledIds[0] ?? "",
  kind: "document",
  title: "Untitled",
  sessionId: freshSessionId,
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
    place: "library",
    state: page("trip-planner", "versions"),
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
  "open-home": browser("home"),

  "people-list": { place: "app", state: { ...live, dialog: "app", tab: "people" } },
  "people-history": {
    place: "app",
    state: { ...live, dialog: "app", tab: "people", history: true },
  },

  "doc-live": { place: "doc", state: { ...live, docLive: true } },
  "doc-share": { place: "doc", state: { ...live, docLive: true, dialog: "doc" } },
  "doc-go-public": {
    place: "doc",
    state: { ...live, docLive: true, dialog: "doc", docAsk: "public" },
  },
  "doc-go-private": {
    place: "doc",
    state: { ...live, docLive: true, dialog: "doc", docPublic: true, docAsk: "private" },
  },
  "doc-cloud-agent": {
    place: "doc",
    state: { ...live, docLive: true, dialog: "cloud-agent" },
  },
  "doc-invite": { place: "doc", state: { ...live, browser: "doc-invite" } },
  "doc-wait": { place: "doc", state: { ...live, browser: "doc-wait" } },
  "doc-public": {
    place: "doc",
    state: { ...live, docPublic: true, browser: "doc-public" },
  },
  "doc-denied": { place: "doc", state: { ...live, browser: "doc-denied" } },
  "doc-removed": { place: "doc", state: { ...live, browser: "doc-removed" } },
  "doc-guest": { place: "doc", state: { ...live, browser: "doc", guest: "Tom" } },

  "build-builders": {
    place: "library",
    state: { ...page("trip-planner", "builders"), draft: true },
  },
  "build-draft": { place: "app", state: { ...live, draft: true } },
  "build-merge": {
    place: "app",
    state: { ...live, dialog: "app", step: "behind", live: 4 },
  },
  "build-copy": browser("remix", { guest: "Ken", remix: true }),

  "settings-unlock": { place: "settings", state: { ...live, dialog: "unlock" } },
  "limits-usage": { place: "settings", state: live },
  "limits-reached": {
    place: "app",
    state: { step: "full", dialog: "app", published: fullShelf },
  },
  "limits-paused": {
    place: "app",
    state: { ...fresh, step: "paused", dialog: "app", paused: true },
  },

  "limits-paid": { place: "settings", state: { ...live, paid: true } },
  "open-paid": browser("app", { guest: "Maya", paid: true }),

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
  "plugins-list": { place: "settings", state: { ...live, settingsPage: "plugins" } },
  "plugins-one": {
    place: "settings",
    state: { ...live, settingsPage: "plugins", plugin: "student" },
  },
  "plugins-add": {
    place: "settings",
    state: { ...live, settingsPage: "plugins", plugin: "ops" },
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

  "tab-new": {
    place: "library",
    state: {
      ...live,
      tabs: [notesTab, newTab],
      front: newTab.id,
    },
  },
  "tab-blank": {
    place: "library",
    state: { ...live, ...inTabs(blankTab), made: [blankTab.id], tabChat: true },
  },
  "library-folders": {
    place: "library",
    state: {
      ...live,
      folders: [
        {
          id: "folder-lisbon",
          name: "Lisbon",
          place: "",
          holds: [tripTab.id, notesTab.id],
        },
        { id: "folder-new", name: "", place: "", holds: [] },
      ],
      libraryTab: "artifacts",
      naming: "folder-new",
      opened: 1,
    },
  },
  "page-general": { place: "library", state: page("trip-planner", "general") },
  "page-delete": {
    place: "library",
    state: { ...page("trip-planner", "general"), deleting: "trip-planner" },
  },
  "chat-delete": { place: "delete-chat", state: live },
  "page-visits": { place: "library", state: page("trip-planner", "visits") },
  "page-doc": { place: "library", state: page("lisbon-notes", "general") },

  "library-all": { place: "library", state: { ...live, libraryTab: "artifacts" } },
  "library-published": {
    place: "library",
    state: { ...live, libraryTab: "artifacts", where: "published" },
  },
  "library-synced": {
    place: "library",
    state: { ...live, libraryTab: "artifacts", where: "synced" },
  },
  "library-asleep": { place: "library", state: { ...live, library: "asleep" } },
  "library-copy": {
    place: "library",
    state: { ...live, ...inTabs(notesTab), library: "asleep", copyOpen: true },
  },
  "library-offer": {
    place: "library",
    state: { ...live, libraryTab: "artifacts", keepCopies: false },
  },
  "library-password": {
    place: "library",
    state: {
      ...live,
      libraryTab: "artifacts",
      dialog: "password",
      keepCopies: false,
    },
  },
  "library-new-computer": { place: "library", state: { ...live, library: "locked" } },
  "library-approve": {
    place: "library",
    state: { ...live, libraryTab: "artifacts", dialog: "approve" },
  },
  "library-approve-server": {
    place: "library",
    state: { ...live, libraryTab: "artifacts", dialog: "approve-server" },
  },
  "library-web-unlock": {
    place: "library",
    state: { ...live, library: "asleep", browser: "web-locked" },
  },
  "library-web": {
    place: "library",
    state: { ...live, library: "asleep", browser: "web" },
  },
}
