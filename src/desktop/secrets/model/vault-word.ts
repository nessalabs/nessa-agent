const word = /(^|\s)@vault(?=\s|$)/i

export const saysVault = (text: string) => word.test(text)

export const withVaultNamed = (text: string, name: string) =>
  text.replace(word, (_, before: string) => `${before}$${name}`)
