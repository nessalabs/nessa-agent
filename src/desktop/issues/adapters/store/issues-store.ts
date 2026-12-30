import { combineReducers } from "@reduxjs/toolkit"
import type { GithubSheet } from "../../model/github-sheet"
import { githubSheetActions, githubSheetReducer } from "./github-sheet-slice"
import { copiesActions, copiesReducer, type CopiesState } from "./issues-slice"
import { tabsKept } from "../../model/kept-tabs"
import {
  placesActions,
  placesOpenedWith,
  placesReducer,
  type PlacesState,
} from "./places-slice"

export interface IssuesState {
  readonly copies: CopiesState
  readonly places: PlacesState
  readonly github: GithubSheet
}

export const issuesReducer = combineReducers({
  copies: copiesReducer,
  places: placesReducer,
  github: githubSheetReducer,
})

export function issuesOpenedWith(kept: string | null): IssuesState {
  const empty = issuesReducer(undefined, { type: "issues/opened" })
  return { ...empty, places: placesOpenedWith(tabsKept(kept)) }
}

export const issuesActions = { ...copiesActions, ...placesActions, ...githubSheetActions }

export {
  cardFromIssue,
  issuesEvents,
  selectProjectCopy,
  selectProjectNotice,
  selectProjectSource,
  selectSourceKind,
  selectSourceSync,
  type IssueDetailData,
  type IssueSourceKind,
  type IssuesCopy,
  type IssuesNotice,
  type KnownSource,
} from "./issues-slice"
export {
  selectChatsSort,
  selectCreating,
  selectIssuesShown,
  selectLibraryOpening,
  selectProjectTabs,
  shownTab,
  type IssuesShown,
} from "./places-slice"
export { selectGithubSheet } from "./github-sheet-slice"
export { selectIssuesOfThread, type ThreadIssue } from "./thread-issues"
