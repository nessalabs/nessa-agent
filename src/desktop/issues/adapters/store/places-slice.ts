import { createSelector, createSlice, type PayloadAction } from "@reduxjs/toolkit"
import * as tabsModel from "../../model/project-tabs"
import { noTabs, type NewTabChoice, type ProjectTabs } from "../../model/project-tabs"
import type { ChatsSort } from "../../model/project-chats"
import * as parkingModel from "../../model/parked-tabs"
import { noParking, type ParkedTab, type Parking } from "../../model/parked-tabs"
import { isGeneral, spacesOf, waitingSpacesOf } from "../../model/general-tabs"
import { isDefaultChannel } from "../../../workspace/model/gateway-id"
import type { LibraryOpening } from "../../../library"
import type { ArtifactChoices } from "../../../workspace/model/chat-details"
import type { ChatFate } from "../../../workspace/model/session-lifecycle"
import type { PaneKey } from "../../../split-panes/model/pane-layout"
import type { FilePart } from "../../../workspace/model/transcript"
import {
  appSpaceOf,
  appWasAllowed,
  hasHome,
  keepsChats,
  librarySpace,
  mayBecome,
  placeOfProject,
  mayOpen,
  noAppOpenings,
  noAppProjects,
  spaceOf,
  type AppOpening,
  type AppOpenings,
  type AppProject,
  type AppProjects,
  type OpenKind,
} from "../../model/space"
import { openPagesIn, tabsOpenInProjects } from "../../model/open-pages"
import type { HeldPlace } from "../../model/app-places"
import type { OpenTabs } from "../../model/kept-tabs"
import { letIn, needsOf, type WaitingTab } from "../../model/waiting-tabs"
import { projectOfKey, tabIdOf, type HeldPages } from "../../model/page-panes"
import {
  dropBefore,
  noPinnedSpaces,
  pinnedFirst,
  pinSpace,
  type PinnedSpaces,
} from "../../model/pinned-spaces"

export type IssuesShown =
  | { readonly kind: "all" }
  | { readonly kind: "page"; readonly project: string; readonly issueId: string }
  | { readonly kind: "project"; readonly project: string }
  | { readonly kind: "panes" }
  | { readonly kind: "projects" }

export interface PlacesState {
  readonly shown: IssuesShown
  readonly projects: Readonly<Record<string, ProjectTabs>>
  readonly opened: number
  readonly moves: number
  readonly creating: boolean
  readonly sorts: Readonly<Record<string, ChatsSort>>
  readonly parking: Parking
  readonly apps: AppOpenings
  readonly appProjects: AppProjects
  readonly libraryOpening: LibraryOpening | null
  readonly pinned: PinnedSpaces
  readonly waiting: readonly WaitingTab[]
}

const initialState: PlacesState = {
  shown: { kind: "all" },
  projects: {},
  opened: 0,
  moves: 0,
  creating: false,
  sorts: {},
  parking: noParking,
  apps: noAppOpenings,
  appProjects: noAppProjects,
  libraryOpening: null,
  pinned: noPinnedSpaces,
  waiting: [],
}

export function placesOpenedWith({ parked, ...kept }: OpenTabs): PlacesState {
  return { ...initialState, ...kept, parking: { parked, front: null } }
}

export const selectOpenTabs = createSelector(
  [
    (state: { readonly places: PlacesState }) => state.places.projects,
    (state: { readonly places: PlacesState }) => state.places.parking.parked,
    (state: { readonly places: PlacesState }) => state.places.waiting,
    (state: { readonly places: PlacesState }) => state.places.pinned,
    (state: { readonly places: PlacesState }) => state.places.opened,
  ],
  (projects, parked, waiting, pinned, opened): OpenTabs => ({
    projects,
    parked,
    waiting,
    pinned,
    opened,
  }),
)

export function waitingLetIn(
  state: PlacesState,
  listed: {
    readonly project: (id: string) => boolean
    readonly session: (id: string) => boolean
  },
): PlacesState {
  const shown = state.shown.kind === "project" ? state.shown.project : null
  const emptyOnScreen =
    shown !== null && !hasHome(shown) && tabsOf(state, shown).tabs.length === 0
  const homeNow = ({ place }: WaitingTab) => placeOfProject(place, state.appProjects)
  const kept = state.waiting.some(
    (each) => each.insteadOf !== null && homeNow(each) === shown,
  )
    ? state.waiting.map((each) =>
        homeNow(each) === shown ? { ...each, insteadOf: null } : each,
      )
    : state.waiting
  const arrived = new Set(
    kept.filter((each) => {
      const { project, session } = needsOf(each.place, each.tab)
      return (
        !(emptyOnScreen && homeNow(each) === shown) &&
        (project === null || listed.project(project)) &&
        (session === null || listed.session(session))
      )
    }),
  )
  if (arrived.size === 0)
    return kept === state.waiting ? state : { ...state, waiting: kept }
  const { projects, parked } = letIn(
    { projects: state.projects, parked: state.parking.parked },
    [...arrived].flatMap((each) => {
      const place = homeNow(each)
      return place === each.place || mayOpen(place, each.tab.kind, state)
        ? [{ ...each, place }]
        : []
    }),
  )
  return {
    ...state,
    projects,
    parking: { ...state.parking, parked },
    waiting: kept.filter((each) => !arrived.has(each)),
  }
}

export function chatsSortOf(state: PlacesState, project: string): ChatsSort {
  return Object.hasOwn(state.sorts, project)
    ? (state.sorts[project] as ChatsSort)
    : "activity"
}

export interface ShownTab {
  readonly project: string
  readonly key: string
  readonly parked: ParkedTab | null
  readonly tab: tabsModel.ProjectTab | null
}

export function shownTab(state: PlacesState): ShownTab | null {
  if (state.shown.kind !== "project") return null
  const project = state.shown.project
  const parked = parkingModel.frontParked(parkingModel.parkingIn(state.parking, project))
  if (parked) return { project, key: parked.key, parked, tab: parked.tab }
  const tab = tabsModel.shownFront(tabsOf(state, project), !hasHome(project))
  return {
    project,
    key: `${project}/${tab?.id ?? tabsModel.leadTab}`,
    parked: null,
    tab,
  }
}

export function tabsOf(state: PlacesState, project: string): ProjectTabs {
  return Object.hasOwn(state.projects, project)
    ? (state.projects[project] as ProjectTabs)
    : noTabs
}

class OpeningRefused extends Error {}

function unlessRefused(state: PlacesState, step: () => PlacesState): PlacesState {
  try {
    return step()
  } catch (cause) {
    if (cause instanceof OpeningRefused) return state
    throw cause
  }
}

function refuseUnlessHeld(state: PlacesState, project: string): void {
  if (!Object.hasOwn(state.projects, project)) throw new OpeningRefused()
}

function change(
  state: PlacesState,
  project: string,
  next: (tabs: ProjectTabs) => ProjectTabs,
  shown: IssuesShown = { kind: "project", project },
  returning: string | null = null,
): PlacesState {
  const before = tabsOf(state, project)
  const after = next(before)
  if (!mayBecome(project, before, after, state, returning)) throw new OpeningRefused()
  const sameShown =
    state.shown.kind === shown.kind &&
    (shown.kind !== "project" ||
      (state.shown.kind === "project" && state.shown.project === shown.project))
  if (after === before && Object.hasOwn(state.projects, project) && sameShown)
    return state
  const added = new Set(
    after.tabs
      .filter((tab) => !before.tabs.some((each) => each.id === tab.id))
      .map((tab) => tab.id),
  )
  const conversations = new Set(
    after.tabs.flatMap((tab) =>
      (tab.kind === "chat" || tab.kind === "terminal") && added.has(tab.id) ? tab.id : [],
    ),
  )
  return {
    ...state,
    shown: sameShown ? state.shown : shown,
    projects: {
      ...(conversations.size === 0
        ? state.projects
        : withoutConversations(state.projects, conversations)),
      [project]: after,
    },
    parking:
      added.size === 0
        ? state.parking
        : parkedWithout(
            state.parking,
            (tab, home) =>
              conversations.has(tab.id) || (home === project && added.has(tab.id)),
          ),
  }
}

function withoutConversations(
  projects: PlacesState["projects"],
  conversations: ReadonlySet<string>,
): PlacesState["projects"] {
  return Object.fromEntries(
    Object.entries(projects).map(([home, tabs]) => [
      home,
      tabs.tabs.reduce(
        (left, tab) => (conversations.has(tab.id) ? tabsModel.close(left, tab.id) : left),
        tabs,
      ),
    ]),
  )
}

export function chatPlace(state: PlacesState, sessionId: string): string | null {
  const id = tabsModel.chatTabId(sessionId)
  const held = Object.entries(state.projects).find(([, { tabs }]) =>
    tabs.some((tab) => tab.id === id),
  )
  return held?.[0] ?? null
}

type Project = { readonly project: string }

function inPlace(
  state: PlacesState,
  project: string,
  next: (tabs: ProjectTabs) => ProjectTabs,
): PlacesState {
  return Object.hasOwn(state.projects, project)
    ? change(state, project, next, state.shown)
    : state
}

export function tabsMovedBetween(
  state: PlacesState,
  from: string,
  into: string,
  ids: readonly string[],
): PlacesState {
  if (from === into || !Object.hasOwn(state.projects, from)) return state
  const source = tabsOf(state, from)
  const asked = source.tabs.filter((tab) => ids.includes(tab.id))
  if (asked.length === 0) return state
  const moving = asked.filter((tab) => mayOpen(into, tab.kind, state))
  if (moving.length === 0) throw new OpeningRefused()
  const landed = new Set(moving.map((tab) => tab.id))
  const target = tabsOf(state, into)
  const kept = source.tabs.filter((tab) => !landed.has(tab.id))
  const front = landed.has(source.front)
    ? source.front
    : (moving.at(-1)?.id ?? source.front)
  const left: ProjectTabs = {
    tabs: kept,
    front: landed.has(source.front)
      ? (kept.at(-1)?.id ?? tabsModel.leadTab)
      : source.front,
  }
  const projects: Record<string, ProjectTabs> = { ...state.projects }
  projects[from] = left
  projects[into] = {
    tabs: [...target.tabs.filter((tab) => !landed.has(tab.id)), ...moving],
    front,
  }
  return {
    ...state,
    shown: { kind: "project", project: into },
    projects,
    parking: parkedWithout(
      state.parking,
      (tab, home) => home === into && landed.has(tab.id),
    ),
  }
}

function tabsRemoved(
  { projects, parking, waiting, appProjects }: PlacesState,
  space: string,
): Pick<PlacesState, "projects" | "parking" | "waiting"> {
  return {
    projects: without(projects, space),
    parking: parkedWithout(parking, (_, home) => home === space),
    waiting: waiting.some(({ place }) => placeOfProject(place, appProjects) === space)
      ? waiting.filter(({ place }) => placeOfProject(place, appProjects) !== space)
      : waiting,
  }
}

export function spaceClosed(state: PlacesState, space: string): PlacesState {
  if (space === librarySpace && Object.hasOwn(state.projects, space))
    return {
      ...state,
      ...tabsRemoved(state, space),
      projects: { ...state.projects, [space]: noTabs },
    }
  if (!isGeneral(space)) return state
  const { projects, parking, waiting } = tabsRemoved(state, space)
  if (
    projects === state.projects &&
    parking === state.parking &&
    waiting === state.waiting
  )
    return state
  const wasShown = state.shown.kind === "project" && state.shown.project === space
  const next = Object.keys(projects).find(
    (project) =>
      isGeneral(project) &&
      ((projects[project]?.tabs.length ?? 0) > 0 ||
        parking.parked.some((each) => each.project === project)),
  )
  const shown: IssuesShown = !wasShown
    ? state.shown
    : next
      ? { kind: "project", project: next }
      : { kind: "panes" }
  return { ...state, projects, parking, waiting, shown }
}

export function projectMovedBefore(
  state: PlacesState,
  project: string,
  before: string | null,
): PlacesState {
  if (project === before || !Object.hasOwn(state.projects, project)) return state
  const keys = Object.keys(state.projects).filter((key) => key !== project)
  const at = before === null ? keys.length : keys.indexOf(before)
  if (at < 0) return state
  keys.splice(at, 0, project)
  return {
    ...state,
    projects: Object.fromEntries(
      keys.map((key) => [key, state.projects[key] as ProjectTabs]),
    ),
  }
}

function holdsArriving({ tabs }: ProjectTabs, arriving: tabsModel.ArrivingTab): boolean {
  if (arriving.kind !== "page") {
    const { id } = tabsModel.arrivingTab(arriving)
    return tabs.some((tab) => tab.id === id)
  }
  return tabs.some(
    (tab) => tab.kind === "browser" && tab.url === arriving.url && tab.private !== true,
  )
}

const sameApp = (one: AppProject, other: AppProject | undefined) =>
  other !== undefined &&
  one.appId === other.appId &&
  one.project === other.project &&
  one.keepsChats === other.keepsChats

export function appProjectsLearned(state: PlacesState, apps: AppProjects): PlacesState {
  if (
    apps.length === state.appProjects.length &&
    apps.every((app, at) => sameApp(app, state.appProjects[at]))
  )
    return state
  return apps.reduce(movedIntoApp, { ...state, appProjects: apps })
}

function movedIntoApp(
  state: PlacesState,
  { appId, project, keepsChats }: AppProject,
): PlacesState {
  if (!keepsChats) return state
  const space = appSpaceOf(appId)
  const { shown } = state
  const wasShown = shown.kind === "project" && shown.project === project
  const from = tabsOf(state, project)
  const into = tabsOf(state, space)
  const held = new Set(into.tabs.map((tab) => tab.id))
  const moving = from.tabs.filter(
    (tab) => !held.has(tab.id) && mayOpen(space, tab.kind, state),
  )
  const tabs = [...into.tabs, ...moving]
  const front =
    wasShown && tabs.some((tab) => tab.id === from.front) ? from.front : into.front
  const parked = state.parking.parked.some((each) => each.project === project)
  if (!wasShown && !parked && !Object.hasOwn(state.projects, project)) return state
  return {
    ...state,
    shown: wasShown ? { kind: "project", project: space } : shown,
    projects: { ...without(state.projects, project), [space]: { tabs, front } },
    parking: parkingModel.rehomeParked(state.parking, project, space, (tab) =>
      mayOpen(space, tab.kind, state),
    ),
  }
}

export function without<T>(
  record: Readonly<Record<string, T>>,
  key: string,
): Readonly<Record<string, T>> {
  return Object.hasOwn(record, key)
    ? Object.fromEntries(Object.entries(record).filter(([each]) => each !== key))
    : record
}

type Opening = Project & { readonly draftId: string }

const placesSlice = createSlice({
  name: "issues/places",
  initialState,
  reducers: {
    allShown: (state) =>
      state.shown.kind === "all" ? state : { ...state, shown: { kind: "all" } },
    projectsListShown: (state) =>
      state.shown.kind === "projects" ? state : { ...state, shown: { kind: "projects" } },
    allPageShown: (state, { payload }: PayloadAction<Project & { issueId: string }>) =>
      state.shown.kind === "page" &&
      state.shown.project === payload.project &&
      state.shown.issueId === payload.issueId
        ? state
        : {
            ...state,
            shown: { kind: "page", project: payload.project, issueId: payload.issueId },
          },
    projectShown: (state, { payload }: PayloadAction<Opening>) =>
      change(state, payload.project, (tabs) => tabs),
    leadShown: (state, { payload }: PayloadAction<Opening>) =>
      change(state, payload.project, tabsModel.toLead),
    libraryOpenedAt: (
      state,
      { payload }: PayloadAction<{ at: LibraryOpening; draftId: string }>,
    ) => ({
      ...change(state, librarySpace, tabsModel.toLead),
      libraryOpening: payload.at,
    }),
    libraryOpeningTaken: (state) =>
      state.libraryOpening === null ? state : { ...state, libraryOpening: null },
    tabSelected: (state, { payload }: PayloadAction<Opening & { tab: string }>) =>
      change(state, payload.project, (tabs) => tabsModel.select(tabs, payload.tab)),
    tabMoved: (
      state,
      { payload }: PayloadAction<Project & { tab: string; index: number }>,
    ) =>
      change(state, payload.project, (tabs) =>
        tabsModel.moveTab(tabs, payload.tab, payload.index),
      ),
    tabClosed: (state, { payload }: PayloadAction<Opening & { tab: string }>) =>
      change(state, payload.project, (tabs) => tabsModel.close(tabs, payload.tab)),
    newTabAdded: (state, { payload }: PayloadAction<Project>) => {
      const opened = state.opened + 1
      return {
        ...change(state, payload.project, (tabs) => tabsModel.addNewTab(tabs, opened)),
        opened,
      }
    },
    newTabTyped: (
      state,
      { payload }: PayloadAction<Project & { tab: string; query: string }>,
    ) =>
      change(state, payload.project, (tabs) =>
        tabsModel.typeInNewTab(tabs, payload.tab, payload.query),
      ),
    newTabChosen: (
      state,
      { payload }: PayloadAction<Opening & { tab: string; choice: NewTabChoice }>,
    ) => {
      const opened = state.opened + 1
      const next = change(state, payload.project, (tabs) =>
        tabsModel.fromNewTab(tabs, payload.tab, payload.choice, opened),
      )
      return next === state ? state : { ...next, opened }
    },
    chatPicked: (
      state,
      {
        payload,
      }: PayloadAction<Opening & { sessionId: string; lead: boolean; inTab: boolean }>,
    ) => change(state, payload.project, (tabs) => tabsModel.pickChat(tabs, payload)),
    chatPeeked: (
      state,
      { payload }: PayloadAction<Opening & { sessionId: string | null }>,
    ) =>
      change(state, payload.project, (tabs) =>
        tabsModel.peekChat(tabs, payload.sessionId),
      ),
    chatsSorted: (state, { payload }: PayloadAction<Project & { sort: ChatsSort }>) =>
      chatsSortOf(state, payload.project) === payload.sort
        ? state
        : { ...state, sorts: { ...state.sorts, [payload.project]: payload.sort } },
    taskOpened: (state, { payload }: PayloadAction<Project & { issueId: string }>) =>
      change(state, payload.project, (tabs) => tabsModel.openTask(tabs, payload.issueId)),
    taskTabOpened: (state, { payload }: PayloadAction<Project & { issueId: string }>) =>
      change(
        state,
        payload.project,
        (tabs) => tabsModel.taskTab(tabs, payload.issueId),
        state.shown,
      ),
    backToList: (state, { payload }: PayloadAction<Project>) =>
      change(state, payload.project, tabsModel.backToList),
    newTaskAsked: (state) => {
      if (state.shown.kind === "project" && mayOpen(state.shown.project, "tasks", state))
        return {
          ...change(state, state.shown.project, tabsModel.backToList),
          creating: true,
        }
      if (state.shown.kind !== "all")
        return { ...state, shown: { kind: "all" }, creating: true }
      return state.creating ? state : { ...state, creating: true }
    },
    newTaskClosed: (state) => (state.creating ? { ...state, creating: false } : state),
    browserOpened: (
      state,
      {
        payload,
      }: PayloadAction<Project & { url: string; private?: boolean; origin?: string }>,
    ) => {
      refuseUnlessHeld(state, payload.project)
      const opened = state.opened + 1
      const next = change(state, payload.project, (tabs) =>
        tabsModel.openBrowser(
          tabs,
          payload.url,
          opened,
          payload.private === true,
          payload.origin,
        ),
      )
      return next === state ? state : { ...next, opened }
    },
    pageAdded: (
      state,
      {
        payload,
      }: PayloadAction<Project & { url: string; private: boolean; origin?: string }>,
    ) => {
      refuseUnlessHeld(state, payload.project)
      const opened = state.opened + 1
      const next = change(
        state,
        payload.project,
        (tabs) =>
          tabsModel.addPage(tabs, payload.url, opened, payload.private, payload.origin),
        state.shown,
      )
      return { ...next, opened }
    },
    listReopened: (
      state,
      { payload }: PayloadAction<Project & { list: tabsModel.ListTab }>,
    ) => change(state, payload.project, (tabs) => tabsModel.openList(tabs, payload.list)),
    historyOpened: (state, { payload }: PayloadAction<Project>) => {
      refuseUnlessHeld(state, payload.project)
      return change(state, payload.project, (tabs) => tabsModel.openList(tabs, "history"))
    },
    bookmarksOpened: (state, { payload }: PayloadAction<Project>) => {
      refuseUnlessHeld(state, payload.project)
      return change(state, payload.project, (tabs) =>
        tabsModel.openList(tabs, "bookmarks"),
      )
    },
    browserMoved: (
      state,
      {
        payload,
      }: PayloadAction<
        Project & { tab: string; url: string; title: string | null; cloud?: string }
      >,
    ) =>
      Object.hasOwn(state.projects, payload.project)
        ? change(
            state,
            payload.project,
            (tabs) =>
              tabsModel.browserMoved(
                tabs,
                payload.tab,
                payload.url,
                payload.title,
                payload.cloud,
              ),
            state.shown,
          )
        : state,
    spaceMerged: (
      state,
      { payload: { from, into } }: PayloadAction<{ from: string; into: string }>,
    ) => {
      const next = tabsMovedBetween(
        state,
        from,
        into,
        tabsOf(state, from).tabs.map((tab) => tab.id),
      )
      return next === state || !state.waiting.some(({ place }) => place === from)
        ? next
        : {
            ...next,
            waiting: state.waiting.map((each) =>
              each.place === from && mayOpen(into, each.tab.kind, state)
                ? { ...each, place: into }
                : each,
            ),
          }
    },
    tabSpunOff: (
      state,
      { payload }: PayloadAction<Project & { tab: string; into: string }>,
    ) => {
      const tab = tabsOf(state, payload.project).tabs.find(
        (each) => each.id === payload.tab,
      )
      return tab && tabsModel.portable(tab)
        ? tabsMovedBetween(state, payload.project, payload.into, [payload.tab])
        : state
    },
    spaceClosed: (state, { payload }: PayloadAction<{ space: string }>) =>
      spaceClosed(state, payload.space),
    spaceMoved: (
      state,
      { payload }: PayloadAction<{ space: string; before: string | null }>,
    ) => {
      const rows = pinnedFirst(spacesOf(state.projects, state.parking), state.pinned)
      const before = dropBefore(rows, state.pinned, payload.space, payload.before)
      return projectMovedBefore(state, payload.space, before)
    },
    spacePinned: (
      state,
      { payload }: PayloadAction<{ space: string; pinned: boolean }>,
    ) => {
      const open = [
        ...spacesOf(state.projects, state.parking),
        ...waitingSpacesOf(state.waiting),
      ]
      const pinned = pinSpace(state.pinned, open, payload.space, payload.pinned)
      return pinned === state.pinned ? state : { ...state, pinned }
    },
    tabParked: (state, { payload }: PayloadAction<Project & { tab: string }>) => {
      const tabs = tabsOf(state, payload.project)
      const tab = tabs.tabs.find((each) => each.id === payload.tab)
      if (!parkingModel.canPark(tab)) return state
      return {
        ...change(state, payload.project, (from) => tabsModel.close(from, payload.tab)),
        parking: parkingModel.park(state.parking, payload.project, tab),
      }
    },
    paneParked: (
      state,
      { payload }: PayloadAction<Opening & { pane: PaneKey; tab: tabsModel.ProjectTab }>,
    ) => ({
      ...state,
      projects: withoutConversations(state.projects, new Set([payload.tab.id])),
      parking: parkingModel.park(
        parkedWithout(state.parking, (tab) => tab.id === payload.tab.id),
        payload.project,
        payload.tab,
      ),
    }),
    splitToTab: (state, { payload }: PayloadAction<FollowedTarget>) =>
      follow(state, payload),
    parkedShown: (state, { payload }: PayloadAction<{ key: string }>) => {
      const parking = parkingModel.showParked(state.parking, payload.key)
      return parking === state.parking ? state : { ...state, parking }
    },
    parkedHidden: (state) => {
      const parking = parkingModel.hideParked(state.parking)
      return parking === state.parking ? state : { ...state, parking }
    },
    parkedClosed: (state, { payload }: PayloadAction<{ key: string }>) => {
      const parking = parkingModel.unpark(state.parking, payload.key)
      return parking === state.parking ? state : { ...state, parking }
    },
    parkedRetitled: (
      state,
      {
        payload,
      }: PayloadAction<{
        key: string
        url: string
        title: string | null
        private?: boolean
        cloud?: string
      }>,
    ) => {
      const parking = parkingModel.retitleParked(
        state.parking,
        payload.key,
        payload.url,
        payload.title,
        payload.private,
        payload.cloud,
      )
      return parking === state.parking ? state : { ...state, parking }
    },
    parkedUnparked: (state, { payload }: PayloadAction<Opening & { key: string }>) => {
      const at = parkingModel.parkedOf(state.parking, payload.key)
      if (!at) return state
      const home =
        at.tab.kind === "chat" || at.tab.kind === "terminal"
          ? at.project
          : payload.project
      const tab = at.tab
      return {
        ...change(
          state,
          home,
          (tabs) =>
            tabs.tabs.some((each) => each.id === tab.id)
              ? tabsModel.select(tabs, tab.id)
              : { tabs: [...tabs.tabs, tab], front: tab.id },
          undefined,
          home === at.project ? tab.id : null,
        ),
        parking: parkingModel.unpark(state.parking, payload.key),
      }
    },
    appOpeningsAnswered: (
      state,
      { payload }: PayloadAction<{ appId: string; opens: readonly AppOpening[] }>,
    ) =>
      payload.opens.length === 0 && !Object.hasOwn(state.apps, payload.appId)
        ? state
        : { ...state, apps: { ...state.apps, [payload.appId]: payload.opens } },
    appsListed: (state, { payload }: PayloadAction<{ apps: AppProjects }>) =>
      appProjectsLearned(state, payload.apps),
    appTabOpened: (
      state,
      {
        payload: { appId, tab, front, from },
      }: PayloadAction<{
        appId: string
        tab: tabsModel.ArrivingTab
        front: boolean
        from?: string
        draftId: string
      }>,
    ) => {
      const space = appSpaceOf(appId)
      const kind = tab.kind === "page" ? "browser" : tab.kind
      if (
        !holdsArriving(tabsOf(state, space), tab) &&
        !appWasAllowed(appId, kind, state.apps)
      )
        throw new OpeningRefused()
      const opened = state.opened + 1
      const next = change(
        state,
        space,
        (tabs) => tabsModel.arrive(tabs, tab, opened, front, from),
        front ? { kind: "project", project: space } : state.shown,
      )
      return { ...next, opened }
    },
    appClosed: (state, { payload: { appId } }: PayloadAction<{ appId: string }>) => {
      const space = appSpaceOf(appId)
      const apps = without(state.apps, appId)
      const { projects, parking, waiting } = tabsRemoved(state, space)
      const wasShown = state.shown.kind === "project" && state.shown.project === space
      if (
        apps === state.apps &&
        projects === state.projects &&
        parking === state.parking &&
        waiting === state.waiting &&
        !wasShown
      )
        return state
      return {
        ...state,
        apps,
        projects,
        parking,
        waiting,
        shown: wasShown ? { kind: "all" } : state.shown,
      }
    },
    artifactOpened: (
      state,
      { payload }: PayloadAction<Opening & { artifact: tabsModel.OpenedArtifact }>,
    ) =>
      change(state, payload.project, (tabs) =>
        tabsModel.openArtifact(tabs, payload.artifact),
      ),
    artifactRead: (
      state,
      {
        payload,
      }: PayloadAction<Project & { tab: string; choices: Partial<ArtifactChoices> }>,
    ) =>
      inPlace(state, payload.project, (tabs) =>
        tabsModel.readArtifact(tabs, payload.tab, payload.choices),
      ),
    artifactSeen: (
      state,
      { payload }: PayloadAction<Project & { tab: string; file: FilePart }>,
    ) =>
      inPlace(state, payload.project, (tabs) =>
        tabsModel.artifactSeen(tabs, payload.tab, payload.file),
      ),
    artifactGone: (state, { payload }: PayloadAction<Project & { tab: string }>) =>
      inPlace(state, payload.project, (tabs) =>
        tabsModel.artifactGone(tabs, payload.tab),
      ),
    artifactChatShown: (
      state,
      { payload }: PayloadAction<Opening & { tab: string; held: boolean }>,
    ) =>
      change(state, payload.project, (tabs) =>
        tabsModel.showArtifactChat(tabs, payload.tab, payload.held, payload.draftId),
      ),
    artifactChatFate: (
      state,
      {
        payload,
      }: PayloadAction<Project & { tab: string; sessionId: string; fate: ChatFate }>,
    ) =>
      inPlace(state, payload.project, (tabs) =>
        tabsModel.chatFateLearned(tabs, payload.tab, payload.sessionId, payload.fate),
      ),
    artifactChatHidden: (state, { payload }: PayloadAction<Opening & { tab: string }>) =>
      change(state, payload.project, (tabs) =>
        tabsModel.hideArtifactChat(tabs, payload.tab),
      ),
    pageDropped: (state, { payload }: PayloadAction<{ pageId: string }>) =>
      pageClosed(state, payload.pageId),
    browserPrivacy: (
      state,
      { payload }: PayloadAction<Project & { tab: string; private: boolean }>,
    ) =>
      Object.hasOwn(state.projects, payload.project)
        ? change(
            state,
            payload.project,
            (tabs) => tabsModel.browserPrivacy(tabs, payload.tab, payload.private),
            state.shown,
          )
        : state,
  },
})

export const placesActions = placesSlice.actions
const keepsParkedFront: ReadonlySet<string> = new Set([
  placesActions.parkedShown.type,
  placesActions.parkedRetitled.type,
  placesActions.parkedClosed.type,
  placesActions.tabParked.type,
  placesActions.paneParked.type,
  placesActions.browserMoved.type,
  placesActions.browserPrivacy.type,
  placesActions.chatsSorted.type,
  placesActions.taskTabOpened.type,
  placesActions.pageAdded.type,
  placesActions.pageDropped.type,
  placesActions.appOpeningsAnswered.type,
  placesActions.appsListed.type,
  placesActions.appClosed.type,
  placesActions.artifactRead.type,
  placesActions.artifactSeen.type,
  placesActions.artifactGone.type,
  placesActions.artifactChatFate.type,
])

export const placesReducer: typeof placesSlice.reducer = (state, action) =>
  unlessRefused(state ?? initialState, () => {
    const next = placesSlice.reducer(state, action)
    const behind = placesSlice.actions.appTabOpened.match(action) && !action.payload.front
    if (
      behind ||
      keepsParkedFront.has(action.type) ||
      !action.type.startsWith("issues/places/")
    )
      return next
    const parking = parkingModel.hideParked(next.parking)
    return parking === next.parking ? next : { ...next, parking }
  })

export type FollowedTarget =
  | {
      readonly kind: "chat"
      readonly project: string
      readonly lead: boolean
      readonly sessionId: string
    }
  | { readonly kind: "terminal"; readonly project: string; readonly terminalId: string }
  | { readonly kind: "page"; readonly project: string; readonly pageId: string }

export function openPages(state: PlacesState): ReadonlySet<string> {
  return new Set(
    Object.values(state.projects).flatMap(({ tabs }) =>
      tabs.flatMap((tab) => (tab.kind === "browser" ? [tab.id] : [])),
    ),
  )
}

export function pageTabOf(
  state: PlacesState,
  pageId: string,
): tabsModel.BrowserTab | null {
  const tabs = [
    ...Object.values(state.projects).flatMap((each) => each.tabs),
    ...state.parking.parked.map((each) => each.tab),
  ]
  const tab = tabs.find((each) => each.kind === "browser" && each.id === pageId)
  return tab?.kind === "browser" ? tab : null
}

export function pageProject(state: PlacesState, pageId: string): string | null {
  const home = Object.entries(state.projects).find(([, { tabs }]) =>
    tabs.some((tab) => tab.kind === "browser" && tab.id === pageId),
  )
  return home?.[0] ?? null
}

export function pageClosed(state: PlacesState, pageId: string): PlacesState {
  const parked = state.parking.parked.find(
    ({ tab }) => tab.kind === "browser" && tab.id === pageId,
  )
  if (parked) return { ...state, parking: parkingModel.unpark(state.parking, parked.key) }
  const project = pageProject(state, pageId)
  if (project === null) return state
  return {
    ...state,
    projects: {
      ...state.projects,
      [project]: tabsModel.close(tabsOf(state, project), pageId),
    },
  }
}

export function pagesWithHolders(state: PlacesState, held: HeldPages): PlacesState {
  let projects = state.projects
  for (const [pageId, key] of held) {
    const into = projectOfKey(key)
    const from = pageProject({ ...state, projects }, pageId)
    if (from === null || from === into || !Object.hasOwn(projects, into)) continue
    const source = projects[from] as ProjectTabs
    const target = projects[into] as ProjectTabs
    const moving = source.tabs.filter((tab) => tab.id === pageId)
    projects = {
      ...projects,
      [from]: tabsModel.close(source, pageId),
      [into]: { ...target, tabs: [...target.tabs, ...moving] },
    }
  }
  return projects === state.projects ? state : { ...state, projects }
}

export function frontsUnheld(state: PlacesState, held: HeldPages): PlacesState {
  if (held.size === 0) return state
  let projects = state.projects
  for (const [project, tabs] of Object.entries(state.projects)) {
    const front = tabsModel.shownFront(tabs, !hasHome(project))
    const holder = front ? held.get(front.id) : undefined
    if (front === null || holder === undefined) continue
    const holding = tabIdOf(holder)
    const beside =
      projectOfKey(holder) === project && tabs.tabs.some((tab) => tab.id === holding)
        ? holding
        : tabsModel.neighbourOf(
            tabs.tabs.filter((tab) => tab.id === front.id || !held.has(tab.id)),
            front.id,
          )
    const next = tabsModel.select(tabs, beside)
    if (next !== tabs) projects = { ...projects, [project]: next }
  }
  return projects === state.projects ? state : { ...state, projects }
}

export function followedTab(
  state: PlacesState,
  at: FollowedTarget,
): tabsModel.ProjectTab | null {
  if (at.kind === "page") return pageTabOf(state, at.pageId)
  return at.kind === "chat" && at.lead ? null : tabsModel.arrivingTab(at)
}

export function handedOn(state: PlacesState, at: FollowedTarget | null): PlacesState {
  const from = shownTab(state)
  if (from === null || from.tab === null || !tabsModel.portable(from.tab))
    return followed(state, at)
  const { tab, project, parked } = from
  if (parked)
    return followed(
      { ...state, parking: parkingModel.unpark(state.parking, parked.key) },
      at,
    )
  const to = at?.project === project ? followedTab(state, at) : null
  return unlessRefused(state, () =>
    to === null
      ? follow(
          change(state, project, (tabs) => tabsModel.close(tabs, tab.id)),
          at,
        )
      : change(state, project, (tabs) => tabsModel.handOn(tabs, tab.id, to)),
  )
}

export function followed(state: PlacesState, at: FollowedTarget | null): PlacesState {
  return unlessRefused(state, () => follow(state, at))
}

function follow(state: PlacesState, at: FollowedTarget | null): PlacesState {
  if (at === null)
    return state.shown.kind === "panes" ? state : { ...state, shown: { kind: "panes" } }
  const moved = shownTab(state)?.parked
    ? { ...state, parking: parkingModel.hideParked(state.parking) }
    : state
  return change(moved, at.project, (tabs) =>
    at.kind === "page"
      ? tabsModel.select(tabs, at.pageId)
      : at.kind === "terminal"
        ? tabsModel.followTerminal(tabs, at.terminalId)
        : at.lead
          ? tabsModel.toLead(tabs)
          : tabsModel.followChat(tabs, at.sessionId),
  )
}

export function sessionsRenamed(
  state: PlacesState,
  renamed: ReadonlyMap<string, string>,
): PlacesState {
  let projects = state.projects
  for (const [project, tabs] of Object.entries(state.projects)) {
    const kept = [...renamed].reduce(
      (current, [from, to]) => tabsModel.renameSession(current, from, to),
      tabs,
    )
    if (kept !== tabs) projects = { ...projects, [project]: kept }
  }
  let parking = state.parking
  for (const [from, to] of renamed)
    parking = parkingModel.renameParkedSession(parking, from, to)
  return projects === state.projects && parking === state.parking
    ? state
    : { ...state, projects, parking }
}

export function sessionsGone(state: PlacesState, gone: ReadonlySet<string>): PlacesState {
  let projects = state.projects
  for (const [project, tabs] of Object.entries(state.projects)) {
    const kept = tabsModel
      .chatSessions(tabs)
      .filter((id) => gone.has(id))
      .reduce(tabsModel.dropSession, tabs)
    if (kept !== tabs) projects = { ...projects, [project]: kept }
  }
  const parking = parkedWithout(state.parking, (tab) =>
    tab.kind === "chat" ? gone.has(tab.sessionId) : false,
  )
  return projects === state.projects && parking === state.parking
    ? state
    : { ...state, projects, parking }
}

function parkedWithout(
  parking: Parking,
  gone: (tab: tabsModel.ProjectTab, project: string) => boolean,
): Parking {
  const parked = parking.parked.filter((each) => !gone(each.tab, each.project))
  if (parked.length === parking.parked.length) return parking
  const front = parked.some((each) => each.key === parking.front) ? parking.front : null
  return { parked, front }
}

export function parkedSessions(state: PlacesState): readonly string[] {
  return state.parking.parked.flatMap((each) =>
    each.tab.kind === "chat" ? [each.tab.sessionId] : [],
  )
}

export function parkedTerminals(state: PlacesState): readonly string[] {
  return state.parking.parked.flatMap((each) =>
    each.tab.kind === "terminal" ? [each.tab.terminalId] : [],
  )
}

export function terminalsGone(
  state: PlacesState,
  gone: ReadonlySet<string>,
): PlacesState {
  let projects = state.projects
  for (const [project, tabs] of Object.entries(state.projects)) {
    const kept = tabsModel
      .terminalTabs(tabs)
      .filter((id) => gone.has(id))
      .reduce(tabsModel.dropTerminal, tabs)
    if (kept !== tabs) projects = { ...projects, [project]: kept }
  }
  const parking = parkedWithout(state.parking, (tab) =>
    tab.kind === "terminal" ? gone.has(tab.terminalId) : false,
  )
  return projects === state.projects && parking === state.parking
    ? state
    : { ...state, projects, parking }
}

export function projectsGone(
  state: PlacesState,
  channels: ReadonlySet<string>,
): PlacesState {
  const live = {
    has: (project: string) =>
      spaceOf(project).kind !== "project" ||
      (channels.has(project) && !isDefaultChannel(project)),
  }
  const gone = [...Object.keys(state.projects), ...Object.keys(state.sorts)].filter(
    (project) => !live.has(project),
  )
  const shownGone =
    (state.shown.kind === "project" && !live.has(state.shown.project)) ||
    (state.shown.kind === "page" && !channels.has(state.shown.project))
  const parking = parkedWithout(state.parking, (_, project) => !live.has(project))
  if (gone.length === 0 && !shownGone && parking === state.parking) return state
  return {
    ...state,
    parking,
    shown: shownGone ? { kind: "all" } : state.shown,
    projects: Object.fromEntries(
      Object.entries(state.projects).filter(([project]) => live.has(project)),
    ),
    sorts: Object.fromEntries(
      Object.entries(state.sorts).filter(([project]) => live.has(project)),
    ),
  }
}

export const selectIssuesShown = (state: { issues: { places: PlacesState } }) =>
  state.issues.places.shown

const shownWithChats = ({ shown, appProjects }: PlacesState): string | null =>
  shown.kind === "project" && keepsChats(shown.project, appProjects)
    ? shown.project
    : null

export const selectHeldApps = createSelector(
  [
    (state: { issues: { places: PlacesState } }) => state.issues.places.projects,
    (state: { issues: { places: PlacesState } }) => state.issues.places.parking.parked,
    (state: { issues: { places: PlacesState } }) => state.issues.places.waiting,
    (state: { issues: { places: PlacesState } }) => shownWithChats(state.issues.places),
  ],
  (projects, parked, waiting, shown): readonly HeldPlace[] =>
    Object.entries(projects).flatMap(([project, { tabs }]) => {
      const space = spaceOf(project)
      if (space.kind !== "app" || space.appId === null) return []
      const aside =
        parked.filter((each) => each.project === project).length +
        waiting.filter((each) => each.place === project).length
      return [
        {
          appId: space.appId,
          tabs: tabs.length + aside,
          ...(project === shown ? { shown: true } : {}),
        },
      ]
    }),
)

export interface AppTab {
  readonly appId: string
  readonly tab: Extract<tabsModel.ProjectTab, { kind: "view" | "new" }>
}

export const selectAppTabs = createSelector(
  [
    (state: { issues: { places: PlacesState } }) => state.issues.places.projects,
    (state: { issues: { places: PlacesState } }) => state.issues.places.parking.parked,
  ],
  (projects, parked): readonly AppTab[] => {
    const open = [
      ...Object.entries(projects).flatMap(([project, { tabs }]) =>
        tabs.map((tab) => ({ project, tab })),
      ),
      ...parked,
    ].flatMap(({ project, tab }): (readonly [string, AppTab])[] => {
      if (tab.kind === "view") return [[tab.id, { appId: tab.appId, tab }]]
      const space = spaceOf(project)
      return tab.kind === "new" && space.kind === "app" && space.appId !== null
        ? [[tab.id, { appId: space.appId, tab }]]
        : []
    })
    return [...new Map(open).values()]
  },
)

export const selectLibraryOpening = (state: { issues: { places: PlacesState } }) =>
  state.issues.places.libraryOpening

export const selectCreating = (state: { issues: { places: PlacesState } }) =>
  state.issues.places.creating

export const selectProjectTabs = (
  state: { issues: { places: PlacesState } },
  project: string,
): ProjectTabs => tabsOf(state.issues.places, project)

export const selectChatsSort = (
  state: { issues: { places: PlacesState } },
  project: string,
): ChatsSort => chatsSortOf(state.issues.places, project)

export const selectAppProjects = (state: { issues: { places: PlacesState } }) =>
  state.issues.places.appProjects

export const selectKeepsChats = (
  state: { issues: { places: PlacesState } },
  space: string,
): boolean => keepsChats(space, state.issues.places.appProjects)

export const selectMayOpen = (
  state: { issues: { places: PlacesState } },
  space: string,
  kind: OpenKind,
): boolean => mayOpen(space, kind, state.issues.places)

export const selectPagesToKeep = createSelector(
  [
    (state: { issues: { places: PlacesState } }) => state.issues.places.projects,
    (state: { issues: { places: PlacesState } }) => state.issues.places.parking,
  ],
  (projects, parking) => openPagesIn({ projects, parking }),
)

export const selectOpenPages = createSelector(
  [
    (state: { readonly places: PlacesState }) => state.places.projects,
    (state: { readonly places: PlacesState }) => state.places.parking,
    (state: { readonly places: PlacesState }) => state.places.appProjects,
  ],
  (projects, parking, appProjects) =>
    tabsOpenInProjects({ projects, parking, appProjects }),
)
