import {
  conversationEventMetadataRules,
  type SessionEvent,
} from "../generated/product.js"
import { checkedChange } from "./product-shape.js"

export function conversationEvent(value: unknown): SessionEvent {
  const event = checkedChange("sessions.follow", value) as SessionEvent
  const agrees = conversationEventMetadataRules.some(
    (rule) =>
      rule.kind === event.kind &&
      rule.required.every((field) => Object.hasOwn(event, field)) &&
      rule.forbidden.every((field) => !Object.hasOwn(event, field)) &&
      Object.entries(rule.values).every(
        ([field, values]) =>
          !Object.hasOwn(event, field) ||
          (values as readonly unknown[]).includes(event[field as keyof SessionEvent]),
      ),
  )
  if (!agrees) throw new Error("Contradictory conversation event")
  return event
}
