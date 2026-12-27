import { createContext, useContext, useMemo, type ReactNode } from "react"
import type {
  DesktopIconComponent,
  DesktopIconOverrides,
  DesktopIconProps,
  DesktopIconRole,
} from "./icon-contract"
import { mergeIconOverrides, resolveIcon } from "./icon-resolution"
import { nessaIcons } from "./nessa-icons"

const IconContext = createContext<DesktopIconOverrides>({})

export interface DesktopIconProviderProps {
  icons?: DesktopIconOverrides
  children: ReactNode
}

export function DesktopIconProvider({ icons, children }: DesktopIconProviderProps) {
  const parent = useContext(IconContext)
  const merged = useMemo(() => mergeIconOverrides(parent, icons), [parent, icons])
  return <IconContext.Provider value={merged}>{children}</IconContext.Provider>
}

export function useDesktopIcon(role: DesktopIconRole): DesktopIconComponent {
  const provided = useContext(IconContext)
  return resolveIcon(role, { provided, builtIn: nessaIcons })
}

export function DesktopIcon({
  name,
  icon,
  ...props
}: DesktopIconProps & { name: DesktopIconRole; icon?: DesktopIconComponent }) {
  const provided = useContext(IconContext)
  const Icon = resolveIcon(name, { local: icon, provided, builtIn: nessaIcons })
  return <Icon aria-hidden="true" focusable="false" {...props} />
}
