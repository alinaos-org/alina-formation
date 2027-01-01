//! Letting Formation choose a model for each request: the routes it may take,
//! whom it would ask now and why, and requests the owner gives to one model.
//! The worker makes every choice. This page only sends the owner's bounds.
use super::{view::*, *};

/// Subscription clients first. An API account costs money for each request.
const ROUTES: [wb::Client; 7] = [
    wb::Client::Claude,
    wb::Client::Codex,
    wb::Client::Gemini,
    wb::Client::Grok,
    wb::Client::AnthropicApi,
    wb::Client::OpenaiApi,
    wb::Client::Ollama,
];

#[derive(Default)]
pub(super) struct Choosing {
    bounds: wb::Choosing,
    /// What the shown answer was asked about.
    asked: Option<(i64, wb::Policy)>,
    offers: Vec<wb::Offer>,
    choices: Vec<wb::Choice>,
}

fn doing(request: &str) -> &str {
    match request {
        "evidence" => "Finding the files",
        "criteria" => "Acceptance criteria",
        "change" => "The change",
        "review" => "The review",
        "split" => "Splitting the goal",
        "survey" => "Finding work",
        other => other,
    }
}

/// Who may answer, named so that it reads after "from" and shows what costs
/// money. A route covers each of its own models.
fn places(all: &[wb::Advisor]) -> String {
    let whole = |a: &wb::Advisor| {
        all.iter()
            .any(|b| b.client == a.client && b.model.is_empty())
    };
    all.iter()
        .filter(|a| a.model.is_empty() || !whole(a))
        .map(|a| match a.client.metered() {
            Some(_) => format!("{} (costs money)", a.label()),
            None => a.place(),
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// Who would get the project's text, once each.
pub(super) fn clients(all: &[wb::Advisor]) -> String {
    let mut names: Vec<&str> = Vec::new();
    for a in all {
        let name = match a.client {
            wb::Client::Auto => "signed-in subscriptions",
            wb::Client::Ollama => "Ollama on this computer",
            other => other.name(),
        };
        if !names.contains(&name) {
            names.push(name);
        }
    }
    names.join(" and ")
}

/// The advisor as the subject of a clause.
pub(super) fn who(policy: &wb::Policy, asked: &wb::Advisor) -> String {
    if asked.client == wb::Client::Auto {
        format!(
            "whoever Formation chooses from {}",
            places(&policy.reach(asked))
        )
    } else {
        asked.label()
    }
}

/// The same at the start of a sentence.
pub(super) fn whom(policy: &wb::Policy, asked: &wb::Advisor) -> String {
    who(policy, asked).replacen("whoever", "Whoever", 1)
}

impl Choosing {
    /// Every model that can be asked now, as its own route listed it.
    fn models(&self) -> Vec<wb::Advisor> {
        ROUTES
            .iter()
            .filter_map(|c| self.offers.iter().find(|o| o.client == *c && o.ready))
            .flat_map(|o| {
                o.models.iter().map(|m| wb::Advisor {
                    client: o.client,
                    model: m.clone(),
                })
            })
            .collect()
    }

    fn fixed(&self, request: &str) -> Option<&wb::Advisor> {
        self.bounds
            .fixed
            .iter()
            .find(|f| f.request == request)
            .map(|f| &f.advisor)
    }

    fn set(&mut self, request: &str, advisor: Option<wb::Advisor>) {
        self.bounds.fixed.retain(|f| f.request != request);
        if let Some(advisor) = advisor {
            self.bounds.fixed.push(wb::Fixed {
                request: request.into(),
                advisor,
            });
        }
    }

    fn preferred(&self, request: &str) -> Option<&str> {
        let mut all = self.bounds.prefer.iter();
        all.find(|p| p.request == request).map(|p| p.model.as_str())
    }

    /// Prefer a model for one request, or stop preferring one. It may be a
    /// model that nobody offers yet.
    fn prefer(&mut self, request: &str, model: &str) -> String {
        let had = self.preferred(request).is_some();
        self.bounds.prefer.retain(|p| p.request != request);
        if had {
            return format!("{}: no model is preferred.", doing(request));
        }
        let wish = wb::Preferred {
            request: request.into(),
            model: model.into(),
        };
        let bounds = wb::Choosing {
            prefer: vec![wish.clone()],
            ..wb::Choosing::default()
        };
        let policy = wb::Policy {
            choosing: bounds,
            ..wb::Policy::default()
        };
        if wb::validate_policy(&policy).is_err() {
            return "Type the name of a model first, such as grok-5.".into();
        }
        self.set(request, None);
        self.bounds.prefer.push(wish);
        format!(
            "{}: {model} whenever an allowed route offers it. Until then Formation chooses.",
            doing(request)
        )
    }

    /// Give this request to the model that would be asked now, or to the next
    /// one when it already has a fixed model.
    fn next(&mut self, request: &str) -> Option<String> {
        let all = self.models();
        let next = match self.fixed(request) {
            Some(now) => {
                let at = all.iter().position(|a| a == now).map_or(0, |i| i + 1);
                all.get(at % all.len().max(1))
            }
            None => self
                .choices
                .iter()
                .find(|c| c.request == request)
                .and_then(|c| c.advisor.as_ref())
                .or(all.first()),
        }?
        .clone();
        let label = next.label();
        let paid = next.client.metered().is_some();
        self.set(request, Some(next));
        Some(format!(
            "{}: always {label}. Nothing stands in for it.{}",
            doing(request),
            if paid {
                " It costs money for each request."
            } else {
                ""
            }
        ))
    }

    fn route(&mut self, client: wb::Client) -> String {
        if self.bounds.among.contains(&client) {
            self.bounds.among.retain(|c| *c != client);
        } else {
            self.bounds.among.push(client);
            let place = |c: &wb::Client| ROUTES.iter().position(|r| r == c);
            self.bounds.among.sort_by_key(place);
        }
        self.may()
    }

    /// The routes a choice may take, in a sentence.
    fn may(&self) -> String {
        let among = &self.bounds.among;
        if among.is_empty() {
            return "Formation may use any subscription client that is signed in. It never uses an API account.".into();
        }
        let names: Vec<&str> = among.iter().map(|c| c.name()).collect();
        let paid: Vec<&str> = among
            .iter()
            .filter(|c| c.metered().is_some())
            .map(|c| c.name())
            .collect();
        let mut say = format!("Formation may use only {}.", names.join(", "));
        if paid.len() == among.len() {
            say.push_str(" Every request costs money.");
        } else if !paid.is_empty() {
            say.push_str(&format!(
                " {} costs money, and is asked only when no included model will do.",
                paid.join(" and ")
            ));
        }
        say
    }
}

impl Panel {
    /// The requests a new run would leave to Formation.
    fn left(&self) -> Vec<&'static str> {
        let (answers, reviews) = self.setup.team.automatic();
        wb::REQUESTS
            .into_iter()
            .filter(|r| match *r {
                "review" => reviews,
                "split" => answers && self.plan.splits(),
                "survey" => answers && self.plan.finds(),
                _ => answers,
            })
            .collect()
    }

    fn bounded(&self, mut policy: wb::Policy) -> wb::Policy {
        let left = self.left();
        if !left.is_empty() {
            policy.choosing = self.choosing.bounds.clone();
            policy
                .choosing
                .fixed
                .retain(|f| left.contains(&f.request.as_str()));
            policy
                .choosing
                .prefer
                .retain(|p| left.contains(&p.request.as_str()));
        }
        policy
    }

    /// The policy a new run starts with.
    pub(super) fn policy(&self) -> wb::Policy {
        self.bounded(self.plan.policy())
    }

    /// The limits of one goal from a private session.
    pub(super) fn spoken_policy(&self) -> wb::Policy {
        self.bounded(self.plan.spoken())
    }

    /// Ask again whom Formation would choose, once the project or the bounds
    /// changed. The worker reads what it knows and contacts nobody.
    pub(super) fn rechoose(&mut self) {
        let wanted = match self.project {
            Some(project) if !self.left().is_empty() => Some((project, self.policy())),
            _ => None,
        };
        if wanted == self.choosing.asked {
            return;
        }
        if let Some((project, policy)) = &wanted {
            self.ask(
                wb::Action::Choices {
                    project: *project,
                    policy: policy.clone(),
                    refresh: false,
                },
                true,
            );
        }
        self.choosing.choices.clear();
        self.choosing.asked = wanted;
    }

    /// Something else changed what can be asked, such as an API account.
    pub(super) fn unchosen(&mut self) {
        self.choosing.asked = None;
        self.rechoose();
    }

    pub(super) fn chose(&mut self, project: i64, offers: Vec<wb::Offer>, choices: Vec<wb::Choice>) {
        if self.choosing.asked.as_ref().map(|(p, _)| *p) == Some(project) {
            self.choosing.offers = offers;
            self.choosing.choices = choices;
        }
    }

    /// Handle a control of an automatic choice. Anything else is ignored.
    pub(super) fn choose(&mut self, tap: Tap, cx: &Context<Self>) {
        match tap {
            Tap::Itself => {
                let on = self.setup.team.automatic() != (true, true);
                self.setup.team.choose_itself(on);
                self.consulting = false;
                self.status = if on {
                    format!(
                        "Formation chooses who answers and who reviews. {}",
                        self.choosing.may()
                    )
                } else {
                    self.team_line()
                };
            }
            Tap::AnyRoute => {
                self.choosing.bounds.among.clear();
                self.status = self.choosing.may();
            }
            Tap::Route(i) => {
                if let Some(client) = ROUTES.get(i) {
                    self.status = self.choosing.route(*client);
                }
            }
            Tap::Fix(i) => {
                if let Some(request) = wb::REQUESTS.get(i) {
                    self.status = self.choosing.next(request).unwrap_or_else(|| {
                        "No models are listed yet. Read the lists of models first.".into()
                    });
                }
            }
            Tap::Unfix(i) => {
                if let Some(request) = wb::REQUESTS.get(i) {
                    self.choosing.set(request, None);
                    self.status = format!("{}: Formation chooses.", doing(request));
                }
            }
            Tap::Prefer(i) => {
                if let Some(request) = wb::REQUESTS.get(i) {
                    let typed = self.setup.prefer.read(cx).value().trim().to_owned();
                    self.status = self.choosing.prefer(request, &typed);
                }
            }
            Tap::Offers => {
                if let Some((project, policy)) = self.choosing.asked.clone() {
                    self.status =
                        "Asking each allowed route for its models. No prompt is sent.".into();
                    self.ask(
                        wb::Action::Choices {
                            project,
                            policy,
                            refresh: true,
                        },
                        false,
                    );
                }
            }
            _ => {}
        }
    }

    /// The bounds of an automatic choice and what it comes to now.
    pub(super) fn choosing_card(&self, window: &Window, cx: &Context<Self>) -> Option<Div> {
        let left = self.left();
        if left.is_empty() {
            return None;
        }
        let c = &self.choosing;
        let on = self.accounts.on();
        let mut routes = row().flex_wrap().gap_2().child(
            button(
                cx,
                "route-any",
                "Signed-in subscriptions",
                Tap::AnyRoute,
                c.bounds.among.is_empty(),
            )
            .aria_label(format!(
                "Any signed-in subscription{}",
                if c.bounds.among.is_empty() {
                    ", selected"
                } else {
                    ""
                }
            )),
        );
        for (i, client) in ROUTES.iter().enumerate() {
            let named = c.bounds.among.contains(client);
            let paid = client.metered();
            // An account that is off can still be taken out again.
            let off = paid.is_some_and(|p| {
                !wb::Provider::ALL
                    .iter()
                    .zip(on)
                    .any(|(q, on)| *q == p && on)
            });
            if off && !named {
                continue;
            }
            let text = match paid {
                Some(_) => format!("{} · costs money", client.name()),
                None => client.name().into(),
            };
            routes = routes.child(
                button(
                    cx,
                    gpui::SharedString::from(format!("route-{i}")),
                    text,
                    Tap::Route(i),
                    named,
                )
                .aria_label(format!(
                    "May use {}{}{}{}",
                    client.name(),
                    if paid.is_some() { ", costs money" } else { "" },
                    if off { ", account off" } else { "" },
                    if named { ", selected" } else { "" }
                )),
            );
        }
        let may = c.may();
        let paid = c.bounds.among.iter().any(|c| c.metered().is_some());
        let mut body = card()
            .p_4()
            .gap_3()
            .child(heading("Formation chooses the model", 17.))
            .child(hint(
                "It takes the lightest model that fits each request and records why. Nothing is asked until you start.",
            ))
            .child(routes)
            .child(spoken(
                div().child(label(&may, 14., if paid { WARN } else { INK })),
                "choosing-may",
                may.clone(),
            ));
        body = body
            .child(hint(
                "A model you think is best at something can be preferred there. Type its name, then choose Prefer on a line. It may be one that is not offered yet.",
            ))
            .child(super::views::field(&self.setup.prefer, window, cx));
        for (i, request) in wb::REQUESTS.iter().enumerate() {
            if !left.contains(request) {
                continue;
            }
            let fixed = c.fixed(request);
            let found = c.choices.iter().find(|x| x.request == *request);
            let name = fixed.or(found.and_then(|x| x.advisor.as_ref()));
            let title = match name {
                Some(a) => a.label(),
                None if found.is_some() => "Nobody yet".into(),
                None => "Reading…".into(),
            };
            let why = found.map(|x| x.why.clone()).unwrap_or_default();
            let costs = name.is_some_and(|a| a.client.metered().is_some());
            let said = format!("{}. {title}. {why}", doing(request));
            let mut controls = row().gap_1().child(
                quiet(
                    cx,
                    gpui::SharedString::from(format!("fix-{i}")),
                    if fixed.is_some() {
                        "Next model"
                    } else {
                        "Always this one"
                    },
                    Tap::Fix(i),
                )
                .aria_label(format!(
                    "{}: {}",
                    doing(request),
                    if fixed.is_some() {
                        "next model"
                    } else {
                        "always this one"
                    }
                )),
            );
            if fixed.is_some() {
                controls = controls.child(
                    quiet(
                        cx,
                        gpui::SharedString::from(format!("unfix-{i}")),
                        "Let Formation choose",
                        Tap::Unfix(i),
                    )
                    .aria_label(format!("{}: let Formation choose", doing(request))),
                );
            }
            let wish = c.preferred(request);
            let text = match wish {
                Some(model) => format!("Stop preferring {model}"),
                None => "Prefer".into(),
            };
            controls = controls.child(
                quiet(
                    cx,
                    gpui::SharedString::from(format!("prefer-{i}")),
                    text,
                    Tap::Prefer(i),
                )
                .aria_label(match wish {
                    Some(model) => format!("{}: stop preferring {model}", doing(request)),
                    None => format!("{}: prefer the typed model", doing(request)),
                }),
            );
            body = body.child(separator()).child(
                row()
                    .flex_wrap()
                    .gap_3()
                    .child(
                        spoken(
                            col()
                                .flex_1()
                                .min_w(px(220.))
                                .child(
                                    row()
                                        .flex_wrap()
                                        .gap_2()
                                        .child(label(doing(request), 14., MUTED))
                                        .child(label(&title, 14., if costs { WARN } else { INK })),
                                )
                                .child(hint(&why)),
                            gpui::SharedString::from(format!("choice-{i}")),
                            said,
                        )
                        .role(Role::ListItem),
                    )
                    .child(controls),
            );
        }
        // A route that cannot be asked says why.
        for (i, o) in c.offers.iter().enumerate() {
            if !o.note.is_empty() && c.bounds.among.contains(&o.client) {
                let note = format!("{}: {}", o.client.name(), o.note);
                body = body.child(spoken(
                    div().child(label(&note, 13., WARN)),
                    gpui::SharedString::from(format!("offer-{i}")),
                    note,
                ));
            }
        }
        Some(
            body.child(
                row().child(
                    button(
                        cx,
                        "offers",
                        "Read the lists of models   Ctrl Shift I",
                        Tap::Offers,
                        false,
                    )
                    .aria_keyshortcuts("Control+Shift+I"),
                ),
            ),
        )
    }
}

/// Why Formation chose each model it asked, for the evidence of a run.
pub(super) fn reasons(bundle: &wb::Bundle) -> Option<Div> {
    let mut all = col().gap_1().child(heading("Models Formation chose", 17.));
    let mut any = false;
    for (i, e) in bundle.exchanges.iter().enumerate() {
        if e.chosen.is_empty() {
            continue;
        }
        any = true;
        let text = format!("{}. {}. {}", doing(&e.request), e.by, e.chosen);
        all = all.child(
            spoken(
                col().child(label(&text, 14., INK)),
                gpui::SharedString::from(format!("chosen-{i}")),
                text,
            )
            .role(Role::ListItem),
        );
    }
    any.then_some(all)
}
