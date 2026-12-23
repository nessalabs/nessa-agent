type WithoutRequestId<Params> = Params extends unknown
  ? "requestId" extends keyof Params
    ? Omit<Params, "requestId">
    : Params
  : never

export type ParamsOf<Methods, M extends keyof Methods> = Methods[M] extends {
  params: infer Params
}
  ? WithoutRequestId<Params>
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

export interface Requester<Methods> {
  request<M extends keyof Methods & string>(
    method: M,
    params: ParamsOf<Methods, M>,
    options?: CallOptions,
  ): Promise<ResultOf<Methods, M>>
}
