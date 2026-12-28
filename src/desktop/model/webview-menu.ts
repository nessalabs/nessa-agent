export interface RightClick {
  inEditableText: boolean
  onSelectedText: boolean
  withOption: boolean
}

export function webviewMenuOpens(click: RightClick, inspectable: boolean): boolean {
  return click.inEditableText || click.onSelectedText || (inspectable && click.withOption)
}
