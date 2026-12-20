/**
 * The answers of the `voice.*` methods. Their shape is checked against the
 * product schema where the answer arrives; no rule here crosses fields.
 */
import type {
  VoiceCall,
  VoiceCallLeaseResult,
  VoiceReadResult,
  VoiceStatus,
} from "../generated/product.js"

export function voiceStatus(value: unknown): VoiceStatus {
  return value as VoiceStatus
}

export function voiceCall(value: unknown): VoiceCall {
  return value as VoiceCall
}

export function voiceRead(value: unknown): VoiceReadResult {
  return value as VoiceReadResult
}

export function voiceLease(value: unknown): VoiceCallLeaseResult {
  return value as VoiceCallLeaseResult
}
