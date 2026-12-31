import { Button } from "@nessa-ui/react/button"
import { composing } from "../../../dom/composing"

export function DatabaseSql({
  sql,
  note,
  onType,
  onRun,
  onClose,
}: {
  sql: string
  note: string
  onType: (sql: string) => void
  onRun: (sql: string) => void
  onClose: () => void
}) {
  const isEmpty = /^[\s;]*$/.test(sql)
  const run = () => {
    if (!isEmpty) onRun(sql)
  }
  return (
    <form
      className="database-sql"
      aria-label="SQL"
      data-escape-cancels=""
      onSubmit={(event) => {
        event.preventDefault()
        run()
      }}
      onKeyDown={(event) => {
        if (event.key === "Escape" && !composing(event)) onClose()
      }}
    >
      <textarea
        aria-label="SQL"
        spellCheck={false}
        rows={Math.min(8, Math.max(1, sql.split("\n").length))}
        value={sql}
        onChange={(event) => onType(event.target.value)}
        onKeyDown={(event) => {
          if (event.key !== "Enter" || !(event.metaKey || event.ctrlKey)) return
          event.preventDefault()
          run()
        }}
      />
      <div className="database-sql-acts">
        <span>{note}</span>
        <Button type="submit" size="28" disabled={isEmpty}>
          Run
        </Button>
      </div>
    </form>
  )
}
