import { useEffect, useState, type KeyboardEvent } from "react"
import type { GithubRepositoriesResult } from "@nessa/client"
import { useWorkspaceSelector } from "../../workspace/adapters/store/hooks"
import { parseQualifiedId } from "../../workspace/model/gateway-id"
import { ItemRow, Choice } from "../../settings/ui/settings-controls"
import { refusalText } from "../model/board"
import { failureOf } from "../application/usecases/follow-project"
import { selectProjectSource, type IssuesState } from "../adapters/store/issues-store"
import { useFollowProject, useIssues } from "./issues-context"

type GithubRepository = GithubRepositoriesResult["repositories"][number]

type Repositories =
  | { readonly state: "reading" }
  | { readonly state: "read"; readonly repositories: readonly GithubRepository[] }
  | { readonly state: "not-connected" }
  | { readonly state: "failed" }

function useRepositories(gatewayId: string): Repositories {
  const issues = useIssues()
  const [read, setRead] = useState<{ gatewayId: string; repositories: Repositories }>({
    gatewayId,
    repositories: { state: "reading" },
  })
  useEffect(() => {
    let current = true
    const gateway = issues.gatewayById(gatewayId)
    if (!gateway) {
      setRead({ gatewayId, repositories: { state: "failed" } })
      return
    }
    setRead({ gatewayId, repositories: { state: "reading" } })
    gateway.repositories().then(
      (answer) => {
        if (!current) return
        setRead({
          gatewayId,
          repositories: {
            state: "read",
            repositories: answer.repositories.filter((each) => !each.archived),
          },
        })
      },
      (error: unknown) => {
        if (!current) return
        const refusal = (error as { refusal?: string }).refusal
        setRead({
          gatewayId,
          repositories: {
            state: refusal === "github_not_connected" ? "not-connected" : "failed",
          },
        })
      },
    )
    return () => {
      current = false
    }
  }, [issues, gatewayId])
  return read.gatewayId === gatewayId ? read.repositories : { state: "reading" }
}

const nessaChoice = "nessa"
const github = (repository: string) => `github:${repository}`

function sourceOptions(
  repositories: Repositories,
  chosen: string | undefined,
): { id: string; label: string }[] {
  const listed = repositories.state === "read" ? repositories.repositories : []
  const names = listed.map((each) => each.fullName)
  if (chosen && !names.includes(chosen)) names.unshift(chosen)
  return [
    { id: nessaChoice, label: "Nessa" },
    ...names.map((name) => ({ id: github(name), label: `GitHub · ${name}` })),
  ]
}

function repositoryOf(id: string): string | undefined {
  return id.startsWith("github:") ? id.slice("github:".length) : undefined
}

function sourceDetail(repositories: Repositories, chosen: string | undefined): string {
  if (chosen) return "GitHub owns the issues; Nessa keeps the work on them."
  switch (repositories.state) {
    case "not-connected":
      return "Nessa keeps them. Connect GitHub in Settings to mirror a repository."
    case "failed":
      return "Nessa keeps them. GitHub’s repositories could not be read."
    case "reading":
    case "read":
      return "Nessa keeps them."
  }
}

export function NewProjectIssueSource({
  gatewayId,
  repository,
  disabled,
  onChange,
  onKeyDown,
}: {
  gatewayId: string
  repository: string | undefined
  disabled: boolean
  onChange: (repository: string | undefined) => void
  onKeyDown: (event: KeyboardEvent<HTMLElement>) => void
}) {
  const repositories = useRepositories(gatewayId)
  const options = sourceOptions(repositories, repository)
  return (
    <div
      className="new-channel-placement"
      data-answers
      tabIndex={-1}
      onKeyDown={onKeyDown}
    >
      <label>
        Tasks from
        <select
          aria-label="Tasks from"
          data-new-channel-issues=""
          value={repository ? github(repository) : nessaChoice}
          disabled={disabled}
          onChange={(event) => onChange(repositoryOf(event.target.value))}
        >
          {options.map((option) => (
            <option key={option.id} value={option.id}>
              {option.label}
            </option>
          ))}
        </select>
      </label>
      <p className="new-channel-hint">{sourceDetail(repositories, repository)}</p>
    </div>
  )
}

export function IssueSourceSetting({ channelId }: { channelId: string }) {
  const issues = useIssues()
  const { gatewayId } = parseQualifiedId(channelId)
  const offered = issues.available && issues.gatewayById(gatewayId) !== undefined
  useFollowProject(offered ? channelId : null)
  const source = useWorkspaceSelector((state) =>
    selectProjectSource(state as unknown as { issues: IssuesState }, channelId),
  )
  const repositories = useRepositories(gatewayId)
  const [saving, setSaving] = useState(false)
  const [said, setSaid] = useState<string | null>(null)
  const [awaiting, setAwaiting] = useState<number | null>(null)
  const unread = source === "unreadable"
  const fixed = source !== undefined && source !== "unreadable" && source.fixed === true

  const gateway = offered ? issues.gatewayById(gatewayId) : undefined
  if (!gateway) return null
  const seen = source && source !== "unreadable" ? source : undefined
  const external = seen?.kind === "provider"
  const provider = seen?.availableProvider
  const chosen = seen?.kind === "github" ? seen.repository : undefined
  const busy = saving || (awaiting !== null && (seen?.version ?? -1) < awaiting)

  const change = (next: string) => {
    if (busy || !seen || fixed) return
    const repository = repositoryOf(next)
    if (next === "provider" && (!provider || external)) return
    if (next !== "provider" && !external && repository === chosen) return
    setSaving(true)
    setSaid(null)
    gateway
      .setSource({
        project: channelId,
        source:
          next === "provider" && provider
            ? { kind: "provider", providerId: provider }
            : repository
              ? { kind: "github", repository }
              : { kind: "nessa" },
        sourceVersion: seen.version,
      })
      .then((answer) => setAwaiting(answer.sync.sourceVersion))
      .catch((error: unknown) => {
        const failure = failureOf(error)
        setSaid(
          failure.kind === "final" && failure.code === "issue_source_stale"
            ? "It was changed meanwhile. This is where it stands now."
            : failure.kind === "lost"
              ? "Nessa didn’t answer. Try again in a moment."
              : refusalText(failure.code),
        )
      })
      .finally(() => setSaving(false))
  }

  return (
    <div
      role="group"
      aria-label="Tasks"
      aria-busy={busy || undefined}
      data-channel-issues={channelId}
      data-issue-source={seen?.kind ?? "unknown"}
    >
      <ItemRow
        label="Tasks"
        detail={
          unread && !seen
            ? "Where its tasks come from could not be read."
            : fixed
              ? "Nessa keeps them. This gateway can’t mirror a repository."
              : external
                ? provider
                  ? "Manage these tasks in the provider."
                  : "Provider unavailable. Select Nessa to disconnect."
                : sourceDetail(repositories, chosen)
        }
        unavailable={busy || !seen || fixed}
        control={
          <Choice
            label="Tasks from"
            value={
              external
                ? "provider"
                : seen
                  ? chosen
                    ? github(chosen)
                    : nessaChoice
                  : undefined
            }
            options={[
              ...(external
                ? [{ id: nessaChoice, label: "Nessa" }]
                : sourceOptions(repositories, chosen)),
              ...(external || (provider && seen?.kind === "nessa")
                ? [
                    {
                      id: "provider",
                      label: provider ? "Provider · " + provider : "External provider",
                    },
                  ]
                : []),
            ]}
            onChange={change}
            placeholder="Reading…"
          />
        }
      />
      {said ? (
        <p role="alert" className="channel-settings-failure">
          {said}
        </p>
      ) : null}
    </div>
  )
}
