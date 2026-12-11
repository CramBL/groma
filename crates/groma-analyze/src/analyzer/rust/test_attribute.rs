use groma_model::AttributePath;
use tree_sitter::Node;

pub(super) enum AttributeMeaning {
    TestOnly,
    Documentation,
    Other,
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
