use std::num::NonZeroUsize;

use er::Er;
use serde::Deserialize;

#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PublishConfig {
    pub comment_marker: CommentMarker,
    pub bootstrap_missing_labels: bool,
    pub max_comment_bytes: NonZeroUsize,
}

impl Default for PublishConfig {
    fn default() -> Self {
        Self {
            comment_marker: CommentMarker::built_in("<!-- caliper:summary -->"),
            bootstrap_missing_labels: true,
            max_comment_bytes: NonZeroUsize::new(60_000).expect("60000 is non-zero"),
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
        Self::try_from(comment_marker.to_owned()).expect("built-in comment marker is valid")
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
                "expected a single-line HTML comment, for example \"<!-- caliper:summary -->\"",
            ))
        }
    }
}
