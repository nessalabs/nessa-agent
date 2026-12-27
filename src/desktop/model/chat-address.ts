export interface TurnPlace {
  readonly turnId: string
  readonly reply: boolean
}

export interface ChatPlaceNamed {
  readonly chatId: string
  readonly turn?: TurnPlace
}

const placeForm =
  /^nessa:(?:\/\/)?session\/([A-Za-z0-9_-]{1,128})(?:\/turn\/([A-Za-z0-9_.~%-]{1,768})(\/reply)?)?$/

function decoded(written: string): string | undefined {
  try {
    return decodeURIComponent(written)
  } catch {
    return undefined
  }
}

export function placeAt(address: string): ChatPlaceNamed | undefined {
  const [, chatId, written, reply] = placeForm.exec(address) ?? []
  if (chatId === undefined) return undefined
  if (written === undefined) return { chatId }
  const turnId = decoded(written)
  return turnId === undefined
    ? undefined
    : { chatId, turn: { turnId, reply: reply !== undefined } }
}

export const chatAt = (address: string): string | undefined => placeAt(address)?.chatId

const written = (id: string) =>
  encodeURIComponent(id).replace(
    /[!'()*]/g,
    (sign) => `%${sign.charCodeAt(0).toString(16).toUpperCase()}`,
  )

export function chatAddress(chatId: string, turn?: TurnPlace): string {
  const chat = `nessa://session/${chatId}`
  if (!turn) return chat
  return `${chat}/turn/${written(turn.turnId)}${turn.reply ? "/reply" : ""}`
}

export const isOwnAddress = (address: string): boolean => /^\s*nessa:/i.test(address)
