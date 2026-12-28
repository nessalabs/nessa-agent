export type Flag = "on" | "off"

export function parseFlag(value: unknown): Flag {
  return value === "off" ? "off" : "on"
}

export function parseOptIn(value: unknown): Flag {
  return value === "on" ? "on" : "off"
}
