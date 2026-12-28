import { useClock, useVisibilityPoll } from "../../../clock"
import { useVaultUnlock } from "../../../vault"
import { useContext, useEffect, useMemo, useRef, useState } from "react"
import { PairingCode } from "@nessa-ui/react/pairing-code"
import type { GithubGateway } from "../adapters/github-gateway"
import type { GithubOutcome, GithubView } from "../model/github"
import { setting } from "../model/settings-catalogue"
import { GithubLiveHelp } from "./github-live-help"
import { FoundSetting, ItemRow, RowAction, RowLink, Toggle } from "./settings-controls"
import { GlyphMark, ServiceMark } from "./service-mark"
import { GithubContext } from "./settings-wiring"

type Phase =
  | { readonly kind: "reading" }
  | { readonly kind: "unread"; readonly sentence: string }
  | {
      readonly kind: "ready"
      readonly view: GithubView
      readonly busy?: boolean
      readonly failed?: string
      readonly unread?: string
    }

type Request = { readonly kind: "read" } | { readonly kind: "act" }

const revocation =
  "Disconnecting forgets the sign-in on this gateway. To revoke it on GitHub, use Settings › Applications there."

export function GithubRow() {
  const { gateway: source, avatar: Avatar } = useContext(GithubContext)
  const ensure = useVaultUnlock()
  const now = useClock()
  const gateway = useMemo(() => {
    if (!source) return undefined
    const ask = async (work: () => Promise<GithubOutcome>): Promise<GithubOutcome> => {
      if (!(await ensure()))
        return { ok: false, sentence: "Unlock Nessa to access GitHub." }
      return work()
    }
    return {
      pollMs: source.pollMs,
      read: () => ask(() => source.read()),
      connect: () => ask(() => source.connect()),
      cancel: () => ask(() => source.cancel()),
      disconnect: () => ask(() => source.disconnect()),
      liveEvents: (enabled: boolean, acceptGaps?: boolean) =>
        ask(() => source.liveEvents(enabled, acceptGaps)),
    }
  }, [source, ensure])

  const found = useContext(FoundSetting) === "github"
  const entry = setting("github")
  const [phase, setPhase] = useState<Phase>({ kind: "reading" })
  const latest = useRef<Request>({ kind: "read" })
  const reading = useRef(false)
  const read = useRef<() => void>(() => undefined)
  useEffect(() => {
    if (!gateway) return
    let current = true
    read.current = () => {
      if (latest.current.kind === "act" || reading.current) return
      const request: Request = { kind: "read" }
      latest.current = request
      reading.current = true
      void gateway.read().then((outcome) => {
        reading.current = false
        if (!current || request !== latest.current) return
        setPhase((previous) => settled(previous, outcome))
      })
    }
    setPhase({ kind: "reading" })
    read.current()
    return () => {
      current = false
      reading.current = false
      latest.current = { kind: "read" }
      read.current = () => undefined
    }
  }, [gateway])
  const waiting = phase.kind === "ready" && phase.view.kind === "connecting"
  useVisibilityPoll({
    enabled: Boolean(gateway),
    intervalMs: gateway && waiting ? gateway.pollMs : 0,
    onPoll: () => read.current(),
    refreshOnFocus: true,
    refreshOnVisible: true,
  })
  const deadline = useRef<{ code: string; at: number } | null>(null)
  if (phase.kind === "ready" && phase.view.kind === "connecting") {
    const { userCode, expiresInSeconds } = phase.view
    if (deadline.current?.code !== userCode)
      deadline.current = { code: userCode, at: now() + expiresInSeconds * 1_000 }
  }

  const act = (action: (gateway: GithubGateway) => Promise<GithubOutcome>) => {
    if (!gateway || phase.kind !== "ready" || latest.current.kind === "act") return
    const request: Request = { kind: "act" }
    latest.current = request
    const view = phase.view
    setPhase({ kind: "ready", view, busy: true })
    void action(gateway).then(async (outcome) => {
      if (request !== latest.current) return
      if (outcome.ok) {
        latest.current = { kind: "read" }
        setPhase({ kind: "ready", view: outcome.view })
        return
      }
      const again = await gateway.read()
      if (request !== latest.current) return
      latest.current = { kind: "read" }
      setPhase(
        again.ok
          ? { kind: "ready", view: again.view, failed: outcome.sentence }
          : { kind: "ready", view, failed: outcome.sentence },
      )
    })
  }

  if (!gateway || phase.kind === "reading")
    return (
      <ItemRow
        setting="github"
        found={found}
        leading={<ServiceMark service="github" />}
        label={entry.label}
        detail={gateway ? "Loading…" : entry.detail}
        unavailable
        data-github-state={gateway ? "reading" : "absent"}
      />
    )
  if (phase.kind === "unread")
    return (
      <ItemRow
        setting="github"
        found={found}
        leading={<ServiceMark service="github" />}
        label={entry.label}
        detail={phase.sentence}
        data-github-state="unread"
        control={<RowAction onClick={() => read.current()}>Try again</RowAction>}
      />
    )
  const { view, busy } = phase
  const failed = phase.unread ?? phase.failed
  switch (view.kind) {
    case "signedOut":
      return (
        <ItemRow
          setting="github"
          found={found}
          leading={<ServiceMark service="github" />}
          label={entry.label}
          detail={failed ?? view.ended ?? entry.detail}
          data-github-state="signed-out"
          control={
            <RowAction disabled={busy} onClick={() => act((each) => each.connect())}>
              Connect…
            </RowAction>
          }
        />
      )
    case "connecting":
      return (
        <ItemRow
          setting="github"
          found={found}
          leading={<ServiceMark service="github" />}
          label={entry.label}
          detail={failed ?? "Enter this code on GitHub."}
          data-github-state="connecting"
          control={
            <RowAction disabled={busy} onClick={() => act((each) => each.cancel())}>
              Cancel
            </RowAction>
          }
        >
          <PairingCode
            data-github-code={view.userCode}
            code={symbols(view.userCode)}
            expiresAt={deadline.current?.at ?? now()}
            actions={
              <RowLink href={view.verificationUri} data-github-open>
                Open GitHub
              </RowLink>
            }
          />
        </ItemRow>
      )
    case "connected":
      return (
        <>
          <ItemRow
            setting="github"
            found={found}
            label={entry.label}
            leading={<Avatar id={view.accountId} login={view.login} />}
            detail={
              <>
                {failed ??
                  [`@${view.login}`, view.unrecorded].filter(Boolean).join(" · ")}
                <span className="sr-only"> {revocation}</span>
              </>
            }
            data-github-state="connected"
            control={
              <RowAction disabled={busy} onClick={() => act((each) => each.disconnect())}>
                Disconnect
              </RowAction>
            }
          />
          <ItemRow
            leading={<GlyphMark icon="repositories" />}
            label="Repositories"
            detail="The ones Nessa can open on GitHub."
            control={
              <RowLink href={view.installUrl} data-github-repositories>
                Choose<span className="sr-only"> repositories</span>…
              </RowLink>
            }
          />
          <ItemRow
            data-github-live
            leading={<GlyphMark icon="refresh" />}
            label="Live GitHub events"
            detail={
              view.liveEvents
                ? view.liveEvents.gaps
                  ? "Offline history expired. Resume with retained events."
                  : `PR, issue and CI updates.${view.liveEvents.enabled ? ` ${view.liveEvents.repositories} ${view.liveEvents.repositories === 1 ? "repository" : "repositories"}.` : ""}`
                : "Not available in this build."
            }
            control={
              <>
                <GithubLiveHelp
                  key="help"
                  refresh={
                    view.liveEvents?.enabled
                      ? () => act((each) => each.liveEvents(true))
                      : undefined
                  }
                  disabled={busy}
                />
                <Toggle
                  key="switch"
                  label="Enable live GitHub events"
                  checked={view.liveEvents?.enabled ?? false}
                  disabled={busy || !view.liveEvents}
                  onChange={(enabled) => act((each) => each.liveEvents(enabled))}
                />
              </>
            }
          >
            {view.liveEvents?.gaps ? (
              <RowAction
                disabled={busy}
                onClick={() => act((each) => each.liveEvents(true, true))}
              >
                Continue with retained events
              </RowAction>
            ) : undefined}
          </ItemRow>
        </>
      )
  }
}

function settled(previous: Phase, outcome: GithubOutcome): Phase {
  if (previous.kind !== "ready")
    return outcome.ok
      ? { kind: "ready", view: outcome.view }
      : { kind: "unread", sentence: outcome.sentence }
  if (!outcome.ok) return { ...previous, unread: outcome.sentence }
  return {
    kind: "ready",
    view: outcome.view,
    failed: outcome.view.kind === previous.view.kind ? previous.failed : undefined,
  }
}

function symbols(code: string): string {
  return code.length === 9 && code[4] === "-"
    ? `${code.slice(0, 4)}${code.slice(5)}`
    : code
}
