#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field<'a> {
    Text(&'a str),
    Number(u64),
    Bytes(&'a [u8]),
}

fn append(into: &mut Vec<u8>, bytes: &[u8]) {
    into.extend_from_slice(&(bytes.len() as u64).to_be_bytes());
    into.extend_from_slice(bytes);
}

pub fn bound(fields: &[Field<'_>]) -> Vec<u8> {
    let mut out = Vec::new();
    for field in fields {
        match field {
            Field::Text(text) => append(&mut out, text.as_bytes()),
            Field::Number(number) => append(&mut out, number.to_string().as_bytes()),
            Field::Bytes(bytes) => append(&mut out, bytes),
        }
    }
    out
}
