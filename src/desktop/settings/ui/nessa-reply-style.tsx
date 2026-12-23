import type { ReplyStyleChoice, ReplyStyleRole } from "@nessa/client/internal"
import { useReplyValues } from "./environment-context"
import { EnvironmentUnread, readingStatus } from "./environment-notes"
import { replyStyleRoles, RoleRow } from "./reply-style-control"

export function NessaReplyStyle() {
  const values = useReplyValues()
  const save = (role: ReplyStyleRole, choice: ReplyStyleChoice) =>
    values?.change({ [role]: choice }) ?? Promise.resolve(false)
  return (
    <div
      role="group"
      aria-label="How agents talk"
      data-reply-style="nessa"
      className="settings-reply-style"
    >
      {replyStyleRoles.map(({ role, label }) => {
        const field = values?.field(role)
        const status = field && readingStatus(field)
        return (
          <RoleRow
            key={`${values?.target ?? "all"}:${role}`}
            role={role}
            label={label}
            saved={field?.reading.kind === "same" ? field.reading.value : undefined}
            placeholder={field?.reading.kind === "different" ? "Mixed" : undefined}
            detail={status || field?.note}
            unavailable={!field || status !== undefined}
            onSave={(choice) => save(role, choice ?? { mode: "plain" })}
          />
        )
      })}
      <EnvironmentUnread values={values} />
    </div>
  )
}
