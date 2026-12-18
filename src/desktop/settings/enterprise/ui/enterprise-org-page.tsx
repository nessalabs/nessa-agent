import { useCallback, useEffect, useReducer, useRef } from "react"
import { Switch } from "@nessa-ui/react/switch"
import { ReadFailure, useTeamRead } from "../../../teams"
import { DesktopIcon } from "../../../ui/icons"
import {
  leaveFailure,
  ruleFailure,
  type EnterpriseGateway,
} from "../adapters/enterprise-gateway"
import type { EnterpriseOrganization } from "../model/enterprise-page"
import {
  noOrgEdit,
  orgEditReducer,
  shownRule,
  type LeaveRefusal,
  type RuleKey,
  type RuleRefusal,
} from "../model/org-edit"
import { Actions, Confirm, Section, type Action } from "./parts"
import "./enterprise.css"

const ruleRows: readonly { readonly key: RuleKey; readonly label: string }[] = [
  { key: "listed", label: "Show in people search" },
  { key: "sharingOut", label: "Share with other organizations" },
  { key: "sharingIn", label: "Accept shares from other organizations" },
]

const retry = "That didn’t go through. Try again."
const unreachable = "Can’t reach the enterprise right now."

const ruleText: Readonly<Record<RuleRefusal, string>> = {
  conflict: "The rule changed just now. Try again.",
  capacity: "This organization can’t keep more changes.",
  unavailable: retry,
  forbidden: "Only an admin can change this.",
  failed: retry,
}

const leaveText: Readonly<Record<LeaveRefusal, string>> = {
  ofOne: "Create an enterprise first.",
  refused: "The enterprise didn’t accept that. Try again later.",
  tooLarge: "This organization has more people than one update holds.",
  unavailable: unreachable,
  forbidden: "Only an admin can change this.",
  failed: retry,
}

export function EnterpriseOrgPage({
  gateway,
  workspaceId,
  enterpriseName,
  org,
  onBack,
  onLeft,
}: {
  gateway: EnterpriseGateway
  workspaceId: string
  enterpriseName: string
  org: EnterpriseOrganization
  onBack: () => void
  onLeft: () => void
}) {
  const [shown, reread] = useTeamRead(
    useCallback(() => gateway.rule(), [gateway]),
    `enterprise-rule:${workspaceId}`,
  )
  const [edit, dispatch] = useReducer(orgEditReducer, noOrgEdit)
  const started = useRef({ save: 0, leave: 0 })

  useEffect(() => {
    const saving = edit.saving
    if (!saving || started.current.save === saving.seq) return
    started.current.save = saving.seq
    gateway.setRule(saving.revision, saving.rule).then(
      (revision) => dispatch({ type: "saved", seq: saving.seq, revision }),
      (error: unknown) =>
        dispatch({ type: "saveRefused", seq: saving.seq, refusal: ruleFailure(error) }),
    )
  }, [edit.saving, gateway])

  useEffect(() => {
    if (edit.rereads > 0) reread()
  }, [edit.rereads, reread])

  useEffect(() => {
    if (edit.leave.kind !== "asking" || started.current.leave === edit.leave.seq) return
    const seq = edit.leave.seq
    started.current.leave = seq
    gateway.leave().then(
      () => {
        dispatch({ type: "leaveAnswered", seq })
        onLeft()
      },
      (error: unknown) =>
        dispatch({ type: "leaveRefused", seq, refusal: leaveFailure(error) }),
    )
  }, [edit.leave, gateway, onLeft])

  const actions: Action[] =
    org.state === "joined" && edit.leave.kind !== "asked"
      ? [
          {
            label: "Leave enterprise…",
            onSelect: () => dispatch({ type: "leaveOpen" }),
          },
        ]
      : []
  const meta = ["Yours", org.state === "leaving" ? "Leaving" : null]
    .filter(Boolean)
    .join(" · ")
  const read = shown.kind === "read" ? shown.value : undefined
  const refusal =
    edit.ruleRefusal !== undefined
      ? ruleText[edit.ruleRefusal]
      : edit.leave.kind === "refused"
        ? leaveText[edit.leave.refusal]
        : undefined

  return (
    <div className="teams-page enterprise-page" data-enterprise="org">
      <header className="teams-head enterprise-head">
        <div className="enterprise-title">
          <nav className="teams-crumb" aria-label="Where this sits">
            <button type="button" onClick={onBack}>
              {enterpriseName}
            </button>
            <span className="teams-crumb-step" data-here="">
              <DesktopIcon name="chevronRight" />
              <h2 className="teams-title">{org.name}</h2>
            </span>
          </nav>
          <p className="enterprise-meta">{meta}</p>
        </div>
        <Actions label={`${org.name} actions`} actions={actions} />
      </header>
      {refusal ? (
        <p className="teams-refusal" role="status">
          {refusal}
        </p>
      ) : null}
      <Section title="Rule">
        {shown.kind === "failed" ? (
          <ReadFailure text="Couldn’t read the rule." retry={shown.retry} />
        ) : (
          <div className="teams-card">
            {ruleRows.map((row) => (
              <div key={row.key} className="teams-item">
                <span className="teams-row-text">
                  <span className="teams-row-name">{row.label}</span>
                </span>
                {read ? (
                  <Switch
                    checked={shownRule(read, edit)[row.key]}
                    disabled={edit.saving !== undefined}
                    aria-label={row.label}
                    onCheckedChange={() =>
                      dispatch({ type: "toggle", read, key: row.key })
                    }
                  />
                ) : null}
              </div>
            ))}
          </div>
        )}
      </Section>
      {edit.leave.kind === "confirming" || edit.leave.kind === "asking" ? (
        <Confirm
          title={`Leave ${enterpriseName}?`}
          confirm="Leave"
          busy={edit.leave.kind === "asking"}
          onConfirm={() => dispatch({ type: "leaveConfirm" })}
          onCancel={() => dispatch({ type: "leaveCancel" })}
        />
      ) : null}
    </div>
  )
}
