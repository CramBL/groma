#[derive(Clone, Copy, Debug)]
pub struct SourceLines<'source> {
    source: &'source [u8],
}

impl<'source> SourceLines<'source> {
    #[must_use]
    pub fn new(source: &'source [u8]) -> Self {
        Self { source }
    }

    #[must_use]
    pub fn as_bytes(&self) -> &'source [u8] {
        self.source
    }

    /// Whether each line, in order, is empty or only holds whitespace.
    pub(super) fn blank_lines(&self) -> Vec<bool> {
        self.source
            .split(|byte| *byte == b'\n')
            .map(|line| line.iter().all(u8::is_ascii_whitespace))
            .collect()
    }
}
