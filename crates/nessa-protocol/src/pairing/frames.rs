#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FrameTooLarge;

pub struct FrameReader {
    limit: usize,
    prefix: [u8; 4],
    prefix_read: usize,
    body: Option<Vec<u8>>,
    body_read: usize,
    refused: bool,
}
impl FrameReader {
    pub fn new(limit: usize) -> Self {
        Self {
            limit,
            prefix: [0; 4],
            prefix_read: 0,
            body: None,
            body_read: 0,
            refused: false,
        }
    }
    pub fn unfilled(&mut self) -> Result<&mut [u8], FrameTooLarge> {
        if self.refused {
            return Err(FrameTooLarge);
        }
        Ok(match &mut self.body {
            Some(body) => &mut body[self.body_read..],
            None => &mut self.prefix[self.prefix_read..],
        })
    }
    pub fn filled(&mut self, count: usize) -> Result<Option<Vec<u8>>, FrameTooLarge> {
        if self.refused {
            return Err(FrameTooLarge);
        }
        if let Some(body) = &self.body {
            self.body_read += count;
            if self.body_read < body.len() {
                return Ok(None);
            }
            self.body_read = 0;
            return Ok(self.body.take());
        }
        self.prefix_read += count;
        if self.prefix_read < self.prefix.len() {
            return Ok(None);
        }
        self.prefix_read = 0;
        let length = u32::from_be_bytes(self.prefix) as usize;
        if length > self.limit {
            self.refused = true;
            return Err(FrameTooLarge);
        }
        if length == 0 {
            return Ok(Some(Vec::new()));
        }
        self.body = Some(vec![0; length]);
        Ok(None)
    }
}

pub fn encode_frame(limit: usize, body: &[u8]) -> Result<Vec<u8>, FrameTooLarge> {
    if body.len() > limit {
        return Err(FrameTooLarge);
    }
    let length = u32::try_from(body.len()).map_err(|_| FrameTooLarge)?;
    let mut frame = Vec::with_capacity(4 + body.len());
    frame.extend_from_slice(&length.to_be_bytes());
    frame.extend_from_slice(body);
    Ok(frame)
}

#[cfg(test)]
#[path = "../../tests/pairing/frames.rs"]
mod tests;
