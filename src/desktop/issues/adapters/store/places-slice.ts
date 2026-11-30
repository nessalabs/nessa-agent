import { createSlice, isAnyOf, type PayloadAction } from "@reduxjs/toolkit"
import { workspaceActions } from "../../../workspace/adapters/store/slice"

export type IssuesScope = "all" | "project"

export type AgentsFilter = "all" | "needsYou"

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
}

const initialState: PlacesState = { shown: { kind: "issues", scope: "project" } }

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

const placesSlice = createSlice({
  name: "issues/places",
  initialState,
  reducers: {
    shown: (state, { payload }: PayloadAction<IssuesShown>) => ({
      ...state,
      shown: payload,
    }),
  },
  extraReducers: (builder) =>
    builder
      .addMatcher(goesToPanes, (state) =>
        state.shown.kind === "panes" || state.shown.kind === "agents"
          ? state
          : { ...state, shown: { kind: "panes" } },
      )
      .addMatcher(goesToIssues, (state) =>
        state.shown.kind === "issues" && state.shown.scope === "project"
          ? state
          : { ...state, shown: { kind: "issues", scope: "project" } },
      ),
})

export const placesActions = placesSlice.actions
export const placesReducer = placesSlice.reducer

export const selectIssuesShown = (state: { issues: { places: PlacesState } }) =>
  state.issues.places.shown
