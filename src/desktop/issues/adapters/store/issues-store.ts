import { combineReducers } from "@reduxjs/toolkit"
import { copiesActions, copiesReducer, type CopiesState } from "./issues-slice"
import { placesActions, placesReducer, type PlacesState } from "./places-slice"

export interface IssuesState {
  readonly copies: CopiesState
  readonly places: PlacesState
}

export const issuesReducer = combineReducers({
  copies: copiesReducer,
  places: placesReducer,
})

export const issuesActions = { ...copiesActions, ...placesActions }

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
  selectAgentsChat,
  selectIssuesShown,
  type AgentsFilter,
  type IssuesScope,
  type IssuesShown,
} from "./places-slice"
export { selectIssuesOfThread, type ThreadIssue } from "./thread-issues"
