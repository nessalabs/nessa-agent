export type TitlePlacement = "inline" | "below"

export const titleBreathingRoom = 24

export const titlePlacementHold = 12

export function titlePlacement({
  room,
  title,
  now,
}: {
  readonly room: number
  readonly title: number
  readonly now: TitlePlacement | null
}): TitlePlacement {
  const needed = title + titleBreathingRoom - (now === "inline" ? titlePlacementHold : 0)
  return room >= needed ? "inline" : "below"
}
