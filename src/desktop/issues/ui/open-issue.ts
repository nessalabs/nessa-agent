export type OpenIssue = (issueId: string, inTab?: boolean) => void

export function inNewTab(event: {
  readonly metaKey: boolean
  readonly ctrlKey: boolean
}) {
  return event.metaKey || event.ctrlKey
}
