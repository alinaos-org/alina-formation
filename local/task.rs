//! Small, local, deterministic hints. Keep the actual question off the route
//! request. A specific task chosen by the user always takes precedence.
use super::TaskKind;

#[rustfmt::skip]
const PROSE: &[&str] = &[
    "announcement", "email", "newsletter", "letter", "apology", "message", "memo", "proposal",
    "article", "report", "abstract", "invitation", "note", "reply", "essay", "bio", "speech",
    "story", "paragraph", "description", "captions", "headline", "changelog", "statement", "tone",
    "jargon", "transcript", "wording",
];

#[rustfmt::skip]
const PLAN: &[&str] = &[
    "agenda", "timetable", "itinerary", "milestones", "checklist", "rollout", "schedule",
    "roadmap", "deadlines", "plan",
];

#[rustfmt::skip]
const MATH: &[&str] = &[
    "probability", "percentile", "derivative", "integral", "recurrence", "quadratic", "equations",
    "trapezoid", "permutations", "fractions", "decimal", "median", "liters", "litres",
    "kilometers", "fahrenheit", "radians", "triangle", "cylinder", "ratio", "remainder",
    "quotient", "theorem",
];

#[rustfmt::skip]
const SOFTWARE: &[&str] = &[
    "rust", "python", "julia", "typescript", "javascript", "kotlin", "java", "postgres", "sqlite",
    "sql", "bash", "css", "html", "swift", "gpui", "yaml", "json", "regex", "endpoint",
    "compiler", "parser", "workflow", "script", "query", "database", "exception", "api",
    "iterator", "function", "array", "handler", "ci", "callbacks", "deadlock", "repository",
    "codebase", "component", "migration", "backend",
];

struct Words<'a>(&'a [&'a str]);

impl Words<'_> {
    fn any(&self, terms: &[&str]) -> bool {
        self.0.iter().any(|w| terms.contains(w))
    }

    fn pair(&self, a: &str, b: &str) -> bool {
        self.0.windows(2).any(|p| p == [a, b])
    }

    fn lead(&self, terms: &[&str]) -> bool {
        self.0.iter().take(4).any(|w| terms.contains(w))
    }

    fn classify(&self) -> TaskKind {
        use TaskKind::*;
        let has = |words: &[&str]| self.any(words);
        let first = |words: &[&str]| self.lead(words);
        let pair = |a, b| self.pair(a, b);

        // Favour the requested artifact over the subject of that artifact.
        let prose = has(PROSE)
            || pair("release", "notes")
            || pair("release", "note")
            || pair("press", "release")
            || pair("subject", "lines")
            || pair("plain", "language")
            || pair("passive", "voice")
            || pair("audio", "tour");
        if first(&[
            "compose",
            "rewrite",
            "rephrase",
            "draft",
            "translate",
            "edit",
            "summarize",
            "summarise",
            "proofread",
            "condense",
            "polish",
            "shorten",
            "paraphrase",
        ]) || (prose
            && has(&[
                "improve", "make", "prepare", "need", "write", "turn", "replace", "cut", "explain",
                "create", "remove", "reduce", "tighten", "give", "revise",
            ]))
        {
            return Writing;
        }
        let plan = has(PLAN) || pair("contingency", "plan") || pair("action", "plan");
        if first(&[
            "schedule",
            "organize",
            "organise",
            "prioritize",
            "prioritise",
            "arrange",
            "allocate",
            "plan",
            "sequence",
            "assign",
        ]) || (plan
            && first(&[
                "make", "create", "give", "propose", "draft", "prepare", "build", "help", "lay",
                "set", "design", "plan", "outline",
            ]))
            || pair("break", "down") && has(&["tasks", "phases", "weeks", "weekly"])
        {
            return Planning;
        }
        let math = has(MATH)
            || pair("standard", "error")
            || pair("confidence", "interval")
            || pair("weighted", "average");
        if first(&[
            "prove",
            "solve",
            "calculate",
            "compute",
            "derive",
            "multiply",
            "subtract",
            "divide",
        ]) || pair("how", "many")
            || pair("how", "long") && pair("per", "minute")
            || (math
                && !has(&["gear", "circuit", "motor", "engineering"])
                && first(&[
                    "find",
                    "convert",
                    "express",
                    "sort",
                    "what",
                    "determine",
                    "estimate",
                    "if",
                    "show",
                ]))
            || has(&["percent", "percentage"]) && has(&["of", "convert", "express"])
        {
            return Math;
        }
        let software = has(SOFTWARE)
            || pair("regular", "expression")
            || pair("command", "line")
            || pair("shell", "command")
            || pair("null", "pointer")
            || pair("memory", "leak")
            || pair("off", "by") && has(&["one", "1"])
            || pair("failing", "test")
            || pair("unit", "test")
            || pair("integration", "test")
            || pair("regression", "test")
            || has(&["code"])
                && has(&[
                    "this", "review", "write", "generate", "change", "run", "fix", "create",
                ]);
        if first(&["refactor", "implement", "debug", "compile", "patch", "port"])
            || has(&["panic", "segfault", "traceback"])
            || (software && has(&["return", "returns", "output", "emit"]))
            || (software
                && first(&[
                    "fix", "correct", "review", "modify", "build", "edit", "update", "add",
                    "extend", "generate", "make", "write", "create", "convert", "change", "turn",
                    "split",
                ]))
        {
            return Code;
        }
        if first(&[
            "investigate",
            "research",
            "verify",
            "cite",
            "search",
            "evaluate",
            "analyse",
            "analyze",
            "compare",
        ]) || pair("look", "up")
            || pair("fact", "check")
            || pair("what", "changed")
            || pair("cross", "check")
            || has(&[
                "studies",
                "sources",
                "benchmarks",
                "evidence",
                "datasets",
                "literature",
                "documentation",
                "journal",
                "bibliography",
                "citations",
                "cite",
                "surveys",
                "analysis",
                "experiments",
                "published",
            ])
            || (first(&["find", "identify", "search", "look"])
                && has(&[
                    "report",
                    "original",
                    "primary",
                    "claims",
                    "data",
                    "papers",
                    "measurements",
                    "documentation",
                    "dates",
                ]))
        {
            return Research;
        }
        if software
            && (!has(&["function"])
                || has(&[
                    "this", "return", "returns", "test", "call", "build", "run", "define", "write",
                    "create",
                ]))
        {
            return Code;
        }
        if has(&[
            "circuit",
            "wiring",
            "sensor",
            "sensors",
            "encoder",
            "motor",
            "voltage",
            "torque",
            "gearbox",
            "controller",
            "thermal",
            "mechanical",
            "structural",
            "load",
            "vibration",
            "fatigue",
            "signal",
            "sampling",
            "actuator",
            "amplifier",
            "power",
            "bearing",
            "engineering",
            "calibration",
            "oscillation",
            "prototype",
            "bandwidth",
            "adhesive",
            "accelerometer",
            "current",
            "shaft",
            "friction",
            "heat",
            "backlash",
            "tolerances",
        ]) && (has(&[
            "choose",
            "size",
            "check",
            "test",
            "measure",
            "inspect",
            "estimate",
            "review",
            "design",
            "select",
            "diagnose",
            "failure",
            "readings",
            "measurements",
            "validate",
            "reduce",
            "improve",
            "propose",
            "identify",
            "specify",
            "detect",
            "oscillates",
            "redesign",
            "control",
            "model",
            "analysis",
            "explain",
            "load",
            "noisier",
            "designs",
            "modes",
            "mechanism",
        ]) || has(&[
            "circuit",
            "shaft",
            "gearbox",
            "mechanical",
            "actuator",
            "backlash",
            "engineering",
        ])) {
            return Engineering;
        }
        if plan
            || (has(&["tasks", "shifts", "errands", "trip"])
                && has(&["group", "plan", "order", "divide", "sort", "balance"]))
        {
            return Planning;
        }
        General
    }
}

impl TaskKind {
    pub fn detect(question: &str) -> Self {
        let lower = question
            .chars()
            .take(4096)
            .collect::<String>()
            .to_ascii_lowercase();
        let words: Vec<_> = lower
            .split(|c: char| !c.is_alphanumeric())
            .filter(|s| !s.is_empty())
            .take(384)
            .collect();
        let w = Words(&words);
        if words.is_empty() {
            return Self::General;
        }
        if lower
            .chars()
            .all(|c| c.is_ascii_digit() || c.is_whitespace() || "+-*/×().?=".contains(c))
            && lower.chars().any(|c| c.is_ascii_digit())
            && lower.contains(['+', '-', '*', '/', '×'])
            || w.pair("what", "is")
                && lower.contains(['+', '-', '*', '/', '×'])
                && words.iter().filter(|n| n.parse::<i64>().is_ok()).count() >= 2
        {
            return Self::Math;
        }
        if w.pair("not", "sure")
            || w.pair("t", "know")
            || w.pair("t", "decided")
            || w.pair("t", "decide")
            || w.pair("as", "before")
            || w.pair("ask", "a") && w.any(&["questions", "clarifications"])
            || w.any(&["unclear", "undecided", "ambiguous", "clarify", "unsure"])
            || w.pair("thing", "i")
        {
            return Self::Mixed;
        }
        // A second independent directive can change the task. A subordinate
        // clause or a second action in the same domain should keep its label.
        for (i, &connector) in words.iter().enumerate() {
            if i < 2 || !matches!(connector, "and" | "then" | "also" | "next") {
                continue;
            }
            let rest = &words[i + 1..];
            if !rest.first().is_some_and(|s| {
                [
                    "implement",
                    "fix",
                    "write",
                    "draft",
                    "rewrite",
                    "create",
                    "generate",
                    "build",
                    "translate",
                    "find",
                    "prepare",
                    "plan",
                    "schedule",
                    "summarize",
                    "design",
                    "compare",
                    "calculate",
                    "research",
                    "compute",
                    "convert",
                    "investigate",
                    "produce",
                    "make",
                    "review",
                    "turn",
                    "compose",
                ]
                .contains(s)
            }) {
                continue;
            }
            let a = Words(&words[..i]).classify();
            let b = Words(rest).classify();
            if a != b && a != Self::General && b != Self::General {
                return Self::Mixed;
            }
        }
        w.classify()
    }
}
