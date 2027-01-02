import { createContext, useContext, useEffect, useState } from "react"
import type { People } from "../application/people"
import type { MessageDraft } from "../model/agent-view"
import { recipientOf, type KnownPerson, type Recipient } from "../model/recipient"

const PeopleContext = createContext<People | undefined>(undefined)

export const PeopleProvider = PeopleContext.Provider

type Answered = { readonly of: string; readonly person?: KnownPerson }

export function useRecipient({ to, address }: MessageDraft): Recipient {
  const people = useContext(PeopleContext)
  const [answered, setAnswered] = useState<Answered>()
  useEffect(() => {
    if (!people || address === undefined) return
    let isShown = true
    people.ask(address).then(
      (person) => {
        if (isShown) setAnswered({ of: address, person })
      },
      (cause: unknown) => {
        console.info("A recipient was not looked up in Contacts", cause)
        if (isShown) setAnswered({ of: address })
      },
    )
    return () => {
      isShown = false
    }
  }, [people, address])
  return recipientOf(
    { to, address },
    answered && answered.of === address
      ? answered.person
      : address === undefined
        ? undefined
        : people?.last(address),
  )
}
