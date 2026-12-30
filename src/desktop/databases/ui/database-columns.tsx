import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "@nessa-ui/react/table"
import type { Column, Table as DatabaseTable } from "../model/database"
import { tableLabel } from "../model/database-words"

export function DatabaseColumns({
  columns,
  onFollow,
}: {
  columns: readonly Column[]
  onFollow: (table: DatabaseTable) => void
}) {
  return (
    <Table containerClassName="database-scroll" containerLabel="Columns">
      <TableHeader sticky>
        <tr>
          <TableHead>Column</TableHead>
          <TableHead>Kind</TableHead>
          <TableHead>Notes</TableHead>
        </tr>
      </TableHeader>
      <TableBody>
        {columns.map(({ name, kind, isKey, pointsTo }, at) => {
          const to = pointsTo && {
            name: pointsTo.table,
            ...(pointsTo.schema === undefined ? {} : { schema: pointsTo.schema }),
          }
          return (
            <TableRow key={`${at} ${name}`}>
              <TableCell>{name}</TableCell>
              <TableCell className="database-kind">{kind}</TableCell>
              <TableCell>
                {isKey ? <span className="database-kind">Primary key</span> : null}
                {to ? (
                  <button
                    type="button"
                    className="database-link"
                    onClick={() => onFollow(to)}
                  >
                    Points to {tableLabel(to)}
                  </button>
                ) : null}
              </TableCell>
            </TableRow>
          )
        })}
      </TableBody>
    </Table>
  )
}
