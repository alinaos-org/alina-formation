//! The owner's direct API accounts. Each is off until the owner names a
//! private key file and a monthly ceiling here or through the same headless
//! request. This window never reads a key.
use super::{view::*, *};

pub(super) struct Accounts {
    key_file: Entity<Editor>,
    monthly: Entity<Editor>,
    list: Vec<wb::Account>,
    priced: String,
    pub(super) open: bool,
    chosen: usize,
    /// The provider being saved, and whether it was being turned on.
    sent: Option<(wb::Provider, bool)>,
}

impl Accounts {
    pub(super) fn new(cx: &mut Context<Panel>) -> Self {
        let mut field = |hint, name| {
            let e = cx.new(|cx| {
                let mut e = Editor::new(hint, 1, 4096, cx);
                e.entry(1, name);
                e
            });
            cx.observe(&e, |_, _, cx| cx.notify()).detach();
            e
        };
        Self {
            key_file: field(
                "Full path of a private key file, or /path#NAME for one entry…",
                "Key file",
            ),
            monthly: field("Most to spend in a month, in USD…", "Monthly ceiling"),
            list: Vec::new(),
            priced: String::new(),
            open: false,
            chosen: 0,
            sent: None,
        }
    }

    fn chosen(&self) -> Option<&wb::Account> {
        self.list.get(self.chosen)
    }

    /// Whether the owner has this account on and nothing paused it.
    fn ready(&self, provider: wb::Provider) -> bool {
        self.list
            .iter()
            .any(|a| a.provider == provider && a.enabled && a.blocked.is_empty())
    }

    pub(super) fn on(&self) -> [bool; wb::Provider::ALL.len()] {
        wb::Provider::ALL.map(|p| self.ready(p))
    }

    /// What asking these advisors would cost, for the confirmation.
    pub(super) fn price(&self, asked: &[wb::Advisor]) -> String {
        wb::Provider::ALL
            .into_iter()
            .filter(|p| asked.iter().any(|a| a.client.metered() == Some(*p)))
            .filter_map(|p| self.list.iter().find(|a| a.provider == p))
            .map(|a| {
                format!(
                    " {} bills for each request. It has used ${} of its ${} ceiling this month.",
                    a.provider.name(),
                    a.spent,
                    a.monthly
                )
            })
            .collect()
    }
}

/// One account in a sentence.
fn standing(a: &wb::Account) -> String {
    let name = a.provider.name();
    let used = format!(
        "Used ${} of ${} this month in {} {}, with ${} held.",
        a.spent,
        a.monthly,
        a.requests,
        if a.requests == 1 {
            "request"
        } else {
            "requests"
        },
        a.held
    );
    if !a.blocked.is_empty() {
        format!("{name} is paused. {} {used}", a.blocked)
    } else if a.enabled {
        format!("{name} is on. {used}")
    } else {
        format!("{name} is off. {used}")
    }
}

impl Panel {
    fn fill_account(&mut self, cx: &mut Context<Self>) {
        let Some((key, monthly)) = self
            .accounts
            .chosen()
            .map(|a| (a.key_file.clone(), a.monthly.clone()))
        else {
            return;
        };
        self.accounts.key_file.update(cx, |e, cx| e.set(&key, cx));
        self.accounts
            .monthly
            .update(cx, |e, cx| e.set(&monthly, cx));
    }

    /// Handle an account control. Anything else is ignored.
    pub(super) fn account(&mut self, tap: Tap, window: &mut Window, cx: &mut Context<Self>) {
        match tap {
            Tap::Accounts => {
                self.accounts.open = !self.accounts.open;
                if self.accounts.open {
                    self.setup.linking = false;
                    self.setup.grant = None;
                    self.fill_account(cx);
                    cx.on_next_frame(window, |this, window, cx| {
                        this.accounts
                            .key_file
                            .read(cx)
                            .focus
                            .clone()
                            .focus(window, cx);
                    });
                } else {
                    self.root.focus(window, cx);
                }
            }
            Tap::Account(i) if i < self.accounts.list.len() => {
                self.accounts.chosen = i;
                self.fill_account(cx);
            }
            Tap::AccountOn | Tap::AccountOff
                if self.accounts.open && self.accounts.sent.is_none() =>
            {
                let enabled = tap == Tap::AccountOn;
                let key_file = self.accounts.key_file.read(cx).value().trim().to_owned();
                let monthly = self.accounts.monthly.read(cx).value().trim().to_owned();
                let Some(a) = self.accounts.chosen().cloned() else {
                    return;
                };
                self.accounts.sent = Some((a.provider, enabled));
                // Turning off keeps what was saved, whatever is typed.
                self.ask(
                    wb::Action::SaveAccount {
                        provider: a.provider,
                        previous: a.revision,
                        enabled,
                        key_file: if enabled { key_file } else { a.key_file },
                        monthly: if enabled { monthly } else { a.monthly },
                    },
                    false,
                );
            }
            _ => {}
        }
    }

    pub(super) fn accounted(&mut self, accounts: Vec<wb::Account>, priced: String) {
        let before = self.accounts.on();
        self.accounts.list = accounts;
        self.accounts.priced = priced;
        self.setup.team.allow(self.accounts.on());
        self.plan.only(self.setup.team);
        if before != self.accounts.on() {
            self.unchosen();
        }
        if let Some((provider, enabled)) = self.accounts.sent.take() {
            self.accounts.open = !enabled;
            self.status = if enabled {
                format!(
                    "{} is on. Its models can be chosen to answer or review. Nothing is asked until you confirm.",
                    provider.name()
                )
            } else {
                format!("{} is off.", provider.name())
            };
        }
    }

    /// A refused save is corrected and sent again by the owner.
    pub(super) fn unaccounted(&mut self) {
        self.accounts.sent = None;
    }

    pub(super) fn accounts_card(&self, window: &Window, cx: &Context<Self>) -> Div {
        let mut body = card().p_4().gap_3().child(heading("API accounts", 17.));
        let Some(chosen) = self.accounts.chosen() else {
            return body.child(hint("Reading your accounts…"));
        };
        let mut picker = row().flex_wrap().gap_2();
        for (i, a) in self.accounts.list.iter().enumerate() {
            let now = a.provider == chosen.provider;
            picker = picker.child(
                button(
                    cx,
                    gpui::SharedString::from(format!("account-{i}")),
                    a.provider.name(),
                    Tap::Account(i),
                    now,
                )
                .aria_label(format!(
                    "{}{}",
                    a.provider.name(),
                    if now { ", selected" } else { "" }
                )),
            );
        }
        let line = standing(chosen);
        let about = format!(
            "These accounts cost money for each request, and a subscription never falls back to one. Give a private file that holds only the key. Formation reads it when it sends a request and never shows or copies it. Before sending, the most a request could cost is held against this ceiling and against the daily limits in the main window. Prices are from {}.",
            self.accounts.priced
        );
        let about = match chosen.provider.about() {
            "" => about,
            more => format!("{more} {about}"),
        };
        let models = match chosen.models.len() {
            0 => "Its models and their prices are read when it is first used.".into(),
            n if n > 12 => format!("{n} models, such as {}.", chosen.models[..12].join(", ")),
            _ => format!("Models: {}.", chosen.models.join(", ")),
        };
        body = body
            .child(picker)
            .child(spoken(
                div().child(label(
                    &line,
                    14.,
                    if chosen.blocked.is_empty() { INK } else { WARN },
                )),
                "account-standing",
                line.clone(),
            ))
            .child(spoken(
                div().child(hint(&about)),
                "account-about",
                about.clone(),
            ))
            .child(spoken(
                div().child(hint(&models)),
                "account-models",
                models.clone(),
            ))
            .child(views::field(&self.accounts.key_file, window, cx))
            .child(views::field(&self.accounts.monthly, window, cx));
        let mut controls = row().flex_wrap().gap_2().child(
            primary(
                cx,
                "account-on",
                format!(
                    "{} {}   Ctrl Shift B",
                    if chosen.enabled { "Save" } else { "Turn on" },
                    chosen.provider.name()
                ),
                Tap::AccountOn,
            )
            .aria_keyshortcuts("Control+Shift+B"),
        );
        if chosen.enabled {
            controls = controls.child(button(
                cx,
                "account-off",
                format!("Turn off {}", chosen.provider.name()),
                Tap::AccountOff,
                false,
            ));
        }
        body.child(controls)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_account_says_whether_it_can_spend_and_how_much_it_has() {
        let mut a = wb::Account {
            provider: wb::Provider::Openai,
            revision: 1,
            enabled: true,
            key_file: "/k".into(),
            monthly: "2.00".into(),
            spent: "0.01".into(),
            held: "0.00".into(),
            requests: 1,
            blocked: String::new(),
            models: vec![],
        };
        let used = "Used $0.01 of $2.00 this month in 1 request, with $0.00 held.";
        assert_eq!(standing(&a), format!("OpenAI API is on. {used}"));
        a.blocked = "It refused the key.".into();
        assert_eq!(
            standing(&a),
            format!("OpenAI API is paused. It refused the key. {used}")
        );
    }
}
