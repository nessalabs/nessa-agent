const word = /(^|\s)@vault(?=\s|$)/i

export const saysVault = (text: string) => word.test(text)

export const withVaultNamed = (text: string, name: string) =>
  text.replace(word, (found, before: string, at: number) =>
    at + found.length === text.length ? `${before}$${name} ` : `${before}$${name}`,
  )
