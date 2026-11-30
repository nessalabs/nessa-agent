/**
 * The Issues layout (Settings › Workspace › Layout › Issues): a project's
 * issues as a board or a list, one issue as a page or a peek. Everything it
 * needs lives in this folder; the window touches it only through these
 * exports, so taking the folder out takes the layout out.
 */
export { issuesReducer, issuesActions } from "./adapters/store/issues-slice"
export type { IssuesSource } from "./application/ports"
export { IssuesProvider } from "./ui/issues-context"
export { IssuesLayout } from "./ui/issues-layout"
export { IssueSourceSetting, NewProjectIssueSource } from "./ui/issue-source"
export { useIssues } from "./ui/issues-context"
