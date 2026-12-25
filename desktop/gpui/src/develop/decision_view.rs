//! Select a prior record within one project, with explicit omission of dissent.
use super::*;

impl Desktop {
    pub(super) fn dev_records(&self, window: &Window, cx: &Context<Self>) -> Div {
        let r = &self.local.dev.records;
        let page = r.page + 1;
        let pages = r.total.div_ceil(PER_PAGE).max(1);
        let mut list=col().gap_3()
            .child(row().flex_wrap().child(heading("Project decisions",23.)).child(spacer()).child(tag(format!("{} found",r.total),MINT)))
            .child(hint("Choose a record to inspect its conclusion and dissent. Opening a record keeps your current task intact."))
            .child(self.dev_input("Find a decision",&r.query,window,cx))
            .child(row().flex_wrap()
                .child(self.dev_btn(cx,"find-decisions","Search   Ctrl Enter",A::Record(R::Search)).aria_keyshortcuts("Control+Enter"))
                .child(small("Ctrl 1–9 to inspect")).child(spacer())
                .when(page>1,|b|b.child(self.dev_btn(cx,"previous-records","Previous",A::Record(R::Page(false))).aria_keyshortcuts("Control+ArrowLeft")))
                .when(pages>1 || page>1,|b|b.child(hint(format!("{page} / {pages}"))))
                .when((page as usize)<pages,|b|b.child(self.dev_btn(cx,"next-records","Next",A::Record(R::Page(true))).aria_keyshortcuts("Control+ArrowRight"))))
            .child(rule());
        if r.matches.is_empty() {
            list=list.child(card().p_4().child(hint(if value(&r.query,cx).is_empty(){
                "No decisions on this page. Save a conclusion with citations in a chat, then return to this project."
            }else{"No match. Search for a word from the title, conclusion or dissent."})));
        }
        for (i, info) in r.matches.iter().enumerate() {
            let selected = r
                .selected
                .as_ref()
                .is_some_and(|item| item.choice.key == info.key);
            let status = if info.has_dissent {
                "Dissent recorded"
            } else {
                "Conclusion only"
            };
            list = list.child(
                self.button(
                    cx,
                    format!("record-{}", info.key.thread),
                    "",
                    selected,
                    action(A::Record(R::Open(info.key))),
                )
                .aria_label(format!("Decision {}. {}. {}.", i + 1, info.title, status))
                .aria_keyshortcuts(format!("Control+{}", i + 1))
                .border_1()
                .border_color(rgb(EDGE))
                .py_3()
                .child(tag(format!("{:02}", i + 1), MINT))
                .child(heading(&info.title, 15.).flex_1().min_w_0().truncate())
                .child(label(
                    status,
                    13.,
                    if info.has_dissent { WARM } else { MUTED },
                ))
                .child(label("›", 17., MUTED)),
            );
        }
        list
    }

    pub(super) fn dev_record(&self, window: &Window, cx: &Context<Self>) -> Div {
        let r = &self.local.dev.records;
        let Some(s) = &r.opened else {
            return col();
        };
        let mut body=col().gap_4()
            .child(row().flex_wrap().child(heading("Use a saved decision",23.)).child(spacer()).child(tag("Local selection",MINT)))
            .child(card().gap_2().p_4()
                .child(heading(&s.info.title,17.))
                .child(hint(format!("Revision {}   ·   {}   ·   Title and citations stay here",s.info.key.revision,
                    if s.citations==1 {"1 citation".to_owned()}else{format!("{} citations",s.citations)})))
                .when(s.cites_unverified,|c|c.child(label("Cites an unverified reply. The message will flag this.",14.,WARM))))
            .child(label("Keep one continuous passage per field. Clear a field to leave it out. You can review the full message before sharing.",14.,INK))
            .child(self.dev_input("Conclusion   ·   Ctrl 1",&r.conclusion,window,cx));
        if s.info.has_dissent {
            body = body.child(self.dev_input("Dissent   ·   Ctrl 2", &r.dissent, window, cx));
        } else {
            body = body.child(hint("This record has no dissent."));
        }
        match r.choice(cx) {
            Ok(selection) => {
                let n = selection.choice.conclusion.len() + selection.choice.dissent.len();
                body = body.child(hint(format!(
                    "Selected {n} bytes. The complete handoff must fit in 6,144 bytes."
                )));
                if let Some(msg) = selection.warning {
                    body = body.child(label(msg, 14., WARM));
                }
                if r.selected.is_some() {
                    body = body.child(label(
                        "Attaching replaces the previous decision on this brief.",
                        14.,
                        WARM,
                    ));
                }
            }
            Err(reason) => body = body.child(label(reason, 14., WARM)),
        }
        body
    }

    pub(super) fn dev_record_footer(&self, cx: &Context<Self>) -> Div {
        let back = self.dev_btn(cx, "record-brief", "Back to brief", A::Brief);
        if self.local.dev.step == Step::Records {
            return row().child(back);
        }
        row()
            .flex_wrap()
            .child(back)
            .child(self.dev_btn(cx, "record-list", "Project decisions", A::Record(R::Search)))
            .child(
                self.dev_btn(cx, "record-reset", "Restore text", A::Record(R::Reset))
                    .aria_keyshortcuts("Control+R"),
            )
            .child(spacer())
            .child(
                self.primary(
                    cx,
                    "attach-record",
                    "Attach to brief   Ctrl Enter",
                    action(A::Record(R::Attach)),
                )
                .aria_keyshortcuts("Control+Enter"),
            )
    }
}
