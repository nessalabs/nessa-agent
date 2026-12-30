import { useRef, useState, type ReactNode } from "react"
import { Button } from "@nessa-ui/react/button"
import { EmptyState } from "@nessa-ui/react/empty-state"
import {
  SegmentedControl,
  SegmentedControlOption,
} from "@nessa-ui/react/segmented-control"
import { ChoiceMenu } from "../../ui/choice-menu"
import {
  goesOn,
  isTable,
  wholeTable,
  type Database,
  type Filter,
  type Order,
  type Table,
} from "../model/database"
import {
  addressOf,
  canTryAgain,
  databaseLabel,
  filtersOf,
  filterWords,
  refusalWords,
  rowTitle,
  rowsWords,
  tableLabel,
} from "../model/database-words"
import { newestQuery, type Did, type Page } from "../model/page"
import { DatabaseColumns } from "./database-columns"
import { DatabaseFilters } from "./database-filters"
import { DatabaseRow } from "./database-row"
import { DatabaseRows } from "./database-rows"
import { DatabaseSql } from "./database-sql"
import "./database-view.css"

export function DatabaseView({ page, did }: { page: Page; did: (event: Did) => void }) {
  const { databases, open, tables, waiting, failed } = page
  const again = { label: "Try again", press: () => did({ did: "again" }) }
  const choose =
    databases && (databases.items.length > 1 || (open && databases.hasMore)) ? (
      <DatabaseChoice
        all={databases.items}
        hasMore={databases.hasMore}
        open={open}
        onPick={(database) => did({ did: "pick_database", database })}
      />
    ) : null
  if (tables === undefined || open === undefined) {
    if (waiting) return <Says busy top={choose} />
    if (failed)
      return (
        <Says
          top={choose}
          title={open ? `Can’t open ${open.name}` : "Can’t look for databases"}
          words={refusalWords(failed)}
          act={again}
        />
      )
    const away = databases?.items[0]
    return away ? (
      <Says
        title={`${away.name} is on another computer`}
        words={`It is on ${away.host ?? "another host"}. Nessa opens only databases on this computer.`}
        act={{ label: "Look again", press: again.press }}
      />
    ) : (
      <Says
        title="No database"
        words={
          databases?.hasMore
            ? "The folder has more files than Nessa looks through."
            : "Nessa looks for Postgres addresses in .env files, and for SQLite files."
        }
        act={{ label: "Look again", press: again.press }}
      />
    )
  }
  if (tables.items.length === 0)
    return (
      <Says
        top={choose}
        title="No tables"
        words={`${open.name} is empty.`}
        act={{ label: "Read again", press: again.press }}
      />
    )
  return (
    <Tables
      page={page}
      open={open}
      tables={tables.items}
      hasMoreTables={tables.hasMore}
      did={did}
    >
      {choose ?? (
        <span className="database-name" title={addressOf(open)}>
          {open.name}
        </span>
      )}
    </Tables>
  )
}

function Says({
  top,
  title,
  words,
  act,
  busy = false,
}: {
  top?: ReactNode
  title?: string
  words?: string
  act?: { readonly label: string; readonly press: () => void }
  busy?: boolean
}) {
  return (
    <div className="database-page">
      <div className="database-main" aria-busy={busy || undefined}>
        {top ? <div className="database-bar">{top}</div> : null}
        <div className="database-none" role="status">
          {title === undefined ? (
            <p className="database-looking">Looking</p>
          ) : (
            <EmptyState
              title={title}
              description={words}
              action={
                act ? (
                  <Button type="button" variant="tinted" size="sm" onClick={act.press}>
                    {act.label}
                  </Button>
                ) : undefined
              }
            />
          )}
        </div>
      </div>
    </div>
  )
}

function DatabaseChoice({
  all,
  hasMore,
  open,
  onPick,
}: {
  all: readonly Database[]
  hasMore: boolean
  open: Database | undefined
  onPick: (database: Database) => void
}) {
  const here = all.filter(({ isHere }) => isHere)
  const sorted = [...here, ...all.filter(({ isHere }) => !isHere)]
  return (
    <ChoiceMenu
      label="Database"
      tone="quiet"
      className="database-choice"
      value={open?.source}
      options={[
        ...sorted.map((database) => ({
          id: database.source,
          label: databaseLabel(database, all),
          disabled: !database.isHere,
          section: database.isHere ? "On this computer" : "On another computer",
        })),
        ...(hasMore
          ? [{ id: "", label: "There are more", disabled: true, section: "Not listed" }]
          : []),
      ]}
      onChange={(source) => {
        const next = all.find((database) => database.source === source)
        if (next) onPick(next)
      }}
    />
  )
}

function Tables({
  page,
  open,
  tables,
  hasMoreTables,
  did,
  children,
}: {
  page: Page
  open: Database
  tables: readonly Table[]
  hasMoreTables: boolean
  did: (event: Did) => void
  children: ReactNode
}) {
  const { says, shown, typed, failed, waiting } = page
  const [shows, setShows] = useState<"rows" | "columns">("rows")
  const [hasSql, setHasSql] = useState(false)
  const main = useRef<HTMLDivElement>(null)
  const focus = (what: string) => main.current?.querySelector<HTMLElement>(what)?.focus()
  const [row, setRow] = useState<{ readonly at: number; readonly of: object }>()
  const table = says?.by === "table" ? says.table : undefined
  const first = shown?.items[0]
  const openRow = row && row.of === first && shown ? shown.items[row.at] : undefined
  const pick = (next: Table) => did({ did: "ask", query: wholeTable(next) })
  const ask = (change: { filters?: readonly Filter[]; order?: Order | undefined }) => {
    const newest = newestQuery(page)
    if (newest?.by !== "table") return
    const { order: before, ...rest } = newest
    const order = "order" in change ? change.order : before
    did({
      did: "ask",
      query: {
        ...rest,
        ...(change.filters ? { filters: change.filters } : {}),
        ...(order ? { order } : {}),
      },
    })
  }
  const follow = (to: Table, column: string, value: string) =>
    did({
      did: "ask",
      query: { by: "table", table: to, filters: [{ column, test: "is", value }] },
    })
  const isReading = waiting !== undefined
  const keyOf = (each: Table) => tables.findIndex((one) => isTable(one, each))
  return (
    <div className="database-page">
      <nav className="database-tables" aria-label="Tables">
        {tables.map((each) => (
          <button
            key={`${each.schema ?? ""}.${each.name}`}
            type="button"
            aria-current={
              table !== undefined && isTable(each, table) ? "true" : undefined
            }
            title={tableLabel(each)}
            onClick={() => pick(each)}
          >
            {tableLabel(each)}
          </button>
        ))}
        {hasMoreTables ? (
          <p className="database-note">These are the first {tables.length}.</p>
        ) : null}
      </nav>
      <div ref={main} className="database-main" aria-busy={isReading || undefined}>
        <div className="database-bar">
          {children}
          <ChoiceMenu
            label="Table"
            tone="quiet"
            className="database-table-choice"
            placeholder="SQL"
            value={table ? String(keyOf(table)) : undefined}
            options={tables.map((each, at) => ({
              id: String(at),
              label: tableLabel(each),
            }))}
            onChange={(at) => {
              const next = tables[Number(at)]
              if (next) pick(next)
            }}
          />
          <span className="database-gap" />
          <SegmentedControl
            aria-label="Show"
            value={shows}
            onValueChange={(next) => setShows(next === "columns" ? "columns" : "rows")}
          >
            <SegmentedControlOption value="rows">Rows</SegmentedControlOption>
            <SegmentedControlOption value="columns">Columns</SegmentedControlOption>
          </SegmentedControl>
          <Button
            type="button"
            variant={hasSql ? "tinted" : "ghost"}
            size="28"
            className="database-shows-sql"
            aria-pressed={hasSql}
            onClick={() => setHasSql(!hasSql)}
          >
            SQL
          </Button>
        </div>
        {hasSql ? (
          <DatabaseSql
            sql={typed ?? shown?.sql ?? ""}
            note={
              open.engine === "postgres"
                ? "Only reads, with the rights of the project’s user."
                : "Only reads."
            }
            onType={(sql) => did({ did: "type", sql })}
            onRun={(sql) => did({ did: "ask", query: { by: "sql", sql } })}
            onClose={() => {
              setHasSql(false)
              focus(".database-shows-sql")
            }}
          />
        ) : null}
        {failed ? (
          <p className="database-refused" role="alert">
            <span>{refusalWords(failed)}</span>
            {canTryAgain(failed) ? (
              <button type="button" onClick={() => did({ did: "again" })}>
                Try again
              </button>
            ) : null}
          </p>
        ) : null}
        {table && shown && shows === "rows" ? (
          <DatabaseFilters
            key={`${table.schema ?? ""}.${table.name}`}
            columns={shown.columns}
            filters={filtersOf(says)}
            settled={failed || isReading ? undefined : says}
            onChange={(change) => ask({ filters: change(filtersOf(newestQuery(page))) })}
          />
        ) : null}
        {shown === undefined ? (
          <div className="database-none">
            {isReading ? (
              <p className="database-looking" role="status">
                Looking
              </p>
            ) : null}
          </div>
        ) : shows === "columns" ? (
          <DatabaseColumns columns={shown.columns} onFollow={pick} />
        ) : shown.items.length === 0 ? (
          <div className="database-none" role="status">
            <EmptyState
              title="No rows"
              description={
                filtersOf(says).length > 0
                  ? filtersOf(says).map(filterWords).join(", ")
                  : undefined
              }
              action={
                filtersOf(says).length > 0 ? (
                  <Button
                    type="button"
                    variant="tinted"
                    size="sm"
                    onClick={() => ask({ filters: [] })}
                  >
                    Show all rows
                  </Button>
                ) : undefined
              }
            />
          </div>
        ) : (
          <DatabaseRows
            rows={shown}
            label={table ? tableLabel(table) : "Result"}
            order={says?.by === "table" ? says.order : undefined}
            onOrder={says?.by === "table" ? (order) => ask({ order }) : undefined}
            opened={openRow ? row?.at : undefined}
            onOpen={(at) => (first ? setRow({ at, of: first }) : undefined)}
            onFollow={follow}
          />
        )}
        {shown && shows === "rows" && shown.items.length > 0 ? (
          <footer className="database-foot">
            <span role="status">{rowsWords(shown)}</span>
            {goesOn(shown) ? (
              <Button
                type="button"
                variant="ghost"
                size="28"
                disabled={isReading}
                onClick={() => did({ did: "more" })}
              >
                Show more
              </Button>
            ) : null}
            <span className="database-foot-place">
              {open.engine === "postgres"
                ? "Shared by all chats of this project"
                : open.source}
            </span>
          </footer>
        ) : null}
      </div>
      {openRow && shown && shows === "rows" ? (
        <DatabaseRow
          title={rowTitle(table ? tableLabel(table) : "Row", shown.columns, openRow)}
          columns={shown.columns}
          row={openRow}
          onFollow={follow}
          onClose={() => {
            setRow(undefined)
            focus('tbody tr[tabindex="0"]')
          }}
        />
      ) : null}
    </div>
  )
}
