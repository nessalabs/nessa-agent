export function flatShape(shape, defs, refuse) {
  if (typeof shape !== "string" || !Object.hasOwn(defs, shape) || !defs[shape].properties)
    refuse(`${shape} is not a shape of the schema`)
  if (defs[shape]["x-rust-type"]) refuse(`${shape} is written by hand in Rust`)
  for (const [, inner] of JSON.stringify(defs[shape].properties).matchAll(
    /"#\/\$defs\/([^"]+)"/g,
  ))
    if (defs[inner].properties) refuse(`${shape} holds ${inner}, so it is not flat`)
  return shape
}
