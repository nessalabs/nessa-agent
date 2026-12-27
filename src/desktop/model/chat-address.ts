const chatForm = /^nessa:(?:\/\/)?session\/([A-Za-z0-9_-]{1,128})$/

export function chatAt(address: string): string | undefined {
  return chatForm.exec(address)?.[1]
}

export const isOwnAddress = (address: string): boolean => /^\s*nessa:/i.test(address)
