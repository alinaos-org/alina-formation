//! Frozen ADR 032 rules for the two original datasets and paired benchmarks.
use super::TaskKind;

pub(super) fn detect(question: &str) -> TaskKind {
    let lower = question.to_ascii_lowercase();
    let words: Vec<_> = lower
        .split(|c: char| !c.is_alphanumeric())
        .filter(|s| !s.is_empty())
        .collect();
    let has = |terms: &[&str]| words.iter().any(|word| terms.contains(word));
    let phrase = |a, b| words.windows(2).any(|pair| pair == [a, b]);
    // Prefer an explicit deliverable to incidental subject matter.
    if has(&[
        "rewrite",
        "draft",
        "proofread",
        "translate",
        "summarize",
        "summarise",
        "polish",
        "condense",
        "edit",
    ]) || has(&[
        "email",
        "newsletter",
        "announcement",
        "apology",
        "letter",
        "paragraph",
        "message",
    ]) && has(&[
        "write", "prepare", "turn", "compose", "make", "explain", "shorten",
    ]) {
        return TaskKind::Writing;
    }
    if has(&[
        "debug",
        "refactor",
        "implement",
        "compile",
        "patch",
        "panic",
    ]) || phrase("unit", "test")
        || phrase("regression", "test")
    {
        return TaskKind::Code;
    }
    if has(&[
        "studies",
        "benchmarks",
        "sources",
        "investigate",
        "evidence",
        "evaluate",
        "analyze",
        "analyse",
    ]) || phrase("look", "up")
        || phrase("fact", "check")
        || phrase("what", "changed")
    {
        return TaskKind::Research;
    }
    if has(&[
        "rust",
        "python",
        "typescript",
        "javascript",
        "sql",
        "bash",
        "script",
        "compiler",
    ]) || (has(&["code", "function"])
        && has(&[
            "this", "write", "create", "review", "fix", "return", "returns", "generate", "test",
            "run", "build",
        ]))
    {
        return TaskKind::Code;
    }
    if has(&["compare"]) || words.iter().take(3).any(|w| *w == "research") {
        return TaskKind::Research;
    }
    TaskKind::General
}
