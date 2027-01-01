import { useEffect, useState } from "react"
import { refusalCode, type GithubListRepositoriesResult } from "@nessa/client/internal"
import { useWorkspaceSelector } from "../../workspace/adapters/store/hooks"
import { parseQualifiedId } from "../../workspace/model/gateway-id"
import { ItemRow, Choice } from "../../settings/ui/settings-controls"
import { ChoiceMenu } from "../../ui/choice-menu"
import { refusalText } from "../model/board"
import { failureOf } from "../application/usecases/follow-project"
import { selectProjectSource, type IssuesState } from "../adapters/store/issues-store"
import { PlaceGlyph } from "./issue-glyphs"
import { useFollowProject, useIssues } from "./issues-context"

type GithubRepository = GithubListRepositoriesResult["items"][number]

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
            repositories: answer.items.filter((each) => !each.archived),
          },
        })
      },
      (error: unknown) => {
        if (!current) return
        setRead({
          gatewayId,
          repositories: {
            state:
              refusalCode(error) === "github_not_connected" ? "not-connected" : "failed",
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

function sourceDetail(
  repositories: Repositories,
  chosen: string | undefined,
): string | undefined {
  if (chosen) return undefined
  switch (repositories.state) {
    case "not-connected":
      return "Connect GitHub in Settings to use a repository."
    case "failed":
      return "Couldn’t read GitHub repositories."
    case "reading":
    case "read":
      return undefined
  }
}

export function NewProjectIssueSource({
  gatewayId,
  repository,
  disabled,
  onChange,
}: {
  gatewayId: string
  repository: string | undefined
  disabled: boolean
  onChange: (repository: string | undefined) => void
}) {
  const repositories = useRepositories(gatewayId)
  const unread = repositories.state === "failed"
  const sources = sourceOptions(repositories, repository)
  if (sources.length === 1 && !unread) return null
  const options = [
    ...sources.map(({ id, label }) => ({
      id,
      label: id === nessaChoice ? "Tasks in Nessa" : (repositoryOf(id) ?? label),
    })),
    ...(unread
      ? [{ id: "unread", label: "Couldn’t read GitHub repositories", disabled: true }]
      : []),
  ]
  return (
    <ChoiceMenu
      tone="quiet"
      label="Tasks from"
      className="new-project-option"
      value={repository ? github(repository) : nessaChoice}
      options={options.map((option) => ({
        ...option,
        face: (
          <span className="new-project-face" title={option.label}>
            <PlaceGlyph name="issues" />
            <span>{option.label}</span>
          </span>
        ),
      }))}
      disabled={disabled}
      onChange={(next) => onChange(repositoryOf(next))}
    />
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
        ifSourceRevision: seen.version,
      })
      .then((answer) => setAwaiting(answer.sync.sourceRevision))
      .catch((error: unknown) => {
        const failure = failureOf(error)
        setSaid(
          failure.kind === "final" && failure.code === "revision_moved"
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
            ? "Couldn’t read where tasks come from."
            : fixed
              ? "This gateway can’t use GitHub."
              : external
                ? provider
                  ? "Managed in the provider."
                  : "Provider unavailable. Pick Nessa to disconnect."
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
