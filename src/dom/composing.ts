export function composing(event: {
  readonly nativeEvent: { readonly isComposing: boolean }
  readonly keyCode: number
}): boolean {
  return event.nativeEvent.isComposing || event.keyCode === 229
}
