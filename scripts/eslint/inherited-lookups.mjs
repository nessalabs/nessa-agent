export const inheritedLookups = {
  meta: {
    type: "problem",
    docs: {
      description:
        "Ask what a table owns with Object.hasOwn rather than what it inherits with `in`",
    },
    schema: [],
    messages: {
      inherited:
        "`{{key}} in {{table}}` is true for every name `Object.prototype` carries — `constructor`, `toString`, `__proto__` — so a key from outside this process passes a guard written this way and reads a function out of the table. Ask `Object.hasOwn({{table}}, {{key}})` instead, or narrow the key into a union before it gets here.",
    },
  },
  create(context) {
    const sourceCode = context.sourceCode
    const written = (key) =>
      key.type === "Literal" ||
      key.type === "PrivateIdentifier" ||
      (key.type === "TemplateLiteral" && key.expressions.length === 0)

    return {
      BinaryExpression(node) {
        if (node.operator !== "in" || written(node.left)) return
        context.report({
          node,
          messageId: "inherited",
          data: {
            key: sourceCode.getText(node.left),
            table: sourceCode.getText(node.right),
          },
        })
      },
    }
  },
}
