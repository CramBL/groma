use tree_sitter::Node;

/// Doxygen doc comments (`/** ... */`, `/*! ... */`, `///`, `//!`), excluding empty `/**/` and
/// decorative `/*** ... ***/` or `////` banners so those stay plain comments.
pub(super) fn is_doxygen_comment(node: Node<'_>, source: &[u8]) -> bool {
    let Some(bytes) = source.get(node.byte_range()) else {
        return false;
    };
    if bytes.starts_with(b"/**") && bytes.ends_with(b"*/") {
        return bytes.len() >= 5 && bytes.get(3) != Some(&b'*');
    }
    if bytes.starts_with(b"/*!") && bytes.ends_with(b"*/") {
        return bytes.len() >= 5;
    }
    if bytes.starts_with(b"///") {
        return bytes.get(3) != Some(&b'/');
    }
    bytes.starts_with(b"//!")
}
