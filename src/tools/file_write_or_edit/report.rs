use std::borrow::Cow;
use std::fmt::Write as _;
use std::path::Path;

use similar::{ChangeTag, TextDiff};

use super::matcher::ToleranceKind;
use crate::utils::floor_char_boundary;

const DIFF_CONTEXT_LINES: usize = 3;
pub(super) const MAX_DIFF_LINES: usize = 200;
pub(super) const MAX_DIFF_INPUT_BYTES: usize = 512 * 1024;
/// A line count does not bound a diff: one minified or generated line can be
/// tens of kilobytes, and an edit repeats it as both `-` and `+`.
pub(super) const MAX_DIFF_LINE_BYTES: usize = 400;
pub(super) const MAX_DIFF_BYTES: usize = 16 * 1024;
/// Unchanged text kept before the first difference of a clipped line.
const DIFF_LINE_LEAD_BYTES: usize = 80;

pub(super) fn change_summary(previous: &str, current: &str) -> Option<String> {
    if previous == current {
        return None;
    }
    if previous.len().saturating_add(current.len()) > MAX_DIFF_INPUT_BYTES {
        let (before, after) = (previous.lines().count(), current.lines().count());
        return Some(format!("Changes: {before} -> {after} lines (file too large to diff)"));
    }

    let diff = TextDiff::from_lines(previous, current);
    let (mut added, mut removed) = (0_usize, 0_usize);
    for change in diff.iter_all_changes() {
        match change.tag() {
            ChangeTag::Insert => added += 1,
            ChangeTag::Delete => removed += 1,
            ChangeTag::Equal => {}
        }
    }
    let rendered = diff.unified_diff().context_radius(DIFF_CONTEXT_LINES).to_string();
    if rendered.lines().count() > MAX_DIFF_LINES {
        return Some(format!("Changes: +{added} -{removed} lines (diff too large to show)"));
    }
    // Redact while lines are whole: a clip could split a secret and leave a
    // fragment the result-level redaction no longer recognizes.
    let rendered = crate::utils::redact::redact(rendered.trim_end());
    Some(format!("Changes (+{added} -{removed}):\n{}", bound_diff(&rendered)))
}

/// Clip overlong lines around what changed in them, then cap the whole diff.
fn bound_diff(rendered: &str) -> String {
    let lines = rendered.lines().collect::<Vec<_>>();
    let mut bounded = String::with_capacity(rendered.len().min(MAX_DIFF_BYTES));
    for (index, (line, focus)) in lines.iter().zip(first_differences(&lines)).enumerate() {
        let line = clip_line(line, focus);
        if bounded.len() + line.len() > MAX_DIFF_BYTES {
            let _ = write!(bounded, "[... {} more diff lines not shown]", lines.len() - index);
            return bounded;
        }
        bounded.push_str(&line);
        bounded.push('\n');
    }
    bounded.truncate(bounded.trim_end().len());
    bounded
}

/// For each diff line, the byte where it stops matching its counterpart: the
/// nth `-` of a change run is compared with the nth `+`. Other lines get zero.
fn first_differences(lines: &[&str]) -> Vec<usize> {
    let mut offsets = vec![0; lines.len()];
    let (mut removed, mut added) = (Vec::new(), Vec::new());
    for index in 0..=lines.len() {
        let kind = lines.get(index).and_then(|line| line.bytes().next());
        // "\ No newline at end of file" sits between the two halves of a run.
        if kind == Some(b'\\') {
            continue;
        }
        if (kind != Some(b'+') && !added.is_empty()) || !matches!(kind, Some(b'+' | b'-')) {
            for (old, new) in removed.drain(..).zip(added.drain(..)) {
                let (before, after): (&str, &str) = (lines[old], lines[new]);
                let shared = before.bytes().skip(1).zip(after.bytes().skip(1));
                let offset = 1 + shared.take_while(|(before, after)| before == after).count();
                (offsets[old], offsets[new]) = (offset, offset);
            }
            removed.clear();
            added.clear();
        }
        match kind {
            Some(b'-') => removed.push(index),
            Some(b'+') => added.push(index),
            _ => {}
        }
    }
    offsets
}

fn clip_line(line: &str, focus: usize) -> Cow<'_, str> {
    if line.len() <= MAX_DIFF_LINE_BYTES {
        return Cow::Borrowed(line);
    }
    // The leading diff marker always stays, whatever the window covers.
    let marker = line.chars().next().map_or(0, char::len_utf8);
    let latest = line.len() - MAX_DIFF_LINE_BYTES;
    let start = focus.saturating_sub(DIFF_LINE_LEAD_BYTES).min(latest);
    let start = floor_char_boundary(line, start).max(marker);
    let end = floor_char_boundary(line, start + MAX_DIFF_LINE_BYTES);
    let mut clipped = line[..marker].to_string();
    if start > marker {
        let _ = write!(clipped, "[... {} bytes]", start - marker);
    }
    clipped.push_str(&line[start..end]);
    if end < line.len() {
        let _ = write!(clipped, "[... {} bytes]", line.len() - end);
    }
    Cow::Owned(clipped)
}

pub(super) fn operation_result(
    action: &str,
    file_path: &str,
    path: &Path,
    content: &str,
    tolerances: &[ToleranceKind],
    previous: Option<&str>,
) -> String {
    let mut result = format!("Successfully {action} {file_path}");
    if !tolerances.is_empty() {
        let names = tolerances
            .iter()
            .map(|tolerance| tolerance.display_name())
            .collect::<Vec<_>>()
            .join(", ");
        let _ = write!(
            result,
            "\n\nNote: matched after tolerating {names} differences — your SEARCH text didn't \
             match the file exactly. Re-read the file if you expected an exact match."
        );
    }
    if let Some(diff) = previous.and_then(|previous| change_summary(previous, content)) {
        let _ = write!(result, "\n\n{diff}");
    }
    if let Some(warning) = crate::utils::syntax::syntax_warning(path, content) {
        let _ = write!(result, "\n\n{warning}");
    }
    result
}
