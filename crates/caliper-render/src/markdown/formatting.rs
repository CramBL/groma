use caliper_model::LineDelta;

pub(super) fn code_span(text: &str) -> String {
    let longest_backtick_run = text
        .split(|character| character != '`')
        .map(str::len)
        .max()
        .unwrap_or(0);
    let fence = "`".repeat(longest_backtick_run + 1);
    let padding = if text.starts_with('`') || text.ends_with('`') {
        " "
    } else {
        ""
    };
    format!("{fence}{padding}{text}{padding}{fence}")
}

pub(super) fn line_delta(LineDelta { added, deleted }: LineDelta) -> String {
    if added == 0 && deleted == 0 {
        "0".to_owned()
    } else {
        format!("+{added} / -{deleted}")
    }
}

pub(super) fn either_or(alternatives: &[String]) -> Option<String> {
    match alternatives {
        [] => None,
        [only] => Some(only.clone()),
        [first @ .., last] => Some(format!("{} or {last}", first.join(", "))),
    }
}
