import type { WindowClient } from "@nessa/client/internal"
import type { KnownPerson } from "../../model/recipient"

export type ReadsContacts = {
  readonly messages: Pick<WindowClient["messages"], "getPerson">
}

export async function readPerson(
  { messages }: ReadsContacts,
  address: string,
): Promise<KnownPerson> {
  const { names, complete, picture } = await messages.getPerson({ address })
  return {
    names,
    complete,
    ...(picture && { picture: `data:image/${picture.kind};base64,${picture.data}` }),
  }
}
