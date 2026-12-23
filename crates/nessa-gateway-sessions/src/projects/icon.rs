use base64::{engine::general_purpose::STANDARD, Engine as _};
use nessa_contract_sessions::shapes::ChannelIcon;
use nessa_images::{normalize, Encoding, Limits};

const ICON_BYTES: u64 = 64 * 1024;
const ICON_EDGE_PX: u32 = 128;

pub(super) fn fitted(bytes: Vec<u8>) -> Option<ChannelIcon> {
    if is_svg(&bytes) {
        return (bytes.len() as u64 <= ICON_BYTES).then(|| ChannelIcon {
            media_type: "image/svg+xml".to_owned(),
            data: STANDARD.encode(&bytes),
        });
    }
    let encodings = vec![Encoding::Png, Encoding::Jpeg];
    let limits = Limits::new(encodings, ICON_BYTES, ICON_EDGE_PX).ok()?;
    let fitted = normalize(&bytes, &limits).ok()?;
    matches!(fitted.encoding, Encoding::Png | Encoding::Jpeg).then(|| ChannelIcon {
        media_type: fitted.encoding.media_type().to_owned(),
        data: STANDARD.encode(&fitted.bytes),
    })
}

fn is_svg(bytes: &[u8]) -> bool {
    let head = &bytes[..bytes.len().min(1024)];
    let text = match std::str::from_utf8(head) {
        Ok(text) => text,
        Err(error) => std::str::from_utf8(&head[..error.valid_up_to()]).unwrap_or_default(),
    };
    let text = text.trim_start_matches('\u{feff}').trim_start();
    ["<svg", "<?xml", "<!--", "<!DOCTYPE svg"]
        .iter()
        .any(|start| text.starts_with(start))
        && text.contains("<svg")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spec_sessarea_064_the_icon_bound_is_the_schema_one() {
        let schema: serde_json::Value =
            serde_json::from_str(include_str!("../../../../protocol/product/v1.json")).unwrap();
        let data = schema
            .pointer("/$defs/ChannelIcon/properties/data/maxLength")
            .and_then(serde_json::Value::as_u64)
            .unwrap();
        assert_eq!(ICON_BYTES.div_ceil(3) * 4, data);
    }

    #[test]
    fn spec_sessarea_064_an_svg_passes_as_it_is_and_a_large_one_is_no_icon() {
        let small = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1 1"/>"#;
        let icon = fitted(small.to_vec()).expect("a small svg is an icon");
        assert_eq!(icon.media_type, "image/svg+xml");
        assert_eq!(STANDARD.decode(icon.data).unwrap(), small);
        let mut large = b"<svg>".to_vec();
        large.resize(70_000, b' ');
        assert!(fitted(large).is_none());
    }

    #[test]
    fn spec_sessarea_064_something_that_is_no_picture_is_no_icon() {
        assert!(fitted(b"not a picture".to_vec()).is_none());
        assert!(fitted(b"<html><svg/></html>".to_vec()).is_none());
    }
}
