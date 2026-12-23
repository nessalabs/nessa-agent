import { IssueErrorCode } from "../generated/product.js"
import { refusalAmong } from "./refusal-code.js"

export const issueRefusal = refusalAmong(IssueErrorCode)
