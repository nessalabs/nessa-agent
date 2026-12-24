import {
  conversationEventMetadataRules,
  type ConversationEvent,
} from "../generated/product.js"
import { checkedChange } from "./product-shape.js"

export function conversationEvent(value: unknown): ConversationEvent {
  const event = checkedChange("conversation.followEvents", value) as ConversationEvent
  const agrees = conversationEventMetadataRules.some(
    (rule) =>
      rule.kind === event.kind &&
      rule.required.every((field) => Object.hasOwn(event, field)) &&
      rule.forbidden.every((field) => !Object.hasOwn(event, field)) &&
      Object.entries(rule.values).every(
        ([field, values]) =>
          !Object.hasOwn(event, field) ||
          (values as readonly unknown[]).includes(
            event[field as keyof ConversationEvent],
          ),
      ),
  )
  if (!agrees) throw new Error("Contradictory conversation event")
  return event
}
