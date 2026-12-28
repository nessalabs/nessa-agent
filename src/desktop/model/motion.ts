export const motionChoices = [
  { id: "system", label: "System" },
  { id: "full", label: "Full" },
  { id: "reduced", label: "Reduced" },
] as const

export type MotionChoice = (typeof motionChoices)[number]["id"]

export function parseMotionChoice(value: unknown): MotionChoice {
  return motionChoices.find((choice) => choice.id === value)?.id ?? "system"
}

export function motionInEffect(
  choice: MotionChoice,
  systemReduces: boolean,
): "full" | "reduced" {
  if (choice === "system") return systemReduces ? "reduced" : "full"
  return choice
}
