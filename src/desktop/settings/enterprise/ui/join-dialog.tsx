import { useEffect, useReducer, useRef } from "react"
import { adminRefusalText } from "../model/admin-refusals"
import { codeOf, type EnterpriseAdmin } from "../adapters/enterprise-admin"
import type { WaitingInvite } from "../model/enterprise-admin"
import { closedJoin, joinFlow, type JoinEvent, type JoinState } from "../model/join-flow"
import { DialogStep, TextInput } from "./dialog-step"

export function JoinDialog({
  admin,
  waiting,
  onJoined,
  onChanged,
  onCancel,
}: {
  admin: EnterpriseAdmin
  waiting?: WaitingInvite
  onJoined: () => void
  onChanged: () => void
  onCancel: () => void
}) {
  const [state, dispatch] = useReducer(joinFlow, closedJoin, (closed) =>
    joinFlow(closed, { kind: "open", ...(waiting && { waiting }) }),
  )
  const mounted = useRef(true)
  useEffect(() => {
    mounted.current = true
    return () => {
      mounted.current = false
    }
  }, [])
  const send = (event: JoinEvent) => dispatch(event)
  const inspect = () => {
    if (state.kind !== "token" || state.token.trim() === "") return
    const version = state.next
    const token = state.token.trim()
    send({ kind: "inspect" })
    admin.inspectInvite(token).then(
      (invite) => send({ kind: "inspected", version, invite }),
      (error: unknown) => send({ kind: "failed", version, code: codeOf(error) }),
    )
  }
  const join = () => {
    if (state.kind !== "review") return
    const version = state.next
    const token = state.token
    send({ kind: "join" })
    admin.join(token).then(
      () => {
        onChanged()
        if (!mounted.current) return
        send({ kind: "joined", version })
        onJoined()
      },
      (error: unknown) => send({ kind: "failed", version, code: codeOf(error) }),
    )
  }
  return (
    <Step
      state={state}
      starts={waiting}
      send={send}
      inspect={inspect}
      join={join}
      onCancel={onCancel}
    />
  )
}

function Step({
  state,
  starts,
  send,
  inspect,
  join,
  onCancel,
}: {
  state: JoinState
  starts: WaitingInvite | undefined
  send: (event: JoinEvent) => void
  inspect: () => void
  join: () => void
  onCancel: () => void
}) {
  if (state.kind === "unavailable")
    return (
      <DialogStep
        title="Join an enterprise"
        next={undefined}
        nextLabel="Join"
        onCancel={onCancel}
      >
        <p className="teams-empty">This gateway can’t join an enterprise yet.</p>
      </DialogStep>
    )
  if (state.kind === "review" || state.kind === "joining") {
    const starting = state.token === starts?.token
    const verb = starting ? "Start" : "Join"
    return (
      <DialogStep
        title={`${verb} ${state.invite.enterpriseName}?`}
        {...(!starting && { back: () => send({ kind: "back" }) })}
        nextLabel={verb}
        next={state.kind === "review" ? join : undefined}
        onCancel={onCancel}
      >
        <div className="teams-card">
          <div className="teams-item">
            <span className="teams-row-text">
              <span className="teams-row-name">{state.invite.organizationName}</span>
            </span>
            <span className="teams-row-side">Your organization</span>
          </div>
          <div className="teams-item">
            <span className="teams-row-text">
              <span className="teams-row-name">
                {new URL(state.invite.authorityOrigin).host}
              </span>
            </span>
            <span className="teams-row-side enterprise-fingerprint">
              {state.invite.fingerprint}
            </span>
          </div>
        </div>
        {state.kind === "review" && state.code ? (
          <p className="teams-refusal" role="status">
            {adminRefusalText(state.code)}
          </p>
        ) : null}
      </DialogStep>
    )
  }
  const token = state.kind === "token" || state.kind === "inspecting" ? state.token : ""
  return (
    <DialogStep
      title="Join an enterprise"
      nextLabel="Next"
      next={state.kind === "token" && token.trim() !== "" ? inspect : undefined}
      onCancel={onCancel}
    >
      <TextInput
        label="Invite link"
        value={token}
        onChange={(value) => send({ kind: "type", token: value })}
        onEnter={inspect}
      />
      {state.kind === "token" && state.code ? (
        <p className="teams-refusal" role="status">
          {adminRefusalText(state.code)}
        </p>
      ) : null}
    </DialogStep>
  )
}
