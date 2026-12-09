import * as React from "react"
import {
  AgentActionButton,
  AgentActionCard,
} from "../../provider-authentication/ui/agent-action-card"
import type { AgentInstallations } from "../application/agent-installations"
import type {
  AgentApiKeySink,
  AgentReadinessSource,
  ApiKeyAgent,
} from "../application/ports"
import {
  agentChoice,
  type AgentChoice,
  type AgentId,
  type AgentReadiness,
} from "../model/onboarding"
import { installationOutcomeText } from "./agent-downloads"
import { AgentDownloadProgress } from "./agent-download-progress"
import { useAgentDownloads } from "./use-agent-downloads"
import { AgentApiKeyForm } from "./agent-api-key-form"
import { AgentApiKeyAuditWarning, useAgentApiKeySave } from "./agent-api-key-save"

export interface AgentSetupSource {
  readonly apiKeys?: AgentApiKeySink
  readonly readiness: AgentReadinessSource
  readonly installations: AgentInstallations
  readonly signIn: (agent: AgentId) => Promise<void>
  readonly loginAvailable: () => Promise<boolean>
}

const Setup = React.createContext<AgentSetupSource | undefined>(undefined)

/** Native composition supplies setup; previews and remote browser views omit it. */
export function AgentSetupProvider({
  source,
  children,
}: {
  source?: AgentSetupSource
  children: React.ReactNode
}) {
  return <Setup.Provider value={source}>{children}</Setup.Provider>
}

const readinessText = (name: string): Record<AgentReadiness, string> => ({
  ready: "Ready. Send your message when you are ready.",
  "needs-authentication": "The runtime is installed. Sign in to your agent account next.",
  "not-installed": `Download ${name} to use it in Nessa.`,
  "not-configured": `${name} can’t run on this gateway.`,
  "not-supported": `${name} can’t run on this gateway.`,
  unknown: `Couldn’t check ${name}.`,
})

function keptKey(choice: AgentChoice): boolean {
  return choice.description.credential === "kept"
}

function keptKeyOnly(choice: AgentChoice): boolean {
  return (
    keptKey(choice) &&
    !choice.description.ownSignIn &&
    !choice.description.accountKinds.includes("folder")
  )
}

/** A setup action never resends the message whose refusal opened this view. */
export function SelectedAgentSetup({
  agent,
  recovery = false,
}: {
  agent: string
  /** First-use hints follow published missing-runtime/authentication answers. */
  recovery?: boolean
}) {
  const source = React.useContext(Setup)
  const choice = agentChoice(agent)
  if (!source || !choice) return null
  return (
    <SelectedSetup
      key={choice.id}
      agent={choice.id}
      choice={choice}
      name={choice.name}
      source={source}
      recovery={recovery}
    />
  )
}

/**
 * The setup card for a message refused because `refused` is not set up, for
 * the agent the chat runs `next`: the refused agent's recovery while it is
 * still the one chosen, and otherwise only the setup the newly chosen agent
 * still needs, which is none once it is ready.
 */
export function RefusedAgentSetup({
  refused,
  next,
}: {
  refused: string
  next: string | undefined
}) {
  const agent = next ?? refused
  return <SelectedAgentSetup agent={agent} recovery={agent === refused} />
}

function SelectedSetup({
  agent,
  choice,
  name,
  source,
  recovery,
}: {
  agent: AgentId
  choice: AgentChoice
  name: string
  source: AgentSetupSource
  recovery: boolean
}) {
  const credentials = useAgentApiKeySave(source.apiKeys)
  const [readiness, setReadiness] = React.useState<AgentReadiness>("unknown")
  const [checking, setChecking] = React.useState(true)
  // Undefined until the host answers, so neither sign-in nor key entry flashes.
  const [loginAvailable, setLoginAvailable] = React.useState<boolean>()
  const [signingIn, setSigningIn] = React.useState(false)
  const [loginFailed, setLoginFailed] = React.useState(false)
  const [closed, setClosed] = React.useState(false)
  const [keyAsked, setKeyAsked] = React.useState(false)
  const loginWorking = React.useRef(false)
  const generation = React.useRef(0)
  const revision = React.useRef(0)
  const check = React.useCallback(async () => {
    const request = ++revision.current
    const lifetime = generation.current
    setChecking(true)
    const answer = await source.readiness.read().catch(() => ({ ok: false as const }))
    if (lifetime !== generation.current || request !== revision.current) return
    setReadiness(
      answer.ok && Object.hasOwn(answer.agents, agent)
        ? (answer.agents[agent] ?? "unknown")
        : "unknown",
    )
    setChecking(false)
    // Login-launch availability is independent of a runtime readiness answer.
    void source
      .loginAvailable()
      .catch(() => false)
      .then((available) => {
        if (lifetime === generation.current && request === revision.current)
          setLoginAvailable(available)
      })
  }, [source, agent])
  const downloads = useAgentDownloads(source.installations, () => void check())
  React.useEffect(() => {
    generation.current += 1
    setReadiness("unknown")
    loginWorking.current = false
    setSigningIn(false)
    setLoginFailed(false)
    void check()
    return () => {
      generation.current += 1
    }
  }, [check])
  const offer = downloads.offers?.find((offer) => offer.agent === agent)
  const retainedResult =
    downloads.outcome?.status === "failed" ||
    (downloads.outcome?.status === "installed" && downloads.outcome.cleanupPending)
  if (closed) return null
  if (
    !recovery &&
    readiness !== "not-installed" &&
    readiness !== "needs-authentication" &&
    downloads.pending === undefined &&
    !retainedResult &&
    !credentials.auditFailure &&
    !loginFailed
  )
    return null
  const keyOnly = keptKeyOnly(choice)
  const keyBesideSignIn =
    keptKey(choice) && choice.description.ownSignIn && loginAvailable === true
  const keyAgent: ApiKeyAgent | undefined =
    keyOnly ||
    (keptKey(choice) && loginAvailable === false) ||
    (keyBesideSignIn && keyAsked)
      ? agent
      : undefined
  const primary =
    readiness === "not-installed" && offer && !offer.installed ? (
      <AgentActionButton
        disabled={downloads.pending !== undefined || checking}
        onClick={() => downloads.install(agent)}
      >
        {downloads.pending
          ? "Downloading…"
          : `Download ${name} · ${Math.ceil(offer.archiveBytes / 1_000_000)} MB`}
      </AgentActionButton>
    ) : readiness === "needs-authentication" && !keyOnly && loginAvailable === true ? (
      <AgentActionButton
        disabled={signingIn}
        onClick={async () => {
          if (loginWorking.current) return
          loginWorking.current = true
          const lifetime = generation.current
          setSigningIn(true)
          setLoginFailed(false)
          try {
            await source.signIn(agent)
          } catch {
            if (generation.current === lifetime) setLoginFailed(true)
          }
          if (generation.current !== lifetime) return
          loginWorking.current = false
          setSigningIn(false)
          void check()
        }}
      >
        {signingIn ? "Opening sign-in…" : `Sign in to ${name}`}
      </AgentActionButton>
    ) : null
  return (
    <section aria-label={`${name} setup`} className="mb-2">
      <AgentActionCard
        label={`${name} setup steps`}
        title={
          <span role="status" aria-live="polite">
            {downloads.pending ? (
              <AgentDownloadProgress name={name} archiveBytes={offer?.archiveBytes} />
            ) : checking ? (
              `Checking ${name} setup…`
            ) : (
              readinessText(name)[readiness]
            )}
          </span>
        }
        actions={
          <>
            {primary}
            <AgentActionButton
              quiet={primary !== null}
              disabled={checking || downloads.pending !== undefined}
              onClick={() => {
                downloads.refresh()
                void check()
              }}
            >
              Retry
            </AgentActionButton>
            <AgentActionButton quiet onClick={() => setClosed(true)}>
              Close
            </AgentActionButton>
          </>
        }
      >
        {downloads.outcome ? <p>{installationOutcomeText(downloads.outcome)}</p> : null}
        {readiness === "needs-authentication" &&
        source.apiKeys &&
        keyBesideSignIn &&
        !keyAsked ? (
          <p className="agent-action-card-disclosure">
            <AgentActionButton quiet onClick={() => setKeyAsked(true)}>
              Use an API key instead
            </AgentActionButton>
          </p>
        ) : null}
        {readiness === "needs-authentication" && source.apiKeys && keyAgent ? (
          <AgentApiKeyForm
            agent={keyAgent}
            agentName={name}
            hint={choice.description.keyHint}
            onSave={credentials.save}
            onSaved={check}
          />
        ) : null}
        <AgentApiKeyAuditWarning failure={credentials.auditFailure} />
        {loginFailed ? <p>Sign-in could not be opened. Try again.</p> : null}
      </AgentActionCard>
    </section>
  )
}
