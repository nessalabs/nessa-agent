export function pickerModels<Model extends { readonly unlisted?: true }>(
  models: readonly Model[],
  inUse: (model: Model) => boolean,
): readonly Model[] {
  return models.filter((model) => model.unlisted === undefined || inUse(model))
}
