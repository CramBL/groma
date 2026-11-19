use camino::Utf8Path;

use super::{FallbackPathAnalyzer, FileAnalyzer};

#[derive(Debug, Default)]
pub struct AnalyzerRegistry {
    analyzers: Vec<Box<dyn FileAnalyzer>>,
    fallback: FallbackPathAnalyzer,
}

impl AnalyzerRegistry {
    #[must_use]
    pub fn with_analyzer(mut self, analyzer: impl FileAnalyzer + 'static) -> Self {
        self.analyzers.push(Box::new(analyzer));
        self
    }

    #[must_use]
    pub fn analyzer_for(&self, path: &Utf8Path) -> &dyn FileAnalyzer {
        self.analyzers
            .iter()
            .map(AsRef::as_ref)
            .find(|analyzer| analyzer.supports(path))
            .unwrap_or(&self.fallback)
    }
}
