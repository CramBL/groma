use caliper_model::LineDelta;

pub(super) fn changed_lines(LineDelta { added, deleted }: LineDelta) -> u32 {
    added.saturating_add(deleted)
}
