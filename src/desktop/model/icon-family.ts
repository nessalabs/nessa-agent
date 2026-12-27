export const iconFamilies = [
  { id: "nessa", label: "Nessa" },
  { id: "lucide", label: "Lucide" },
] as const

export type IconFamilyId = (typeof iconFamilies)[number]["id"]

export const defaultIconFamily: IconFamilyId = "nessa"

export function parseIconFamily(value: unknown): IconFamilyId {
  return iconFamilies.find((family) => family.id === value)?.id ?? defaultIconFamily
}
