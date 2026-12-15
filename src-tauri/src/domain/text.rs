fn byte_index_at_utf16(text: &str, target: usize) -> Option<usize> {
    let mut units = 0;
    for (byte_index, ch) in text.char_indices() {
        if units == target {
            return Some(byte_index);
        }
        units += ch.len_utf16();
        if units > target {
            return None;
        }
    }
    (units == target).then_some(text.len())
}

pub fn slice_utf16(text: &str, start: usize, end: usize) -> Option<&str> {
    if start >= end {
        return None;
    }
    let start_byte = byte_index_at_utf16(text, start)?;
    let end_byte = byte_index_at_utf16(text, end)?;
    Some(&text[start_byte..end_byte])
}

pub fn locate_substring(body: &str, needle: &str) -> Option<(usize, usize)> {
    if needle.is_empty() {
        return None;
    }
    let start_byte = body.find(needle)?;
    let end_byte = start_byte + needle.len();
    let start = body[..start_byte].encode_utf16().count();
    let end = body[..end_byte].encode_utf16().count();
    Some((start, end))
}

pub fn matches_utf16_slice(body: &str, text: &str, start: usize, end: usize) -> bool {
    !text.is_empty() && slice_utf16(body, start, end) == Some(text)
}

#[cfg(test)]
mod tests {
    use super::{locate_substring, matches_utf16_slice, slice_utf16};

    #[test]
    fn slices_chinese_and_newlines_by_utf16_offsets() {
        let body = "第一行\n第二行";
        assert_eq!(slice_utf16(body, 0, 3), Some("第一行"));
        assert_eq!(slice_utf16(body, 4, 7), Some("第二行"));
        assert_eq!(slice_utf16(body, 3, 4), Some("\n"));
        assert_eq!(
            slice_utf16(body, 0, body.encode_utf16().count()),
            Some(body)
        );
    }

    #[test]
    fn emoji_counts_as_two_utf16_units_and_must_not_split_surrogate_pair() {
        let body = "a😀b";
        assert_eq!(body.encode_utf16().count(), 4);
        assert_eq!(slice_utf16(body, 1, 3), Some("😀"));
        assert_eq!(slice_utf16(body, 0, 4), Some(body));
        assert_eq!(slice_utf16(body, 2, 4), None);
    }

    #[test]
    fn rejects_out_of_range_empty_and_reversed_ranges() {
        let body = "abc";
        assert_eq!(slice_utf16(body, 0, 0), None);
        assert_eq!(slice_utf16(body, 2, 1), None);
        assert_eq!(slice_utf16(body, 0, 4), None);
        assert_eq!(slice_utf16(body, 3, 4), None);
        assert_eq!(slice_utf16("", 0, 1), None);
    }

    #[test]
    fn locate_returns_first_occurrence_in_utf16_units() {
        let body = "😀做完了调查，又做完了调查";
        let (start, end) = locate_substring(body, "做完了调查").unwrap();
        assert_eq!((start, end), (2, 7));
        assert_eq!(slice_utf16(body, start, end), Some("做完了调查"));
        assert_eq!(locate_substring(body, ""), None);
        assert_eq!(locate_substring(body, "不存在"), None);
    }

    #[test]
    fn matches_requires_exact_slice() {
        let body = "今天写完周报";
        let (start, end) = locate_substring(body, "写完周报").unwrap();
        assert!(matches_utf16_slice(body, "写完周报", start, end));
        assert!(!matches_utf16_slice(body, "写周报", start, end));
        assert!(!matches_utf16_slice(body, "", start, end));
    }
}
