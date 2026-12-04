/**
 * Whether a key press belongs to text an input method is still composing:
 * its Enter confirms the composition, never sends. WebKit reports such a
 * press with key code 229 and can leave `isComposing` unset.
 */
export function composing(event: {
  readonly nativeEvent: { readonly isComposing: boolean }
  readonly keyCode: number
}): boolean {
  return event.nativeEvent.isComposing || event.keyCode === 229
}
