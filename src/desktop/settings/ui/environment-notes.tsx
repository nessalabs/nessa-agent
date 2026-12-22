import { Button } from "@nessa-ui/react/button"
import type { Values } from "../model/environment-values"
import type { EnvironmentField, EnvironmentValuesHere } from "./environment-context"

export function readingStatus(field: EnvironmentField<unknown>): string | undefined {
  switch (field.reading.kind) {
    case "loading":
      return "Loading…"
    case "offline":
      return field.note ?? "Not connected"
    case "unread":
      return field.note ?? ""
    default:
      return undefined
  }
}

export function EnvironmentUnread<V extends Values>({
  values,
}: {
  values: EnvironmentValuesHere<V> | undefined
}) {
  return (
    <>
      <p role="status" className="settings-environment-status">
        {values?.missed}
      </p>
      {values?.unread ? (
        <p role="alert" className="settings-boat-note">
          {values.unread}{" "}
          <Button className="settings-button" type="button" onClick={values.readAgain}>
            Reload
          </Button>
        </p>
      ) : null}
    </>
  )
}
