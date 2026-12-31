import type { ReactNode } from "react"
import type { TextMessages } from "../application/text-messages"
import { PeopleProvider } from "./use-recipient"
import { SendingsProvider } from "./use-sending"

export function TextMessagesProvider({
  value,
  children,
}: {
  value: TextMessages
  children: ReactNode
}) {
  return (
    <PeopleProvider value={value.people}>
      <SendingsProvider value={value.sendings}>{children}</SendingsProvider>
    </PeopleProvider>
  )
}
