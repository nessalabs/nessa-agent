/**
 * Where a project takes its issues from: Nessa, which keeps them, or one
 * GitHub repository, which owns them while Nessa keeps the work on them. It
 * is chosen when a project is made (New project's Issues question) and
 * changed in the project's settings. The repositories offered are the ones
 * the gateway's GitHub sign-in reaches (`github.repositories`).
 *
 * The source itself is the project's copy's fact (`model/issue-source.ts`):
 * the feed says it, and this row only shows it and asks for a change.
 */
import { useEffect, useState, type KeyboardEvent } from "react"
import type { GithubRepositoriesResult } from "@nessa/client"
import { useWorkspaceSelector } from "../../workspace/adapters/store/hooks"
import { parseQualifiedId } from "../../workspace/model/gateway-id"
import { ItemRow, Choice } from "../../settings/ui/settings-controls"
import { refusalText } from "../model/board"
import { failureOf } from "../application/usecases/follow-project"
import { selectProjectSource, type IssuesState } from "../adapters/store/issues-slice"
import { useFollowProject, useIssues } from "./issues-context"

type GithubRepository = GithubRepositoriesResult["repositories"][number]

/** The repositories a gateway's sign-in reaches, as far as they were read. */
type Repositories =
  | { readonly state: "reading" }
  | { readonly state: "read"; readonly repositories: readonly GithubRepository[] }
  | { readonly state: "not-connected" }
  | { readonly state: "failed" }

/** Reads the repositories once per gateway; an answer for an earlier gateway is dropped. */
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

/** The choices a menu offers: Nessa, the repositories read, and the one chosen even when not listed. */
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

/**
 * New project's answer: Nessa, or a repository the sign-in reaches. Return
 * goes on to the next question, as every picked answer does.
 */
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
        Issues from
        <select
          aria-label="Issues from"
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

/**
 * The project settings row: where its issues come from now, changed in
 * place. It holds the project's feed while open and shows the source that
 * feed holds, so it reads nothing of its own: a change, or a refusal for a
 * change decided on an older version, is shown when the feed says it.
 */
export function IssueSourceSetting({ channelId }: { channelId: string }) {
  const issues = useIssues()
  const { gatewayId, rawId } = parseQualifiedId(channelId)
  const projectId = rawId === "" ? "default" : rawId
  // Looked up by id each time it is used: the context hands out a new port per call.
  const offered = issues.available && issues.gatewayById(gatewayId) !== undefined
  useFollowProject(offered ? channelId : null)
  const source = useWorkspaceSelector((state) =>
    selectProjectSource(state as unknown as { issues: IssuesState }, channelId),
  )
  const repositories = useRepositories(gatewayId)
  const [saving, setSaving] = useState(false)
  const [said, setSaid] = useState<string | null>(null)
  // The version a change was answered at, until the feed says it.
  const [awaiting, setAwaiting] = useState<number | null>(null)
  const unread = source === "unreadable"
  // A gateway with no source method keeps its issues in Nessa, as the board says too.
  const fixed = source !== undefined && source !== "unreadable" && source.fixed === true

  const gateway = offered ? issues.gatewayById(gatewayId) : undefined
  if (!gateway) return null
  const seen = source && source !== "unreadable" ? source : undefined
  const chosen = seen?.kind === "github" ? seen.repository : undefined
  const busy = saving || (awaiting !== null && (seen?.version ?? -1) < awaiting)

  const change = (next: string) => {
    if (busy || !seen || fixed) return
    const repository = repositoryOf(next)
    if (repository === chosen) return
    setSaving(true)
    setSaid(null)
    gateway
      .setSource({
        projectId,
        source: repository ? { kind: "github", repository } : { kind: "nessa" },
        sourceVersion: seen.version,
      })
      // The feed says the new source; the answer only says which version to wait for.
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
      aria-label="Issues"
      aria-busy={busy || undefined}
      data-channel-issues={channelId}
      data-issue-source={seen ? (chosen ? "github" : "nessa") : "unknown"}
    >
      <ItemRow
        label="Issues"
        detail={
          unread && !seen
            ? "Where its issues come from could not be read."
            : fixed
              ? "Nessa keeps them. This gateway can’t mirror a repository."
              : sourceDetail(repositories, chosen)
        }
        unavailable={busy || !seen || fixed}
        control={
          <Choice
            label="Issues from"
            value={seen ? (chosen ? github(chosen) : nessaChoice) : undefined}
            options={sourceOptions(repositories, chosen)}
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
