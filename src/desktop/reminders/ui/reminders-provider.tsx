import {
  createContext,
  useContext,
  useMemo,
  useState,
  useSyncExternalStore,
  type ReactNode,
} from "react"
import type { RemindersStore } from "../application/reminders"
import type { Reminders } from "../model/reminders"

export type OpenReminderDialog =
  | { readonly kind: "pick"; readonly sessionId: string }
  | { readonly kind: "presets" }
  | null

interface RemindersValue {
  readonly store: RemindersStore
  readonly dialog: OpenReminderDialog
  readonly openDialog: (next: OpenReminderDialog) => void
}

const none: Reminders = new Map()

const nowhere: RemindersStore = {
  view: () => none,
  subscribe: () => () => {},
  offers: () => false,
  isAsking: () => false,
  set: async () => false,
  clear: () => {},
}

const RemindersContext = createContext<RemindersValue>({
  store: nowhere,
  dialog: null,
  openDialog: () => {},
})

export function RemindersProvider({
  store = nowhere,
  children,
}: {
  store?: RemindersStore
  children: ReactNode
}) {
  const [dialog, openDialog] = useState<OpenReminderDialog>(null)
  const value = useMemo(() => ({ store, dialog, openDialog }), [store, dialog])
  return <RemindersContext.Provider value={value}>{children}</RemindersContext.Provider>
}

export function useReminders(): RemindersValue & { readonly reminders: Reminders } {
  const value = useContext(RemindersContext)
  const reminders = useSyncExternalStore(value.store.subscribe, value.store.view)
  return { ...value, reminders }
}
