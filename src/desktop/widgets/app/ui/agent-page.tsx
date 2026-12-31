import { pageTokensStyleId } from "@nessa/client/internal"
import type { PageLeft } from "../../../../conversation"
import type { SandboxOrigin } from "../application/ports"
import {
  hostContextNotification,
  SandboxedDocumentFrame,
} from "./sandboxed-document-frame"

const plain = `<meta name="viewport" content="width=device-width"><style>
body{margin:0;padding:16px;background:transparent;color:var(--foreground);font:14px/20px var(--nessa-font-sans,system-ui),system-ui,sans-serif}
:where(button,input,select,textarea){font:inherit;color:inherit;box-sizing:border-box;border:0;border-radius:10px;padding:8px 12px;margin-block:4px;background:color-mix(in srgb,var(--foreground) 10%,transparent)}
:where(input[type=checkbox],input[type=radio],input[type=range]){accent-color:currentColor;padding:0}
</style>`

const followsTheme = `(function(){
var host=parent,name=${JSON.stringify(pageTokensStyleId)};
addEventListener("message",function(event){
if(event.source!==host||!event.data||event.data.method!==${JSON.stringify(hostContextNotification)})return;
var context=event.data.params,style=document.getElementById(name),rule=style&&style.sheet&&style.sheet.cssRules[0];
if(!context||!context.tokens||!rule)return;
rule.style.setProperty("color-scheme",context.theme);
Object.keys(context.tokens).forEach(function(token){rule.style.setProperty(token,context.tokens[token])})
})
})()`

const keyboardHeld = () => undefined

export default function AgentPage({
  html,
  title,
  sandbox,
  onLeft,
}: {
  html: string
  title: string
  sandbox: SandboxOrigin
  onLeft: (why: PageLeft) => void
}) {
  return (
    <SandboxedDocumentFrame
      html={plain + html}
      title={title}
      sandbox={sandbox}
      className="agent-page"
      injectHostTokens
      client={followsTheme}
      onPressed={keyboardHeld}
      onKeepsTakingKeys={() => onLeft("took-keys")}
      onTimeout={() => onLeft("broken")}
      onCrashed={() => onLeft("broken")}
      dataAttributes={{ "data-agent-page": "" }}
    />
  )
}
