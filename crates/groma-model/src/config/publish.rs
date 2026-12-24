use std::num::NonZeroUsize;

use er::Er;
use serde::Deserialize;

const DEFAULT_MAX_COMMENT_BYTES: NonZeroUsize = NonZeroUsize::new(60_000).unwrap();
const DEFAULT_MAX_TABLE_ROWS: NonZeroUsize = NonZeroUsize::new(10).unwrap();

#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PublishConfig {
    pub comment_marker: CommentMarker,
    pub create_missing_labels: bool,
    pub max_comment_bytes: NonZeroUsize,
    /// Rows the change table shows before the rest is folded into a single row.
    pub max_table_rows: NonZeroUsize,
    pub show_logo: bool,
    /// Whether blank lines count in the change table, under Other, and toward the size label.
    pub count_blank_lines: bool,
}

impl Default for PublishConfig {
    fn default() -> Self {
        Self {
            comment_marker: CommentMarker::built_in("<!-- groma:summary -->"),
            create_missing_labels: true,
            max_comment_bytes: DEFAULT_MAX_COMMENT_BYTES,
            max_table_rows: DEFAULT_MAX_TABLE_ROWS,
            show_logo: true,
            count_blank_lines: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(try_from = "String")]
pub struct CommentMarker(String);

#[derive(Er)]
pub struct InvalidCommentMarkerError {
    pub comment_marker: String,
    pub msg: &'static str,
}

impl CommentMarker {
    fn built_in(comment_marker: &'static str) -> Self {
        debug_assert!(
            Self::try_from(comment_marker.to_owned()).is_ok(),
            "built-in comment marker is valid"
        );
        Self(comment_marker.to_owned())
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for CommentMarker {
    type Error = InvalidCommentMarkerError;

    fn try_from(comment_marker: String) -> Result<Self, Self::Error> {
        let is_html_comment = comment_marker
            .strip_prefix("<!--")
            .and_then(|rest| rest.strip_suffix("-->"))
            .is_some_and(|content| !content.trim().is_empty() && !content.contains("--"));
        if is_html_comment && !comment_marker.contains('\n') {
            Ok(Self(comment_marker))
        } else {
            Err(InvalidCommentMarkerError::new(
                comment_marker,
                "expected a single-line HTML comment, for example \"<!-- groma:summary -->\"",
            ))
        }
    }
}
