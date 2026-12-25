use crate::lines::{ClassifiedSource, RowMark, SourceMarks};

#[derive(Clone, Copy, PartialEq, Eq)]
enum MultilineQuote {
    Double,
    Single,
}

/// Classifies Justfile lines into code vs `#` comments, preserving shebangs (`#!...`) and
/// multiline triple-quoted strings (`"""..."""`, `'''...'''`) as code.
pub(super) fn classify_just_source(source: &[u8]) -> ClassifiedSource {
    let mut marks = SourceMarks::new(source);
    let mut in_multiline: Option<MultilineQuote> = None;

    for (row, line) in source.split(|byte| *byte == b'\n').enumerate() {
        let trimmed = trim_ascii(line);
        if trimmed.is_empty() {
            continue;
        }
        if let Some(quote) = in_multiline {
            marks.mark_row(row, RowMark::Code);
            if closes_multiline(trimmed, quote) {
                in_multiline = None;
            }
            continue;
        }
        if trimmed.starts_with(b"#") && !trimmed.starts_with(b"#!") {
            continue;
        }
        marks.mark_row(row, RowMark::Code);
        in_multiline = opens_unclosed_multiline(trimmed);
    }

    marks.finish()
}

fn trim_ascii(bytes: &[u8]) -> &[u8] {
    let start = bytes
        .iter()
        .position(|byte| !byte.is_ascii_whitespace())
        .unwrap_or(bytes.len());
    let end = bytes
        .iter()
        .rposition(|byte| !byte.is_ascii_whitespace())
        .map_or(start, |index| index + 1);
    bytes.get(start..end).unwrap_or_default()
}

fn opens_unclosed_multiline(line: &[u8]) -> Option<MultilineQuote> {
    let mut index = 0;
    while index + 2 < line.len() {
        let slice = line.get(index..index + 3);
        let quote = match slice {
            Some(b"\"\"\"") => Some(MultilineQuote::Double),
            Some(b"'''") => Some(MultilineQuote::Single),
            _ => None,
        };
        if let Some(quote) = quote {
            let delimiter = delimiter(quote);
            let rest = line.get(index + 3..).unwrap_or_default();
            if let Some(close_pos) =
                find_delimiter(rest, delimiter, quote == MultilineQuote::Double)
            {
                index += 3 + close_pos + 3;
                continue;
            }
            return Some(quote);
        }
        index += 1;
    }
    None
}

fn closes_multiline(line: &[u8], quote: MultilineQuote) -> bool {
    find_delimiter(line, delimiter(quote), quote == MultilineQuote::Double).is_some()
}

fn delimiter(quote: MultilineQuote) -> [u8; 3] {
    match quote {
        MultilineQuote::Double => *b"\"\"\"",
        MultilineQuote::Single => *b"'''",
    }
}

fn find_delimiter(haystack: &[u8], needle: [u8; 3], allow_escape: bool) -> Option<usize> {
    let mut index = 0;
    while index + 2 < haystack.len() {
        if allow_escape && haystack.get(index) == Some(&b'\\') {
            index += 2;
            continue;
        }
        if haystack.get(index..index + 3) == Some(needle.as_slice()) {
            return Some(index);
        }
        index += 1;
    }
    None
}
