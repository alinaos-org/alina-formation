//! Project browsing stays in the current desktop session. Changing the folder,
//! paging through a diff or reading a file never changes the task on its own.
use super::*;
use std::path::Path;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum FileAction {
    Open,
    Pick,
    Back,
    Close,
    Focus,
    Search,
    Refresh,
    Changes,
    Parent,
    Select(usize),
    Find,
    Move(bool),
    Diff,
    Line(usize),
    Use,
    Forget,
}
use FileAction::*;

pub(super) struct Browser {
    pub root: Entity<Editor>,
    pub filter: Entity<Editor>,
    pub find: Entity<Editor>,
    pub lines: Entity<Editor>,
    pub listing: Option<Listing>,
    pub page: Option<SourcePage>,
    anchor: Option<usize>,
}

pub(super) fn range(text: &str) -> Result<[usize; 2], &'static str> {
    let (first, last) = text.split_once('-').unwrap_or((text, text));
    let parse = |s: &str| s.trim().parse::<usize>().ok().filter(|n| *n > 0);
    match (parse(first), parse(last)) {
        (Some(a), Some(b)) if a <= b => Ok([a, b]),
        _ => Err("Choose an inclusive line range, such as 4-12."),
    }
}
fn numbered([a, b]: [usize; 2]) -> String {
    if a == b {
        a.to_string()
    } else {
        format!("{a}-{b}")
    }
}
impl Browser {
    pub(super) fn new(cx: &mut Context<Desktop>) -> Self {
        Self {
            root: input(
                "Project folder",
                "Absolute path to a project folder",
                1,
                4096,
                cx,
            ),
            filter: input("Filter file names", "Filter names…", 1, 96, cx),
            find: input("Find in file or diff", "Text to find…", 1, 96, cx),
            lines: input("Line range to attach", "e.g. 4-12", 1, 24, cx),
            listing: None,
            page: None,
            anchor: None,
        }
    }
    pub(super) fn set_list(&mut self, data: Listing, cx: &mut Context<Desktop>) {
        put(&self.root, &data.at.root, cx);
        put(&self.filter, &data.at.filter, cx);
        self.listing = Some(data);
        self.page = None;
        self.anchor = None;
    }
    pub(super) fn set_page(&mut self, data: SourcePage, cx: &mut Context<Desktop>) {
        put(&self.lines, &numbered(data.suggested), cx);
        put(&self.find, &data.query.find, cx);
        self.anchor = None;
        self.page = Some(data);
    }
    pub(super) fn spoken(&self) -> String {
        if let Some(page) = &self.page {
            format!(
                "{}. {}. Lines {} through {} of {}. {}",
                page.query.relative,
                if page.query.changes {
                    "Git diff against HEAD"
                } else {
                    "Current file"
                },
                page.query.first,
                page.last,
                page.total,
                page.text
            )
        } else if let Some(l) = &self.listing {
            format!(
                "Project folder. {} results. {}. Control plus a number opens a result.",
                l.total,
                l.entries
                    .iter()
                    .take(9)
                    .enumerate()
                    .map(|(i, e)| format!("{} {}", i + 1, e.relative))
                    .collect::<Vec<_>>()
                    .join(". ")
            )
        } else {
            "Project files. Choose a local folder, then press Control Enter. No files are shared."
                .into()
        }
    }
}

impl Desk {
    pub(super) fn file_action(
        &mut self,
        b: FileAction,
        project: i64,
        window: &mut Window,
        cx: &mut Context<Desktop>,
    ) -> Result<Option<Operation>, &'static str> {
        if self.step != Step::Files && b != Open {
            return Ok(None);
        }
        let f = &mut self.browser;
        let list = |location| Ok(Some(Operation::Browse { project, location }));
        let read = |query| Ok(Some(Operation::ReadFile { project, query }));
        let location = || {
            f.listing
                .as_ref()
                .map(|l| l.at.clone())
                .ok_or("Open a project folder first.")
        };
        match b {
            Open => {
                self.change(Step::Files);
                if self.browser.page.is_some() {
                    focus(&self.browser.lines, window, cx)
                } else if self.browser.listing.is_none() {
                    focus(&self.browser.root, window, cx)
                }
            }
            Close => self.change(Step::Draft),
            Forget => {
                self.browser = Browser::new(cx);
                self.file = None;
                self.proof = None;
                self.proposal = None;
                self.scratch = None;
                put(&self.fields.lines, "", cx);
                self.change(Step::Files);
                focus(&self.browser.root, window, cx)
            }
            Pick => {
                self.epoch += 1;
                let epoch = self.epoch;
                let picker = cx.prompt_for_paths(gpui::PathPromptOptions {
                    files: false,
                    directories: true,
                    multiple: false,
                    prompt: Some("Use project folder".into()),
                });
                cx.spawn(async move|view,cx|{
                    let result=picker.await;
                    let _=view.update(cx,|this,cx|{
                        let l=&mut this.local;
                        if l.busy() || !l.dev.active || l.dev.step!=Step::Files || l.dev.epoch!=epoch{return;}
                        match result{
                            Ok(Ok(Some(paths))) if paths.len()==1 && paths[0].to_str().is_some()=>{
                                let f=&mut l.dev.browser;
                                put(&f.root,paths[0].to_str().unwrap_or_default(),cx);
                                put(&f.filter,"",cx);
                                f.listing=None;
                                f.page=None;
                                l.notice=Some("Selected a local folder. Choose Open folder to list its contents.".into());
                            }
                            Ok(Ok(None))=>{}
                            _=>l.notice=Some("Type the full project path to open this folder.".into())
                        }
                        cx.notify();
                    });
                }).detach();
            }
            Back => {
                if f.page.take().is_some() {
                    self.change(Step::Files)
                } else {
                    self.change(Step::Draft);
                }
            }
            Focus => focus(
                if f.page.is_some() { &f.lines } else { &f.root },
                window,
                cx,
            ),
            Search => focus(
                if f.page.is_some() { &f.find } else { &f.filter },
                window,
                cx,
            ),
            Select(i) => {
                let Some(l) = &f.listing else {
                    return Err("Open a project folder first.");
                };
                let Some(e) = l.entries.get(i) else {
                    return Err("Choose a file from the current list.");
                };
                if value(&f.root, cx) != l.at.root {
                    return Err("Open the changed folder before choosing a file.");
                }
                if e.directory {
                    return list(Location {
                        root: l.at.root.clone(),
                        relative: e.relative.clone(),
                        ..Default::default()
                    });
                }
                return read(FileQuery {
                    root: l.at.root.clone(),
                    relative: e.relative.clone(),
                    changes: l.at.changes && e.status.as_deref() != Some("??"),
                    first: 1,
                    find: String::new(),
                });
            }
            Changes | Refresh if f.page.is_none() => {
                let path = value(&f.root, cx);
                if path.is_empty() {
                    return Err("Choose a folder or enter its absolute path.");
                }
                let mut at = f
                    .listing
                    .as_ref()
                    .filter(|l| l.at.root == path)
                    .map(|l| l.at.clone())
                    .unwrap_or_else(|| Location {
                        root: path,
                        ..Default::default()
                    });
                if b == Changes {
                    at.changes = !at.changes;
                    at.relative.clear();
                }
                at.filter = value(&f.filter, cx);
                at.offset = 0;
                return list(at);
            }
            Parent => {
                let mut at = location()?;
                at.relative = Path::new(&at.relative)
                    .parent()
                    .and_then(|p| p.to_str())
                    .unwrap_or_default()
                    .to_owned();
                at.filter.clear();
                at.offset = 0;
                at.changes = false;
                return list(at);
            }
            Move(next) if f.page.is_none() => {
                let mut at = location()?;
                at.offset = if next {
                    at.offset.saturating_add(40)
                } else {
                    at.offset.saturating_sub(40)
                };
                return list(at);
            }
            Diff | Move(_) | Find | Refresh | Changes => {
                let Some(page) = &f.page else {
                    return Err("Choose a file first.");
                };
                let mut q = page.query.clone();
                q.find.clear();
                match b {
                    Diff | Changes => {
                        q.changes = !q.changes;
                        q.first = 1;
                    }
                    Move(true) => q.first = (page.last + 1).min(page.total),
                    Move(false) => q.first = q.first.saturating_sub(48).max(1),
                    Find => {
                        q.find = value(&f.find, cx);
                        if q.find.is_empty() {
                            q.first = range(&value(&f.lines, cx))?[0];
                        } else {
                            q.first = if q.find == page.query.find && q.first < page.total {
                                q.first + 1
                            } else {
                                1
                            };
                        }
                    }
                    _ => {}
                }
                return read(q);
            }
            Line(n) => {
                let Some(p) = &f.page else {
                    return Err("Choose a file first.");
                };
                if !(p.query.first..=p.last).contains(&n) {
                    return Err("Choose a line from this page.");
                }
                let selection = if let Some(a) = f.anchor.take() {
                    [a.min(n), a.max(n)]
                } else {
                    f.anchor = Some(n);
                    [n, n]
                };
                put(&f.lines, &numbered(selection), cx);
            }
            Use => {
                let p = f
                    .page
                    .as_ref()
                    .ok_or("Choose a file and a line range first.")?;
                let lines = range(&value(&f.lines, cx))?;
                if lines[1] > p.total {
                    return Err("Choose lines within this file or diff.");
                }
                self.file = Some(
                    Path::new(&p.query.root)
                        .join(&p.query.relative)
                        .to_str()
                        .ok_or("Choose a UTF-8 path.")?
                        .to_owned(),
                );
                self.proof = Some(p.proof.clone());
                self.proposal = None;
                put(&self.fields.lines, &numbered(lines), cx);
                self.change(Step::Draft);
            }
        }
        Ok(None)
    }
}
