const mark = "data-tauri-drag-region"

export const oneTitlebar = {
  meta: {
    type: "problem",
    docs: {
      description: "Move the desktop window only through adapters/titlebar.ts",
    },
    schema: [],
    messages: {
      marked:
        "`data-tauri-drag-region` moves the window from one element of one page. The window's whole top row already moves it on every page (`src/desktop/adapters/titlebar.ts`): remove the mark. If a press there must do something else, use a button, a link or a role that `holdsItsPress` names.",
    },
  },
  create(context) {
    const report = (node) => context.report({ node, messageId: "marked" })
    return {
      JSXAttribute(node) {
        if (node.name.name === mark) report(node)
      },
      Literal(node) {
        if (typeof node.value === "string" && node.value.includes(mark)) report(node)
      },
      TemplateElement(node) {
        if (node.value.raw.includes(mark)) report(node)
      },
      MemberExpression(node) {
        if (
          node.property.type === "Identifier" &&
          node.property.name === "tauriDragRegion"
        )
          report(node)
      },
    }
  },
}
