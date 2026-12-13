use groma_model::AttributePath;
use tree_sitter::Node;

pub(super) enum AttributeMeaning {
    TestOnly,
    Documentation,
    Other,
}

pub(super) fn is_comment(node: Node<'_>) -> bool {
    matches!(node.kind(), "line_comment" | "block_comment")
}

/// The `attributes` node that applies to `node` itself, which the grammar puts first among its
/// children; any later `attributes` child applies to the sibling after it instead.
pub(super) fn leading_attributes(node: Node<'_>) -> Option<Node<'_>> {
    let mut cursor = node.walk();
    node.children(&mut cursor)
        .find(|child| !is_comment(*child))
        .filter(|child| child.kind() == "attributes")
}

/// The row of the first attribute when any of them is test-only; doc comments above it stay
/// documentation.
pub(super) fn test_only_attributes_start_row(
    attributes: Node<'_>,
    source: &[u8],
    test_attributes: &[AttributePath],
) -> Option<usize> {
    let mut cursor = attributes.walk();
    let attribute_items: Vec<Node<'_>> = attributes
        .named_children(&mut cursor)
        .filter(|child| child.kind() == "attribute_item")
        .collect();
    let is_test_only = attribute_items.iter().any(|attribute_item| {
        matches!(
            attribute_meaning(*attribute_item, source, test_attributes),
            AttributeMeaning::TestOnly
        )
    });
    is_test_only
        .then(|| attribute_items.first())
        .flatten()
        .map(|first| first.start_position().row)
}

pub(super) fn attribute_meaning(
    attribute_item: Node<'_>,
    source: &[u8],
    test_attributes: &[AttributePath],
) -> AttributeMeaning {
    let Some(attribute) = attribute_item
        .named_child(0)
        .filter(|node| node.kind() == "attribute")
    else {
        return AttributeMeaning::Other;
    };
    let Some(path) = attribute
        .named_child(0)
        .and_then(|node| node.utf8_text(source).ok())
    else {
        return AttributeMeaning::Other;
    };
    let path: String = path
        .chars()
        .filter(|character| !character.is_whitespace())
        .collect();
    match path.as_str() {
        "test" => AttributeMeaning::TestOnly,
        "doc" => AttributeMeaning::Documentation,
        "cfg" => {
            let requires_test = attribute
                .child_by_field_name("arguments")
                .is_some_and(|arguments| cfg_predicate_mentions_test(arguments, source));
            if requires_test {
                AttributeMeaning::TestOnly
            } else {
                AttributeMeaning::Other
            }
        }
        _ if test_attributes
            .iter()
            .any(|test_attribute| matches_test_attribute(&path, test_attribute)) =>
        {
            AttributeMeaning::TestOnly
        }
        _ => AttributeMeaning::Other,
    }
}

/// A configured attribute matches its own path, and a single-segment entry also matches the
/// final segment of a qualified path, so `rstest` covers `#[rstest::rstest]`. Entries with
/// several segments only match their full path.
fn matches_test_attribute(path: &str, test_attribute: &AttributePath) -> bool {
    if test_attribute.as_str() == path {
        return true;
    }
    let mut segments = test_attribute.segments();
    let Some(only_segment) = segments.next() else {
        return false;
    };
    segments.next().is_none() && path.rsplit("::").next() == Some(only_segment)
}

fn cfg_predicate_mentions_test(token_tree: Node<'_>, source: &[u8]) -> bool {
    let mut cursor = token_tree.walk();
    let mut children = token_tree.named_children(&mut cursor).peekable();
    while let Some(child) = children.next() {
        match child.kind() {
            "identifier" => match child.utf8_text(source) {
                Ok("test") => return true,
                Ok("not") => {
                    children.next_if(|next| next.kind() == "token_tree");
                }
                _ => {}
            },
            "token_tree" if cfg_predicate_mentions_test(child, source) => return true,
            _ => {}
        }
    }
    false
}
