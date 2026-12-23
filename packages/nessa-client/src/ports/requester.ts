type Without<Shape, Key extends string> = Shape extends unknown ? Omit<Shape, Key> : never

export type ParamsOf<Methods, M extends keyof Methods> = Methods[M] extends {
  params: infer Params
}
  ? Methods[M] extends { requestId: true }
    ? Without<Params, "requestId">
    : Params
  : never

export type ResultOf<Methods, M extends keyof Methods> = Methods[M] extends {
  result: infer Result
}
  ? Result
  : never

export type CallOptions = {
  requestId?: string
  signal?: AbortSignal
  timeoutMs?: number
}

export type OptionsOf<Methods, M extends keyof Methods> = Methods[M] extends {
  requestId: true
}
  ? CallOptions
  : Omit<CallOptions, "requestId"> & { requestId?: never }

export interface Requester<Methods> {
  request<M extends keyof Methods & string>(
    method: M,
    params: ParamsOf<Methods, M>,
    options?: OptionsOf<Methods, M>,
  ): Promise<ResultOf<Methods, M>>
}
