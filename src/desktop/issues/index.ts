export {
  issuesReducer,
  issuesActions,
  issuesOpenedWith,
} from "./adapters/store/issues-store"
export { keptText } from "./model/kept-tabs"
export { selectOpenPages, selectOpenTabs } from "./adapters/store/places-slice"
export { withProjectTabs } from "./adapters/store/project-tabs-root"
export type { IssuesSource } from "./application/ports"
export { IssuesProvider } from "./ui/issues-context"
export const loadIssuesLayout = () =>
  import("./ui/issues-layout").then((module) => ({ default: module.IssuesLayout }))
export { useIssues } from "./ui/issues-context"
export { selectIssuesOfThread, type ThreadIssue } from "./adapters/store/issues-store"
export { ThreadAvatar } from "./ui/thread-avatar"
export { useAppPlaces } from "./ui/use-app-places"
export { usePagesInProjects } from "./ui/pages-in-projects"
export { useNeedsYouLink } from "./ui/needs-you-link"
export { DescriptionCut, WholeComment } from "./ui/issue-texts"
export { useShownChannel } from "./ui/shown-channel"
