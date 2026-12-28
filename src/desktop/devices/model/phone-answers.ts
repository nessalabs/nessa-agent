import type { Approval, Enrollment, Outcome } from "../../settings/model/linked-devices"
import { noticeText } from "../../settings/model/linked-device-words"
import { allowed } from "./introduced-phones"

export type AllowAnswer =
  { readonly done: true } | { readonly done: false; readonly sentence: string }

export function allowAnswer(outcome: Outcome<Approval>): AllowAnswer {
  if (allowed(outcome)) return { done: true }
  if (!outcome.ok) return { done: false, sentence: noticeText[outcome.failure.kind] }
  return {
    done: false,
    sentence:
      outcome.value.activationStopped === "retryable"
        ? noticeText.tryAgain
        : noticeText.pairAgain,
  }
}

export function declineAnswer(outcome: Outcome<Enrollment>): AllowAnswer {
  return outcome.ok
    ? { done: true }
    : { done: false, sentence: noticeText[outcome.failure.kind] }
}
