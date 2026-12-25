import type { NameFault } from "../../workspace/model/artifacts"

export const nameFaultWords: Readonly<Record<NameFault, string>> = {
  empty: "A name can’t be empty.",
  character: "A name can’t have a slash in it.",
  long: "That name is too long.",
}
