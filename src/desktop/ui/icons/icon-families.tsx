import type { ReactNode } from "react"
import { defaultIconFamily, type IconFamilyId } from "../../model/icon-family"
import type { DesktopIconFamily } from "./icon-contract"
import { DesktopIconProvider } from "./icon-provider"
import { lucideIcons } from "./lucide-icons"
import { nessaIcons } from "./nessa-icons"

export const iconFamilyDrawings: Record<IconFamilyId, DesktopIconFamily> = {
  nessa: nessaIcons,
  lucide: lucideIcons,
}

export function DesktopIconFamilyProvider({
  family = defaultIconFamily,
  children,
}: {
  family?: IconFamilyId
  children: ReactNode
}) {
  return (
    <DesktopIconProvider icons={iconFamilyDrawings[family]}>
      {children}
    </DesktopIconProvider>
  )
}
