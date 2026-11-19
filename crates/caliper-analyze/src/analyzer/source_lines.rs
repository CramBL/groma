use caliper_model::LineNumber;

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

    #[must_use]
    pub fn line(&self, LineNumber(line_number): LineNumber) -> Option<&'source [u8]> {
        let index = usize::try_from(line_number.get() - 1).ok()?;
        self.source.split(|byte| *byte == b'\n').nth(index)
    }

    #[must_use]
    pub fn is_blank(&self, line_number: LineNumber) -> bool {
        self.line(line_number)
            .is_none_or(|line| line.iter().all(u8::is_ascii_whitespace))
    }
}
