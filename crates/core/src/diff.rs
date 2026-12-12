use similar::TextDiff;

/// Unified diff for display. Non-UTF-8 content is compared lossily.
pub fn unified(before: &[u8], after: &[u8], name: &str) -> String {
    let b = String::from_utf8_lossy(before);
    let a = String::from_utf8_lossy(after);
    TextDiff::from_lines(b.as_ref(), a.as_ref())
        .unified_diff()
        .context_radius(3)
        .header(&format!("a/{name}"), &format!("b/{name}"))
        .to_string()
}
