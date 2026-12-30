import type { Question, Told } from "../model/page"

export interface DatabasesSource {
  ask(chat: string, view: string, question: Question): Promise<Told>
}

export const unanswered: Told = { told: "refused", why: "unanswered" }
