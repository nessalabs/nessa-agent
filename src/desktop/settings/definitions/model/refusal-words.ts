import type { DefinitionInvalidDetails, DefinitionProblem } from "./definition"

export type Refusal =
  | "definition_not_found"
  | "definition_version_not_found"
  | "definition_file_not_found"
  | "definition_skill_not_found"
  | "definition_invalid"
  | "definition_changed"
  | "definition_archived"
  | "definitions_full"
  | "definition_versions_full"
  | "not_allowed"
  | "too_long"
  | "refused"
  | "unanswered"

const words: Readonly<Record<Refusal, string>> = {
  definition_not_found: "It isn’t saved anymore.",
  definition_version_not_found: "That version isn’t there.",
  definition_file_not_found: "That file isn’t there.",
  definition_skill_not_found: "One of its skills isn’t saved in Nessa.",
  definition_invalid: "A file in it can’t be used.",
  definition_changed: "It changed in the meantime. Try again.",
  definition_archived: "It is put away. Bring it back first.",
  definitions_full: "Nessa can’t hold more agents and skills.",
  definition_versions_full: "It can’t have more versions.",
  not_allowed: "You aren’t allowed to change it.",
  too_long: "Too much of it changed to save at once. Save it in parts.",
  refused: "Nessa can’t do that here.",
  unanswered: "Nessa didn’t answer. Try again.",
}

const problems: Readonly<Record<DefinitionProblem, string>> = {
  missing: "is missing",
  unreadable: "can’t be read",
  unknown_field: "isn’t something Nessa knows",
  path: "has a path that can’t be used",
  twice: "is there twice",
  too_many: "is more than fits",
  too_large: "is too long",
  other_name: "says another name",
}

export const problemWords = ({ file, field, problem }: DefinitionInvalidDetails) =>
  `${field ? `“${field}” in ${file}` : file} ${problems[problem]}.`

export const refusalWords = (why: Refusal, problem?: DefinitionInvalidDetails) =>
  problem ? problemWords(problem) : words[why]
