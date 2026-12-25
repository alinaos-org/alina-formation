//! A single scratch edit, with an explicit path from a code reply to review.
//! No renderer operation writes the checkout or interprets model commands.
use super::*;
use std::path::Path;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PatchAction {
    Open,
    Back,
    Edit,
    Suggestion,
    Reset,
    Discard,
    Check,
    Save,
    Copy,
    Attach,
}

pub(super) struct Scratch {
    pub file: String,
    pub original: String,
    pub editor: Entity<Editor>,
    pub request: PatchRequest,
    pub preview: Option<PatchPreview>,
    pub suggestion: Option<String>,
    origin: Step,
}

// Do not guess which block to take, parse diff instructions or extract a path.
fn code(reply: &str) -> Option<String> {
    let mut lines = reply.split_inclusive('\n');
    let first = lines.find(|line| line.trim().starts_with("```"))?;
    let language = first.trim().strip_prefix("```")?.trim();
    if !language
        .chars()
        .all(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | '+' | '#' | '.'))
        || matches!(language.to_ascii_lowercase().as_str(), "diff" | "patch")
    {
        return None;
    }
    let mut snippet = String::new();
    for line in lines.by_ref() {
        if line.trim() == "```" {
            return (!snippet.trim().is_empty() && !lines.any(|s| s.trim().starts_with("```")))
                .then(|| snippet.replace("\r\n", "\n"));
        }
        if line.trim().starts_with("```") || snippet.len() + line.len() > 32768 {
            return None;
        }
        snippet.push_str(line);
    }
    None
}

fn replace(e: &Entity<Editor>, text: &str, cx: &mut Context<Desktop>) {
    e.update(cx, |e, cx| e.set_excerpt(text, cx));
}

impl Scratch {
    fn prepare(d: &Desk, project: i64, cx: &mut Context<Desktop>) -> Result<Self, &'static str> {
        let page = d
            .browser
            .page
            .as_ref()
            .filter(|p| !p.query.changes)
            .ok_or("Open the current file and choose the lines to edit first.")?;
        let path = Path::new(&page.query.root)
            .join(&page.query.relative)
            .to_str()
            .ok_or("Select a UTF-8 path.")?
            .to_owned();
        let input = if d.step == Step::Files {
            &d.browser.lines
        } else {
            if d.file.as_ref() != Some(&path)
                || d.proof
                    .as_ref()
                    .is_none_or(|p| p.change.is_some() || p.sha256 != page.proof.sha256)
            {
                return Err("Open the current file and choose lines to edit.");
            }
            &d.fields.lines
        };
        let lines = browser::range(&value(input, cx))?;
        let [start, end] = lines;
        if start < page.query.first || end > page.last {
            return Err("Keep the range within this visible page so the original can be reviewed.");
        }
        let original = page
            .text
            .split_inclusive('\n')
            .skip(start - page.query.first)
            .take(end - start + 1)
            .collect::<String>()
            .replace("\r\n", "\n");
        let editor = super::input(
            "Replacement code",
            "Type or paste replacement lines…",
            10,
            32768,
            cx,
        );
        editor.update(cx, |e, _| e.code = true);
        replace(&editor, &original, cx);
        let suggestion = d
            .answer
            .as_ref()
            .filter(|a| a.link.state == "complete")
            .and_then(|a| code(&a.text))
            .or_else(|| {
                d.prior
                    .as_ref()
                    .and_then(|_| code(d.fields.quote.read(cx).value()))
            });
        Ok(Self {
            original,
            editor,
            preview: None,
            suggestion,
            origin: d.step,
            file: page.query.relative.clone(),
            request: PatchRequest {
                project,
                root: page.query.root.clone(),
                path,
                sha256: page.proof.sha256.clone(),
                edit: Replacement {
                    lines,
                    text: String::new(),
                },
            },
        })
    }
    pub(super) fn spoken(&self) -> String {
        if let Some(p) = &self.preview {
            format!(
                "Patch for {}. Git check passed. {} additions and {} removals. {}",
                self.file, p.added, p.removed, p.diff
            )
        } else {
            format!(
                "Edit a copy of {}. No checkout writes. Original text. {}",
                self.file, self.original
            )
        }
    }
}
impl Desk {
    // Editing or discarding the checked change invalidates its old attachment.
    // Leave a newer, independently selected file alone.
    fn detach_change(&mut self, cx: &mut Context<Desktop>) {
        if self.proposal.take().is_some() {
            self.file = None;
            self.proof = None;
            put(&self.fields.lines, "", cx);
        }
    }
    pub(super) fn patch_action(
        &mut self,
        p: PatchAction,
        project: i64,
        window: &mut Window,
        cx: &mut Context<Desktop>,
    ) -> Result<Option<Operation>, &'static str> {
        use PatchAction::*;
        if p == Open {
            if self.scratch.is_none() {
                self.scratch = Some(Scratch::prepare(self, project, cx)?);
            }
            self.change(Step::Patch);
            if let Some(s) = &self.scratch
                && s.preview.is_none()
            {
                focus(&s.editor, window, cx);
            }
            return Ok(None);
        }
        if self.step != Step::Patch {
            return Ok(None);
        }
        let s = self
            .scratch
            .as_mut()
            .ok_or("Open a source file to start a patch.")?;
        match p {
            Discard => {
                let origin = s.origin;
                self.detach_change(cx);
                self.scratch = None;
                self.change(origin);
            }
            Back if s.preview.is_none() => {
                let origin = s.origin;
                self.change(origin);
            }
            Back | Edit | Suggestion | Reset => {
                if p == Suggestion {
                    let code = s.suggestion.as_deref().ok_or(
                        "Choose an answer with one complete code block or paste the replacement.",
                    )?;
                    replace(&s.editor, code, cx);
                }
                if p == Reset {
                    replace(&s.editor, &s.original, cx);
                }
                s.preview = None;
                focus(&s.editor, window, cx);
                self.detach_change(cx);
                self.change(Step::Patch);
            }
            Check if s.preview.is_none() => {
                s.request.edit.text = s.editor.read(cx).value().into();
                return Ok(Some(Operation::PreviewPatch {
                    request: Box::new(s.request.clone()),
                }));
            }
            Save | Copy => {
                let checked = s
                    .preview
                    .as_ref()
                    .ok_or("Check the patch before exporting.")?;
                return Ok(Some(Operation::ExportPatch {
                    request: Box::new(s.request.clone()),
                    ticket: checked.ticket.clone(),
                    destination: if p == Copy {
                        PatchExport::Clipboard
                    } else {
                        PatchExport::Downloads
                    },
                }));
            }
            Attach => {
                let checked = s
                    .preview
                    .as_ref()
                    .ok_or("Check the patch before sharing any lines.")?;
                self.file = Some(s.request.path.clone());
                self.proof = Some(SourceProof {
                    sha256: s.request.sha256.clone(),
                    change: Some(ChangeProof {
                        root: s.request.root.clone(),
                        sha256: checked.hunk_sha256.clone(),
                    }),
                });
                self.proposal = Some(s.request.edit.clone());
                put(&self.fields.lines, &format!("1-{}", checked.lines), cx);
                self.passages = None;
                self.prior = None;
                self.records = Records::new(cx);
                put(&self.fields.quote, "", cx);
                self.also.clear();
                self.change(Step::Draft);
            }
            _ => {}
        }
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_one_complete_code_block_is_offered() {
        let reply = "An option.\n```rust\n\tlet β = 3;\n```\nNo test run.";
        assert_eq!(code(reply).as_deref(), Some("\tlet β = 3;\n"));
        assert!(code(&format!("{reply}\n{reply}")).is_none());
        assert!(code(&reply.replace("rust", "diff")).is_none());
        assert!(code(&reply.replace("rust", "run ./tool")).is_none());
        assert!(code("```py\nincomplete").is_none());
        assert!(code("plain text").is_none());
    }
}
