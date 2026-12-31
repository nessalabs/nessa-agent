import type { InstallPart, PhonesListed } from "../model/phones"
import type { Look } from "../model/look"
import type { InputLimits, PhoneInput } from "../model/phone-inputs"
import type { PicturePacket } from "../model/picture-packet"
import type { ThingsThere } from "../model/things"
import type { SimulatorRefusal } from "../model/words"

export type Answered<Value> =
  | { readonly ok: true; readonly value: Value }
  | { readonly ok: false; readonly why: SimulatorRefusal; readonly words?: string }

export type PictureEnd = "lost" | "denied"

export interface PictureReader {
  draw(packet: PicturePacket): Promise<void>
  ended(why: PictureEnd): void
}

export interface OpenPicture {
  close(): void
}

export interface SimulatorsSource {
  readonly limits: InputLimits
  newTouchId(): string
  list(): Promise<Answered<PhonesListed>>
  start(phoneId: string): Promise<Answered<void>>
  stop(phoneId: string): Promise<Answered<void>>
  repair(phoneId: string): Promise<Answered<void>>
  install(part: InstallPart): Promise<Answered<void>>
  cancelInstall(): Promise<Answered<void>>
  look(phoneId: string): Promise<Answered<Look>>
  setLook(phoneId: string, look: Look): Promise<Answered<void>>
  things(phoneId: string): Promise<Answered<ThingsThere>>
  input(phoneId: string, input: PhoneInput): Promise<Answered<void>>
  watch(phoneId: string, reader: PictureReader): OpenPicture
}

export interface PictureSize {
  readonly width: number
  readonly height: number
}

export interface Film {
  draw(turn: number): void
  end(): Promise<Blob | undefined>
}

export interface PhonePicture {
  draw(packet: PicturePacket): Promise<void>
  photo(turn: number): Promise<Blob | undefined>
  film(turn: number, folds: boolean, onFull: () => void): Film | undefined
  close(): void
}

export interface PictureWanted {
  turnOf(size: PictureSize): number
  onSize(size: PictureSize): void
  onPainted(size: PictureSize): void
}

export type DrawPictures = (
  canvas: HTMLCanvasElement,
  wanted: PictureWanted,
) => PhonePicture
