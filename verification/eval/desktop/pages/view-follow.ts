export function tellView(
  tell: (event: string, payload: unknown) => void,
  followId: unknown,
  view: unknown,
  position: number | string = 1,
): void {
  const cursor = { incarnation: "eval", position: String(position) }
  tell("follows.changed", { followId, whole: true, change: { cursor, view } })
}
