//! A proposed replacement never supplies a destination, diff header or command.
//! Produce one context-bearing hunk from a checked, on-disk source selection.
use super::*;
use std::path::Path;

const STALE: &str = "The patch, file or project has changed. Review the current source again.";
const LIMIT: usize = 64 * 1024;
pub(super) struct Change {
    pub hunk: String,
    relative: String,
    removed: usize,
    added: usize,
    result_sha256: String,
}

fn append_line(out: &mut String, sign: char, line: &str) {
    out.push(sign);
    out.push_str(line);
    if !line.ends_with('\n') {
        out.push_str("\n\\ No newline at end of file\n");
    }
}

fn format_range(start: usize, count: usize) -> String {
    format!("{},{}", if count == 0 { start } else { start + 1 }, count)
}

pub(super) fn generate(
    root: &str,
    path: &str,
    original: &str,
    edit: &Replacement,
) -> Result<Change> {
    let base = source::root(root)?;
    let relative = Path::new(path)
        .strip_prefix(&base)
        .ok()
        .and_then(Path::to_str)
        .filter(|r| {
            !r.is_empty()
                && r.len() <= 1024
                && !r.contains(['\\', '"'])
                && r.chars().all(|c| !source::control(c))
        })
        .ok_or("Choose a project file with a plain relative name.")?;
    let [first, last] = edit.lines;
    let lines: Vec<_> = original.split_inclusive('\n').collect();
    if first == 0 || first > last || last > lines.len() {
        return Err("Select a valid range of current file lines.".into());
    }
    let replaced = &lines[first - 1..last];
    if edit.text.len() > 32768 || replaced.iter().map(|s| s.len()).sum::<usize>() > 32768 {
        return Err("Select a smaller change. Each side is limited to 32 KiB.".into());
    }
    let mut text = edit.text.replace("\r\n", "\n");
    if text
        .chars()
        .any(|c| source::control(c) && !matches!(c, '\t' | '\n'))
    {
        return Err("Remove control or text direction characters from the change.".into());
    }
    if original.contains("\r\n") {
        if lines
            .iter()
            .any(|l| l.ends_with('\n') && !l.ends_with("\r\n"))
        {
            return Err("Choose a source with consistent line endings.".into());
        }
        text = text.replace('\n', "\r\n");
    }
    if !text.is_empty() && lines[last - 1].ends_with('\n') && !text.ends_with('\n') {
        text.push_str(if original.contains("\r\n") {
            "\r\n"
        } else {
            "\n"
        });
    }
    let mut after = Vec::new();
    after.extend_from_slice(&lines[..first - 1]);
    after.extend(text.split_inclusive('\n'));
    after.extend_from_slice(&lines[last..]);
    if lines == after {
        return Err("Make a change before reviewing a patch.".into());
    }
    if after.is_empty() || after.iter().map(|l| l.len()).sum::<usize>() > 1024 * 1024 {
        return Err("Keep the proposed file nonempty and within 1 MiB.".into());
    }
    // Do not slide repeated text out of the selected region when trimming
    // unchanged prefix and suffix. The hunk must identify this exact edit.
    let added_count = after.len() - (lines.len() - replaced.len());
    let mut lead = first - 1;
    while lead < last && lead < first - 1 + added_count && lines[lead] == after[lead] {
        lead += 1;
    }
    let mut tail = lines.len() - last;
    while tail + lead < lines.len().min(after.len())
        && lines[lines.len() - 1 - tail] == after[after.len() - 1 - tail]
    {
        tail += 1;
    }
    let left = lead.saturating_sub(3);
    let right = tail.saturating_sub(3);
    let mut hunk = format!(
        "@@ -{} +{} @@\n",
        format_range(left, lines.len() - left - right),
        format_range(left, after.len() - left - right)
    );
    for &line in &lines[left..lead] {
        append_line(&mut hunk, ' ', line);
    }
    for &line in &lines[lead..lines.len() - tail] {
        append_line(&mut hunk, '-', line);
    }
    for &line in &after[lead..after.len() - tail] {
        append_line(&mut hunk, '+', line);
    }
    for &line in &lines[lines.len() - tail..lines.len() - right] {
        append_line(&mut hunk, ' ', line);
    }
    if hunk.len() > LIMIT {
        return Err("Patch too large. Keep the hunk within 64 KiB.".into());
    }
    field(&hunk, LIMIT, false, true)?;
    Ok(Change {
        hunk,
        relative: relative.into(),
        removed: lines.len() - lead - tail,
        added: after.len() - lead - tail,
        result_sha256: snapshot::hash(after.concat().as_bytes()),
    })
}

pub(super) fn preview(
    db: &Store,
    request: &PatchRequest,
    prior: Option<&Ticket>,
) -> Result<PatchPreview> {
    scope(db, request.project)?;
    let (file, proof) = source::content(Path::new(&request.path), None)?;
    if proof.sha256 != request.sha256 {
        return Err(STALE.into());
    }
    let Change {
        hunk,
        relative,
        removed,
        added,
        result_sha256,
    } = generate(&request.root, &request.path, &file.text, &request.edit)?;
    let diff = format!("--- a/{relative}\t\n+++ b/{relative}\t\n{hunk}");
    let now = packet::now()?;
    let (request_id, issued_at) = if let Some(t) = prior {
        if !(0..=300).contains(&now.saturating_sub(t.issued_at))
            || t.request_id.len() != 32
            || !t.request_id.bytes().all(|c| c.is_ascii_hexdigit())
        {
            return Err("Patch review expired. Check the file again.".into());
        }
        (t.request_id.clone(), t.issued_at)
    } else {
        (protocol::nonce()?, now)
    };
    let binding = snapshot::hash(&serde_json::to_vec(&(
        "formation.patch/1",
        request,
        file.identity,
        &diff,
        &result_sha256,
        snapshot::revision(&db.db)?,
        &request_id,
        issued_at,
    ))?);
    if prior.is_some_and(|p| p.binding != binding) {
        return Err(STALE.into());
    }
    git::verify(&relative, &file.text, &diff)?;
    let (after, _) = source::content(Path::new(&request.path), None)?;
    if after.identity != file.identity || after.span.sha256 != file.span.sha256 {
        return Err(STALE.into());
    }
    Ok(PatchPreview {
        ticket: Ticket {
            request_id,
            issued_at,
            binding,
        },
        relative,
        diff,
        hunk_sha256: snapshot::hash(hunk.as_bytes()),
        lines: hunk.lines().count(),
        added,
        removed,
        result_sha256,
    })
}

pub(super) fn export(
    db: &Store,
    request: &PatchRequest,
    ticket: Ticket,
    destination: PatchExport,
) -> Result<View> {
    let preview = preview(db, request, Some(&ticket))?;
    match destination {
        PatchExport::Clipboard => Ok(View::PatchCopy { text: preview.diff }),
        PatchExport::Downloads => {
            let dir = std::env::home_dir()
                .ok_or("Missing home directory.")?
                .join("Downloads");
            if dir.starts_with(&request.root) {
                return Err(
                    "Downloads is inside the selected project. Copy the patch instead.".into(),
                );
            }
            let name = format!("formation-{}", ticket.request_id);
            Ok(View::PatchSaved {
                path: Store::export_text(&name, "patch", &preview.diff)?,
            })
        }
    }
}
