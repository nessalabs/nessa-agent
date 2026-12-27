import { createContext, useContext, type ComponentProps, type ReactNode } from "react"
import { createPortal } from "react-dom"
import {
  ContextMenu,
  ContextMenuCheckboxItem,
  ContextMenuContent as NessaContextMenuContent,
  ContextMenuGroup,
  ContextMenuItem,
  ContextMenuLabel,
  ContextMenuRadioGroup,
  ContextMenuRadioItem,
  ContextMenuSeparator,
  ContextMenuShortcut,
  ContextMenuSub,
  ContextMenuSubContent,
  ContextMenuSubTrigger,
  ContextMenuTrigger,
} from "@nessa-ui/react/context-menu"
import {
  DropdownMenu,
  DropdownMenuCheckboxItem,
  DropdownMenuContent as NessaDropdownMenuContent,
  DropdownMenuGroup,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuRadioGroup,
  DropdownMenuRadioItem,
  DropdownMenuSeparator,
  DropdownMenuShortcut,
  DropdownMenuSub,
  DropdownMenuSubContent,
  DropdownMenuSubTrigger,
  DropdownMenuTrigger,
  type DropdownMenuContentProps,
  type DropdownMenuItemProps,
  type DropdownMenuSubTriggerProps,
} from "@nessa-ui/react/dropdown-menu"
import "./menu.css"

type MenuKind = "dropdown" | "context"

const MenuKindContext = createContext<MenuKind | null>(null)

function useMenuKind(part: string): MenuKind {
  const kind = useContext(MenuKindContext)
  if (kind === null) {
    throw new Error(`${part} belongs inside a DropdownMenuContent or ContextMenuContent`)
  }
  return kind
}

const surface = (className: string | undefined) =>
  className ? `desktop-popover ${className}` : "desktop-popover"

type SelectEvent = Parameters<NonNullable<DropdownMenuItemProps["onSelect"]>>[0]

function chosen(onSelect: ((event: SelectEvent) => void) | undefined) {
  return (event: SelectEvent) => {
    onSelect?.(event)
    if (event.defaultPrevented) return
    if (event.currentTarget instanceof HTMLElement) markChosen(event.currentTarget)
  }
}

function markChosen(item: HTMLElement) {
  item.dataset.chosen = ""
  const menu = item.closest('[role="menu"]')
  const View = item.ownerDocument.defaultView?.MutationObserver
  if (!menu || !View) return
  const reopened = new View(() => {
    if (menu.getAttribute("data-state") !== "open") return
    delete item.dataset.chosen
    reopened.disconnect()
  })
  reopened.observe(menu, { attributes: true, attributeFilter: ["data-state"] })
}

export function DropdownMenuContent({ className, ...props }: DropdownMenuContentProps) {
  return (
    <MenuKindContext.Provider value="dropdown">
      <NessaDropdownMenuContent className={surface(className)} {...props} />
    </MenuKindContext.Provider>
  )
}

export function DropdownMenuItems({ children }: { children: ReactNode }) {
  return <MenuKindContext.Provider value="dropdown">{children}</MenuKindContext.Provider>
}

export function ContextMenuContent({
  className,
  ...props
}: ComponentProps<typeof NessaContextMenuContent>) {
  return (
    <MenuKindContext.Provider value="context">
      <NessaContextMenuContent className={surface(className)} {...props} />
    </MenuKindContext.Provider>
  )
}

export function MenuItem({ onSelect, ...props }: DropdownMenuItemProps) {
  const Item = useMenuKind("MenuItem") === "context" ? ContextMenuItem : DropdownMenuItem
  return <Item onSelect={chosen(onSelect)} {...props} />
}

export function MenuCheckboxItem({
  onSelect,
  ...props
}: ComponentProps<typeof DropdownMenuCheckboxItem>) {
  return useMenuKind("MenuCheckboxItem") === "context" ? (
    <ContextMenuCheckboxItem closeOnSelect onSelect={chosen(onSelect)} {...props} />
  ) : (
    <DropdownMenuCheckboxItem onSelect={chosen(onSelect)} {...props} />
  )
}

export function MenuRadioItem({
  onSelect,
  ...props
}: ComponentProps<typeof DropdownMenuRadioItem>) {
  const Item =
    useMenuKind("MenuRadioItem") === "context"
      ? ContextMenuRadioItem
      : DropdownMenuRadioItem
  return <Item onSelect={chosen(onSelect)} {...props} />
}

export function MenuRadioGroup(props: ComponentProps<typeof DropdownMenuRadioGroup>) {
  const Group =
    useMenuKind("MenuRadioGroup") === "context"
      ? ContextMenuRadioGroup
      : DropdownMenuRadioGroup
  return <Group {...props} />
}

export function MenuGroup(props: ComponentProps<typeof DropdownMenuGroup>) {
  const Group =
    useMenuKind("MenuGroup") === "context" ? ContextMenuGroup : DropdownMenuGroup
  return <Group {...props} />
}

export function MenuLabel(props: ComponentProps<typeof DropdownMenuLabel>) {
  const Label =
    useMenuKind("MenuLabel") === "context" ? ContextMenuLabel : DropdownMenuLabel
  return <Label {...props} />
}

export function MenuSeparator(props: ComponentProps<typeof DropdownMenuSeparator>) {
  const Separator =
    useMenuKind("MenuSeparator") === "context"
      ? ContextMenuSeparator
      : DropdownMenuSeparator
  return <Separator {...props} />
}

export function MenuShortcut(props: ComponentProps<"span">) {
  const Shortcut =
    useMenuKind("MenuShortcut") === "context" ? ContextMenuShortcut : DropdownMenuShortcut
  return <Shortcut {...props} />
}

export function MenuSub(props: ComponentProps<typeof DropdownMenuSub>) {
  const Sub = useMenuKind("MenuSub") === "context" ? ContextMenuSub : DropdownMenuSub
  return <Sub {...props} />
}

export function MenuSubTrigger(props: DropdownMenuSubTriggerProps) {
  const Trigger =
    useMenuKind("MenuSubTrigger") === "context"
      ? ContextMenuSubTrigger
      : DropdownMenuSubTrigger
  return <Trigger {...props} />
}

export function MenuSubContent({
  className,
  ...props
}: ComponentProps<typeof DropdownMenuSubContent>) {
  const Content =
    useMenuKind("MenuSubContent") === "context"
      ? ContextMenuSubContent
      : DropdownMenuSubContent
  return createPortal(
    <Content className={surface(className)} {...props} />,
    document.body,
  )
}

export { ContextMenu, ContextMenuTrigger, DropdownMenu, DropdownMenuTrigger }
