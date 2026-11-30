import { createSlice, isAnyOf, type PayloadAction } from "@reduxjs/toolkit"
import { workspaceActions } from "../../../workspace/adapters/store/slice"
import type { AgentsFilter } from "../../model/agents-place"

export type IssuesScope = "all" | "project"

export type { AgentsFilter }

export type IssuesShown =
  | { readonly kind: "issues"; readonly scope: IssuesScope }
  | {
      readonly kind: "page"
      readonly project: string
      readonly issueId: string
      readonly from?: IssuesScope
    }
  | { readonly kind: "agents"; readonly filter: AgentsFilter }
  | { readonly kind: "panes" }

export interface PlacesState {
  readonly shown: IssuesShown
  readonly agentsChat: boolean
}

const initialState: PlacesState = {
  shown: { kind: "issues", scope: "project" },
  agentsChat: false,
}

const goesToPanes = isAnyOf(
  workspaceActions.focusPane,
  workspaceActions.openSession,
  workspaceActions.openTerminal,
  workspaceActions.openedBeside,
  workspaceActions.openedTerminalBeside,
  workspaceActions.sessionDropped,
  workspaceActions.draftCreated,
  workspaceActions.widgetOpened,
  workspaceActions.channelOpened,
)
const goesToIssues = isAnyOf(workspaceActions.selectChannel)
export const closesChat = isAnyOf(
  workspaceActions.paneClosed,
  workspaceActions.closeInFront,
)

const placesSlice = createSlice({
  name: "issues/places",
  initialState,
  reducers: {
    shown: (state, { payload }: PayloadAction<IssuesShown>) => ({
      ...state,
      shown: payload,
      agentsChat: false,
    }),
    agentsBack: (state) => (state.agentsChat ? { ...state, agentsChat: false } : state),
  },
  extraReducers: (builder) =>
    builder
      .addMatcher(goesToPanes, (state) => {
        if (state.shown.kind === "agents")
          return state.agentsChat ? state : { ...state, agentsChat: true }
        return state.shown.kind === "panes"
          ? state
          : { ...state, shown: { kind: "panes" } }
      })
      .addMatcher(closesChat, (state) =>
        state.agentsChat ? { ...state, agentsChat: false } : state,
      )
      .addMatcher(goesToIssues, (state) =>
        state.shown.kind === "issues" &&
        state.shown.scope === "project" &&
        !state.agentsChat
          ? state
          : { ...state, shown: { kind: "issues", scope: "project" }, agentsChat: false },
      ),
})

export const placesActions = placesSlice.actions
export const placesReducer = placesSlice.reducer

export const selectIssuesShown = (state: { issues: { places: PlacesState } }) =>
  state.issues.places.shown

export const selectAgentsChat = (state: { issues: { places: PlacesState } }) =>
  state.issues.places.agentsChat
