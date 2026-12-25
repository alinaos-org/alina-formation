//! External apps are destinations for a user-reviewed brief. They cannot enter
//! the inference scheduler or obtain a thread, project, credential or receipt.
mod artwork;
mod mac;
use super::*;
use std::process::{Command as Process, Stdio};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Destination {
    Muse,
    Duet,
    Dots,
    Bot,
    Gemini,
    Other,
    Build,
    Code,
}
use Destination::*;

const PEOPLE: [Destination; 6] = [Muse, Duet, Dots, Bot, Gemini, Other];
const EDITOR: &str = "/run/current-system/sw/bin/grok-build";
const BOT_APP: &str = "/run/current-system/sw/bin/grok-bot";
const CLI: &str = "/run/current-system/sw/bin/grok";
const MAC_GUIDE: &str = "https://docs.grok.com/build/agents-window/cloud-agent/macos";
const PRICING: &str = "https://docs.grok.com/build/agents-window/models-and-pricing";

struct Product {
    name: &'static str,
    provider: &'static str,
    summary: &'static str,
    example: &'static str,
    link: Option<(&'static str, &'static str)>,
    color: u32,
}

impl Destination {
    fn build(self) -> bool {
        matches!(self, Build | Code)
    }
    fn native(self) -> Option<&'static str> {
        match self {
            Build | Code => Some(EDITOR),
            Bot => Some(BOT_APP),
            _ => None,
        }
    }
    fn product(self) -> Product {
        match self {
            Muse => Product {
                name: "Meta Muse",
                provider: "Meta",
                color: 0x94bcff,
                summary: "Plan personal tasks and reminders. Check which accounts Muse can access before sharing a request.",
                example: "Suggest a weekend itinerary with three options within walking distance. Leave reservations to me.",
                link: Some(("Visit Muse", "https://muse.ai/")),
            },
            Duet => Product {
                name: "Claude Duet",
                provider: "Anthropic",
                color: 0xf1b493,
                summary: "Prepare a daily brief or draft a follow-up. Duet can use connected apps and your Claude memory.",
                example: "Turn my meeting notes into a follow-up draft. Flag decisions that still need my input.",
                link: Some(("Duet overview", "https://claude.com/product/claude-duet")),
            },
            Dots => Product {
                name: "ChatGPT Dots",
                provider: "OpenAI",
                color: MINT,
                summary: "Work toward an ongoing goal. Confirm the workspace and the dot’s permissions before sharing details.",
                example: "Outline a weekly progress report with milestones, open risks and questions for my review.",
                link: Some(("Open Dots", "https://chatgpt.com/dots")),
            },
            Bot => Product {
                name: "Grok Bot",
                provider: "Grok",
                color: 0xd6dce6,
                summary: "Organize recurring work. Bots can share a cloud computer. Check its files, logins and connected accounts.",
                example: "Draft a checklist for our next launch review. Call out items that require human approval.",
                link: Some(("Grok Bot overview", "https://grok.com/product/bot")),
            },
            Gemini => Product {
                name: "Gemini agent",
                provider: "Google",
                color: 0xbba8fe,
                summary: "Plan across Google apps. The ongoing agent chat can retain earlier context. Check the account and connected apps.",
                example: "List the points I should cover in my weekly planning session. Leave my calendar unchanged.",
                link: Some(("Open Gemini", "https://gemini.google.com/")),
            },
            Other => Product {
                name: "Other assistant",
                provider: "Manual",
                color: 0xc3cad3,
                summary: "Prepare a brief for another assistant. Check its account, permissions and billing independently.",
                example: "Compare the two options I supply and list missing information before recommending one.",
                link: None,
            },
            Code => Product {
                name: "Grok Build",
                provider: "Coding tool",
                color: MINT,
                summary: "Review a code sample with Grok Build. Verify the model and included usage before moving any text into the editor.",
                example: "Review this queue for duplicate dispatch after a crash. Suggest the smallest useful regression test.",
                link: Some(("Grok Build overview", "https://grok.com/product/build")),
            },
            Build => Product {
                name: "Grok Build",
                provider: "Coding tool",
                color: MINT,
                summary: "Prepare an iPhone build for a macOS Cloud Agent. Verify plan coverage, selected model and credit fallback in Grok before starting.",
                example: "Prototype an offline SwiftUI checklist. Add, complete and delete tasks. Verify changes survive relaunch.",
                link: Some(("macOS guide", MAC_GUIDE)),
            },
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Command {
    Pick(Destination),
    Lab(mac::Control),
    Example,
    Clear,
    Review,
    Edit,
    Copy,
    Product,
    Pricing,
    PinXcode(bool),
    CopyConfig,
    PrepareApp,
    OpenApp,
}

enum Step {
    Draft,
    Review(String),
    Launch,
}

pub(super) struct Desk {
    pub(super) back: Page,
    pub(super) scroll: gpui::ScrollHandle,
    pub(super) directory: FocusHandle,
    detail: FocusHandle,
    selected: Destination,
    drafts: [Entity<Editor>; PEOPLE.len() + 2],
    step: Step,
    pin: bool,
    lab: mac::Lab,
}

fn config(pin: bool) -> &'static str {
    if pin {
        r#"{ "platform": "macos", "macos": { "xcode": "26.6" } }"#
    } else {
        r#"{ "platform": "macos" }"#
    }
}

fn brief(destination: Destination, text: &str, pin: bool) -> Option<String> {
    let goal = text.trim();
    if goal.is_empty() {
        return None;
    }
    let limits = "Use included subscription allowance only. Stop if coverage is unclear. No paid APIs, credits, overages, purchases or subscription changes.";
    let instructions = if destination == Build {
        let xcode = if pin {
            "Xcode 26.6"
        } else {
            "the environment’s default Xcode"
        };
        format!(
            "Use an approved macOS Cloud Agent with {xcode} and the iPhone Simulator. Start from scratch without a repository. Use synthetic test data. Do not connect accounts, use signing keys, push code, distribute a build or publish.\n\nReturn the Xcode version, simulator device and OS, build and test commands, pass or failure details, a screenshot and remaining risks. Separate simulator results from physical device testing."
        )
    } else if destination == Code {
        "Review only the text I provide. Cite relevant lines, explain the risks, and propose tests. Do not inspect other files, run commands, modify a repository or start a cloud agent.".to_owned()
    } else {
        "Return a draft, the evidence you used and any unresolved questions. Ask before accessing other accounts or taking action. Do not send messages, change records, make bookings or schedule future work.".to_owned()
    };
    Some(format!(
        "{} · {}\n\n{}\n\n{}",
        destination.product().name,
        goal,
        limits,
        instructions
    ))
}

impl Desk {
    pub(super) fn new(cx: &mut Context<Desktop>) -> Self {
        let drafts = std::array::from_fn(|_| {
            let editor = cx.new(|cx| {
                let mut e = Editor::new("Describe the outcome you want…", 4, 3000, cx);
                e.entry(4, "Task for this destination");
                e
            });
            cx.observe(&editor, |_, _, cx| cx.notify()).detach();
            editor
        });
        Self {
            back: Page::Workspace,
            scroll: Default::default(),
            directory: cx.focus_handle().tab_stop(true),
            detail: cx.focus_handle().tab_stop(true),
            drafts,
            selected: if std::env::args().any(|a| a == "--grok-build") {
                Build
            } else {
                Muse
            },
            step: Step::Draft,
            pin: false,
            lab: mac::Lab::new(cx),
        }
    }
    pub(super) fn in_lab(&self) -> bool {
        self.lab.open
    }
    pub(super) fn leave_lab(&mut self, cx: &mut Context<Desktop>) {
        self.lab.leave(cx);
    }
    pub(super) fn enter(&mut self, from: Page) {
        self.back = from;
        self.step = Step::Draft;
        self.scroll.set_offset(Default::default());
    }
    fn editor(&self) -> &Entity<Editor> {
        &self.drafts[self.selected as usize]
    }
    pub(super) fn escape(&self) -> Action {
        if self.lab.open && matches!(self.step, Step::Draft) {
            return self.lab.escape();
        }
        match self.step {
            Step::Draft => Action::Go(self.back),
            _ => Action::Assistant(Command::Edit),
        }
    }
    pub(super) fn page_key(
        &self,
        key: &str,
        window: &mut Window,
        cx: &mut Context<Desktop>,
    ) -> bool {
        if key == "f6" {
            if self.detail.is_focused(window) {
                self.directory.focus(window, cx);
            } else {
                self.detail.focus(window, cx);
            }
            self.scroll.set_offset(Default::default());
            return true;
        }
        let writing = self.editor().read(cx).focus.is_focused(window)
            || (self.lab.open && self.lab.writing(window, cx));
        let mut off = self.scroll.offset();
        let amount = (self.scroll.bounds().size.height - px(52.)).max(px(32.));
        let bottom = -self.scroll.max_offset().y;
        off.y = match key {
            "pageup" => off.y + amount,
            "pagedown" => off.y - amount,
            "home" if !writing => px(0.),
            "end" if !writing => bottom,
            _ => return false,
        }
        .clamp(bottom, px(0.));
        self.scroll.set_offset(off);
        true
    }
}

#[cfg(unix)]
fn installed(path: &str) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(path).is_ok_and(|f| f.is_file() && f.permissions().mode() & 0o111 != 0)
}

#[cfg(not(unix))]
fn installed(_: &str) -> bool {
    false
}

// A fixed desktop launcher with no user-provided argv, working tree, environment
// overrides, auth tokens or stdin. This never invokes the cloud submission CLI.
fn desktop_command(target: Destination) -> Option<Process> {
    let mut command = Process::new(target.native()?);
    if target.build() {
        command.args(["--new-window", "--disable-extensions"]);
    }
    command
        .current_dir("/")
        .env_clear()
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    for key in [
        "HOME",
        "USER",
        "LOGNAME",
        "PATH",
        "LANG",
        "XDG_RUNTIME_DIR",
        "XDG_CONFIG_HOME",
        "XDG_DATA_DIRS",
        "XDG_DATA_HOME",
        "XDG_CACHE_HOME",
        "XDG_STATE_HOME",
        "XDG_CURRENT_DESKTOP",
        "XDG_SESSION_TYPE",
        "DBUS_SESSION_BUS_ADDRESS",
        "WAYLAND_DISPLAY",
        "DISPLAY",
        "XAUTHORITY",
        "NIXOS_OZONE_WL",
    ] {
        if let Some(value) = std::env::var_os(key) {
            command.env(key, value);
        }
    }
    // Desktop launchers may be started with just the Wayland socket. Both
    // native clients otherwise try to open an X display on a Wayland seat.
    if std::env::var_os("XDG_SESSION_TYPE").is_none_or(|s| s.is_empty())
        && std::env::var_os("WAYLAND_DISPLAY").is_some_and(|s| !s.is_empty())
    {
        command.env("XDG_SESSION_TYPE", "wayland");
    }
    Some(command)
}

impl Desktop {
    pub(super) fn assistant_action(
        &mut self,
        op: Command,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use Command::*;
        if let Lab(control) = op {
            self.mac_action(control, window, cx);
            return;
        }
        if self.assistants.in_lab()
            && !matches!(op, PrepareApp | OpenApp | Edit | Pricing | Product)
        {
            return;
        }
        let a = &mut self.assistants;
        let which = a.selected;
        let drafting = matches!(a.step, Step::Draft);
        match op {
            Pick(dest) => {
                a.selected = dest;
                a.step = Step::Draft;
            }
            Example if drafting && a.editor().read(cx).value().is_empty() => {
                a.editor()
                    .update(cx, |e, cx| e.set(which.product().example, cx));
                a.editor().read(cx).focus.clone().focus(window, cx);
                return;
            }
            Clear if drafting => {
                a.editor().update(cx, |e, cx| e.set("", cx));
                a.editor().read(cx).focus.clone().focus(window, cx);
                return;
            }
            PinXcode(pin) if drafting && which == Build => {
                a.pin = pin;
                return;
            }
            Review if drafting => {
                let Some(text) = brief(which, a.editor().read(cx).value(), a.pin) else {
                    a.editor().read(cx).focus.clone().focus(window, cx);
                    return;
                };
                a.step = Step::Review(text);
            }
            Edit => a.step = Step::Draft,
            Copy => {
                if let Step::Review(text) = &a.step {
                    cx.write_to_clipboard(ClipboardItem::new_string(text.clone()));
                    self.status("Reviewed brief copied. Nothing sent.", cx);
                }
                return;
            }
            CopyConfig if which == Build && drafting => {
                cx.write_to_clipboard(ClipboardItem::new_string(config(a.pin).to_owned()));
                self.status("Copied environment settings. No files changed.", cx);
                return;
            }
            Product if drafting => {
                if let Some((_, url)) = which.product().link {
                    cx.open_url(url);
                }
                return;
            }
            Pricing if which.build() && drafting => {
                cx.open_url(PRICING);
                return;
            }
            PrepareApp if drafting && which.native().is_some_and(installed) => {
                a.step = Step::Launch
            }
            OpenApp if matches!(a.step, Step::Launch) => {
                a.step = Step::Draft;
                let Some(mut cmd) = desktop_command(which) else {
                    return;
                };
                let message = match cmd.spawn() {
                    Ok(mut child) => {
                        std::thread::spawn(move || {
                            let _ = child.wait();
                        });
                        format!(
                            "Asked {} to open. No task or project attached.",
                            which.product().name
                        )
                    }
                    Err(_) => "Could not open the app. Your brief is still here.".to_owned(),
                };
                self.status(message, cx);
                return;
            }
            _ => return,
        }
        a.scroll.set_offset(Default::default());
        a.detail.focus(window, cx);
    }
}

impl Desktop {
    pub(super) fn assistant_page(&self, window: &Window, cx: &Context<Self>) -> Div {
        use Command::*;
        let a = &self.assistants;
        if a.in_lab() && matches!(a.step, Step::Draft) {
            return self.mac_page(window, cx);
        }
        let selected = a.selected;
        let data = selected.product();
        let available = window.viewport_size().width
            - if self.show_sidebar(window) {
                px(232.)
            } else {
                px(0.)
            };
        let wide = available >= px(850.);
        let action = Action::Assistant;
        let button = |id: &str, title: &str, active: bool, cmd: Command| {
            self.button(cx, id, title, active, action(cmd))
        };
        let mut list = col()
            .gap_2()
            .when(wide, |d| d.w(px(232.)).flex_shrink_0())
            .child(
                label("PERSONAL ASSISTANTS", 11., MUTED)
                    .font_weight(FontWeight::SEMIBOLD)
                    .px_1(),
            );
        let mut people = if wide {
            col().gap_1()
        } else {
            row().flex_wrap()
        };
        for dest in PEOPLE.into_iter().chain([Build]) {
            let p = dest.product();
            let current = selected == dest || (dest == Build && selected == Code);
            let has_draft = !a.drafts[dest as usize].read(cx).value().is_empty()
                || (dest == Build && !a.drafts[Code as usize].read(cx).value().is_empty());
            let item = self
                .button_on(
                    cx,
                    row()
                        .id(format!("pick-{dest:?}"))
                        .child(artwork::icon(dest, 28.)),
                    p.name,
                    current,
                    action(Pick(dest)),
                )
                .aria_label(format!(
                    "{} · {}{}{}",
                    p.name,
                    p.provider,
                    if current { ", selected" } else { "" },
                    if has_draft { ", has draft" } else { "" }
                ))
                .h(px(45.))
                .py_2()
                .when(wide, |b| b.w_full())
                .when(!current, |b| b.bg(rgb(PANEL)))
                .child(spacer())
                .when(has_draft, |b| b.child(label("Draft", 11., MINT)))
                .when(wide && !has_draft, |b| {
                    b.child(label(if current { "●" } else { "○" }, 13., p.color))
                });
            if dest == Build {
                list = list
                    .child(people)
                    .child(
                        label("CODING TOOL", 11., MUTED)
                            .font_weight(FontWeight::SEMIBOLD)
                            .px_1()
                            .mt_3(),
                    )
                    .child(item.aria_label(if current {
                        "Grok Build, iPhone development, selected"
                    } else {
                        "Grok Build, iPhone development"
                    }));
                break;
            }
            people = people.child(item);
        }
        let scope = if selected.build() {
            "Request a new editor window with installed extensions disabled. No project, files or prompt will be attached."
        } else {
            "Open Grok Bot with its own account and saved context. No message, project or link will be supplied."
        };
        let launch_warning = "The app may connect to its services. Check billing and existing activity before using it.";
        let copy_warning =
            "Only the text in this box will go to your clipboard. Other apps may read it.";
        let limits = "Paste manually only after checking the destination, plan and permissions. These instructions cannot enforce limits in another app.";
        let spoken = match &a.step {
            Step::Draft => format!(
                "{}. {} {}Press Control Enter to review. F6 returns to the directory.",
                data.name,
                data.summary,
                if selected.build() {
                    "Plan unverified. Cloud launch blocked. "
                } else {
                    "Manual handoff. "
                }
            ),
            Step::Review(text) => format!("Review brief. {copy_warning} {text} {limits}"),
            Step::Launch => format!("Open {}? {scope} {launch_warning}", data.name),
        };
        let mut detail = card()
            .p_5()
            .min_w_0()
            .gap_3()
            .when(wide, |c| c.flex_1())
            .when(!wide, |c| c.w_full())
            .child(
                row()
                    .flex_wrap()
                    .child(artwork::icon(selected, 34.))
                    .child(
                        heading(data.name, 22.)
                            .id(&a.detail)
                            .track_focus(&a.detail)
                            .role(Role::Group)
                            .aria_label(spoken)
                            .aria_keyshortcuts("F6")
                            .focus_visible(|d| d.bg(rgb(GREEN))),
                    )
                    .child(tag(data.provider, data.color))
                    .child(spacer())
                    .child(tag(
                        if selected == Build {
                            "macOS beta"
                        } else if selected == Code {
                            "Review only"
                        } else {
                            "Manual handoff"
                        },
                        MUTED,
                    )),
            );
        match &a.step {
            Step::Review(text) => {
                detail = detail
                    .child(heading("Review brief", 18.))
                    .child(label(copy_warning, 13., MUTED))
                    .child(
                        col()
                            .p_4()
                            .bg(rgb(BG))
                            .rounded_md()
                            .child(label(text, 14., INK).min_w_0().w_full()),
                    )
                    .child(
                        row()
                            .flex_wrap()
                            .child(button("brief-edit", "Edit brief", false, Edit))
                            .child(spacer())
                            .child(self.primary(cx, "brief-copy", "Copy brief", action(Copy))),
                    )
                    .child(label(limits, 13., 0xffc488));
            }
            Step::Launch => {
                detail = detail
                    .child(heading(format!("Open {}?", data.name), 18.))
                    .child(label(scope, 14., INK))
                    .child(label(launch_warning, 13., 0xffc488))
                    .child(
                        row()
                            .flex_wrap()
                            .child(button("app-cancel", "Cancel", false, Edit))
                            .child(spacer())
                            .child(self.primary(
                                cx,
                                "app-start",
                                if selected.build() {
                                    "Open new window"
                                } else {
                                    "Open app"
                                },
                                action(OpenApp),
                            )),
                    );
            }
            Step::Draft => {
                if selected.build() {
                    detail = detail.child(
                        row()
                            .flex_wrap()
                            .child(button(
                                "build-mobile",
                                "iPhone Simulator",
                                selected == Build,
                                Pick(Build),
                            ))
                            .child(button(
                                "build-code",
                                "Code review",
                                selected == Code,
                                Pick(Code),
                            ))
                            .child(
                                button("open-mac", "Mac lab", false, Lab(mac::Control::Enter))
                                    .aria_label(
                                        "Mac lab. Manage a Grok Build cloud trial for Pocket Check",
                                    ),
                            ),
                    );
                }
                detail = detail.child(label(data.summary, 14., INK));
                if selected.build() {
                    let availability = match (installed(EDITOR), installed(CLI)) {
                        (true, true) => "Editor and CLI found",
                        (true, false) => "Editor found",
                        (false, true) => "CLI found",
                        (false, false) => "No system launcher found",
                    };
                    detail = detail.child(
                        row()
                            .flex_wrap()
                            .child(tag(availability, MUTED))
                            .child(tag("Plan unverified", 0xffc488))
                            .child(tag("Cloud launch blocked", 0xffc488)),
                    );
                }
                if selected == Build {
                    detail = detail
                        .child(label(
                            "Start from scratch. No repository, signing or publish step.",
                            13.,
                            MUTED,
                        ))
                        .child(
                            row()
                                .flex_wrap()
                                .child(label("Xcode", 13., MUTED))
                                .child(
                                    button("default-xcode", "Default", !a.pin, PinXcode(false))
                                        .aria_label(if a.pin {
                                            "Default Xcode"
                                        } else {
                                            "Default Xcode, selected"
                                        }),
                                )
                                .child(
                                    button("fixed-xcode", "26.6", a.pin, PinXcode(true))
                                        .aria_label(if a.pin {
                                            "Xcode 26.6, selected"
                                        } else {
                                            "Xcode 26.6"
                                        }),
                                ),
                        );
                }
                let empty = a.editor().read(cx).value().trim().is_empty();
                let blank = a.editor().read(cx).value().is_empty();
                detail = detail
                    .child(separator())
                    .child(
                        row()
                            .flex_wrap()
                            .child(heading("Your task", 15.))
                            .child(spacer())
                            .when(blank, |r| {
                                r.child(button("assistant-example", "Use example", false, Example))
                            })
                            .when(!blank, |r| {
                                r.child(button("assistant-clear", "Clear draft", false, Clear))
                            }),
                    )
                    .child(views::field(a.editor(), window, cx))
                    .child(
                        row()
                            .flex_wrap()
                            .child(label(
                                "Included usage only  ·  No automatic send",
                                13.,
                                MUTED,
                            ))
                            .child(spacer())
                            .when(!empty, |r| {
                                r.child(
                                    self.primary(
                                        cx,
                                        "brief-review",
                                        "Review brief",
                                        action(Review),
                                    )
                                    .aria_keyshortcuts("Control+Enter"),
                                )
                            })
                            .when(empty, |r| r.child(tag("Enter a task to review", MUTED))),
                    );
                if selected == Build {
                    detail = detail
                        .child(separator())
                        .child(label(
                            "Optional environment settings for an approved repository",
                            13.,
                            MUTED,
                        ))
                        .child(
                            row()
                                .flex_wrap()
                                .child(
                                    label(config(a.pin), 13., INK)
                                        .min_w_0()
                                        .when(available < px(620.), |line| line.w_full()),
                                )
                                .child(spacer())
                                .child(
                                    button("copy-settings", "Copy JSON", false, CopyConfig)
                                        .aria_label(format!(
                                            "Copy environment JSON. {}",
                                            config(a.pin)
                                        )),
                                ),
                        );
                }
                if let Some((title, _)) = data.link {
                    let mut links = row().flex_wrap().child(
                        button("open-destination", &format!("{title}  ↗"), false, Product)
                            .aria_label(format!("{title} in browser without task text")),
                    );
                    if selected.build() {
                        links =
                            links.child(button("grok-pricing", "Plan guide  ↗", false, Pricing));
                    }
                    if selected.native().is_some_and(installed) {
                        links = links.child(spacer()).child(button(
                            "open-native",
                            &format!("Open {}…", data.name),
                            true,
                            PrepareApp,
                        ));
                    }
                    detail = detail.child(separator()).child(links);
                }
            }
        }
        let section = if wide {
            row().items_start().gap_5()
        } else {
            col().gap_5()
        };
        col().w_full().max_w(px(1080.)).gap_4().pt_2()
            .child(heading("Prepare a handoff",26.).id(&a.directory)
                .track_focus(&a.directory).role(Role::Group)
                .aria_keyshortcuts("F6")
                .aria_label("Assistants. Prepare a handoff. Drafts stay in this window. Tab to choose a destination. F6 moves to the current task.")
                .focus_visible(|d| d.bg(rgb(GREEN))))
            .child(label("Drafts stay in this window. Nothing from your chats or projects is added. Check access and paid extras in each app.",14.,MUTED))
            .child(section.child(list).child(detail))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn one_explicit_draft_per_destination_and_no_parameterized_urls() {
        for (i, d) in PEOPLE.into_iter().chain([Build, Code]).enumerate() {
            assert_eq!(i, d as usize);
            let p = d.product();
            if let Some((_, url)) = p.link {
                assert!(url.starts_with("https://") && !url.contains(['?', '#']));
            }
            assert!(brief(d, "    ", true).is_none());
            let s = brief(d, "My explicit task", false).unwrap();
            assert!(s.contains("My explicit task") && s.contains("No paid APIs"));
            assert!(!s.contains(p.example));
            assert_eq!(s.contains("iPhone Simulator"), d == Build);
        }
    }
    #[test]
    fn settings_are_data_only_and_match_the_brief() {
        for pin in [true, false] {
            let v: serde_json::Value = serde_json::from_str(config(pin)).unwrap();
            assert_eq!(v["platform"], "macos");
            assert_eq!(v["macos"]["xcode"].as_str(), pin.then_some("26.6"));
            assert_eq!(v.as_object().unwrap().len(), 1 + pin as usize);
            let s = brief(Build, "Use an empty app", pin).unwrap();
            assert_eq!(s.contains("26.6"), pin);
            assert!(s.contains("without a repository"));
        }
    }
    #[test]
    fn editor_has_fixed_argv_and_no_project_or_cloud_command() {
        assert!(desktop_command(Muse).is_none());
        assert!(desktop_command(Duet).is_none());
        assert!(desktop_command(Dots).is_none());
        let bot = desktop_command(Bot).unwrap();
        assert_eq!(bot.get_program(), BOT_APP);
        assert_eq!(bot.get_args().count(), 0);
        let cmd = desktop_command(Build).unwrap();
        assert_eq!(cmd.get_program(), EDITOR);
        assert_eq!(cmd.get_current_dir(), Some(std::path::Path::new("/")));
        assert_eq!(
            cmd.get_args().collect::<Vec<_>>(),
            ["--new-window", "--disable-extensions"]
        );
        assert!(
            cmd.get_envs()
                .all(|(key, _)| !key.to_string_lossy().contains("API_KEY"))
        );
    }
}
