use anstyle::{AnsiColor, Style};

pub(super) const HEADING: Style = Style::new().bold();
pub(super) const CREATE: Style = AnsiColor::Cyan.on_default();
pub(super) const ADD: Style = AnsiColor::Green.on_default();
pub(super) const REMOVE: Style = AnsiColor::Red.on_default();
pub(super) const KEEP: Style = Style::new().dimmed();
pub(super) const REJECT: Style = AnsiColor::Red.on_default().bold();
pub(super) const WARNING: Style = AnsiColor::Yellow.on_default().bold();
pub(super) const NOTICE: Style = AnsiColor::Blue.on_default();

pub(super) fn styled(style: Style, text: &str) -> String {
    format!("{style}{text}{style:#}")
}
