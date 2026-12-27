export { SubagentsProvider } from "./adapters/react/source-context"
export {
  joinSubagentSources,
  joinedSubagentId,
  RepeatedSubagentSourceKey,
  sampleSubagentKey,
  splitJoinedSubagentId,
  subagentsPluginId,
  unreadSubagentSource,
  type SubagentLog,
  type SubagentRead,
  type SubagentSource,
} from "./application/ports"
export { subagentsPlugin } from "./ui/plugin"
export { useOpenSubagent } from "./ui/use-open-subagent"
