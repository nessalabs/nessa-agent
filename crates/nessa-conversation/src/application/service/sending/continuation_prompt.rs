use nessa_product_values::{json_bytes, limits::MAX_MESSAGE_JSON_BYTES};

pub(super) fn continuation_prompt(user_text: &str, max_bytes: usize) -> String {
    const NOTICE: &str =
        "The usage limit reset. Continue the request that was waiting.\n\nThe request was:\n";
    if max_bytes == 0 {
        return String::new();
    }
    let notice_end = floor_bytes(NOTICE, max_bytes);
    let mut prompt = NOTICE[..notice_end].to_owned();
    let room = max_bytes.saturating_sub(prompt.len());
    if room == 0 {
        return prompt;
    }
    let text = user_text.trim();
    let end = floor_bytes(text, room);
    prompt.push_str(&text[..end]);
    loop {
        let over = json_bytes(&prompt).saturating_sub(MAX_MESSAGE_JSON_BYTES);
        if over == 0 {
            return prompt;
        }
        let kept = prompt.len().saturating_sub(over.div_ceil(6));
        prompt.truncate(floor_bytes(&prompt, kept));
    }
}

fn floor_bytes(text: &str, max: usize) -> usize {
    if text.len() <= max {
        return text.len();
    }
    let mut end = max;
    while end > 0 && !text.is_char_boundary(end) {
        end -= 1;
    }
    end
}
