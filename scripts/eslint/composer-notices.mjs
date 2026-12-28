const composerLayout = [
  "ComposerNotices",
  "ConversationQueue",
  "ComposerDeliveryMode",
  "PillComposer",
]

const isElement = (node) => node.type === "JSXElement" || node.type === "JSXFragment"

export const composerNotices = {
  meta: {
    type: "problem",
    docs: {
      description:
        "Keep every notice the composer says inside ComposerNotices, which owns the room they may take and the order they are said in",
    },
    schema: [],
    messages: {
      layout:
        "The composer holds {{actual}}. It holds exactly {{expected}}: everything said above the pill goes through ComposerNotices, which bounds the column and decides the order. The queue badge and the delivery row are outside it on purpose — they are controls rather than statements, one short row each, and a control the composer is about to obey must not be somewhere you have to scroll to find.",
      outside:
        "This notice is outside ComposerNotices. Every notice the chrome says goes through the box, which is what bounds the column above the pill and what decides which card is read first.",
      missing:
        'The chrome no longer has an element with className="nessa-composer". Move this rule with it.',
    },
  },
  create(context) {
    const sourceCode = context.sourceCode
    const visitorKeys = sourceCode.visitorKeys
    let composer = null

    const tagOf = (node) =>
      node.type === "JSXFragment" ? "<>" : sourceCode.getText(node.openingElement.name)

    const isComposer = (node) =>
      node.type === "JSXElement" &&
      node.openingElement.attributes.some(
        (attribute) =>
          attribute.type === "JSXAttribute" &&
          attribute.name.name === "className" &&
          attribute.value?.type === "Literal" &&
          attribute.value.value === "nessa-composer",
      )

    const rendered = (node, found) => {
      if (isElement(node)) {
        found.push(tagOf(node))
        return found
      }
      if (node.type === "JSXText") {
        if (node.value.trim() !== "") found.push("text")
        return found
      }
      for (const key of visitorKeys[node.type] ?? []) {
        const value = node[key]
        if (Array.isArray(value)) {
          for (const child of value) if (child?.type) rendered(child, found)
        } else if (value?.type) rendered(value, found)
      }
      return found
    }

    const insideTheBox = (node) => {
      for (let parent = node.parent; parent; parent = parent.parent) {
        if (isElement(parent) && tagOf(parent) === "ComposerNotices") return true
      }
      return false
    }

    return {
      JSXElement(node) {
        if (isComposer(node)) {
          composer = node
          const children = node.children.reduce(
            (found, child) => rendered(child, found),
            [],
          )
          if (children.join(" ") !== composerLayout.join(" ")) {
            context.report({
              node: node.openingElement,
              messageId: "layout",
              data: {
                actual: children.join(", ") || "nothing",
                expected: composerLayout.join(", "),
              },
            })
          }
        }
        if (tagOf(node) === "AgentNotification" && !insideTheBox(node)) {
          context.report({ node, messageId: "outside" })
        }
      },
      "Program:exit"(node) {
        if (!composer) context.report({ node, messageId: "missing" })
      },
    }
  },
}
