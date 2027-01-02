//! Every command and option in one table. The parser, the help, the manual
//! page and the shell completions are all made from it, so they agree.
use crate::{
    wb,
    worker::{Fail, Res},
};

/// What a shell can offer for a word.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Words {
    Nothing,
    Files,
    Folders,
    Projects,
    Runs,
    Computers,
    These(&'static [&'static str]),
}

pub struct Opt {
    pub long: &'static str,
    pub short: Option<char>,
    /// The name of its value, for an option that takes one.
    pub value: &'static str,
    pub words: Words,
    pub help: &'static str,
}

pub struct Cmd {
    pub name: &'static str,
    /// Its plain words, as the usage line shows them.
    pub args: &'static str,
    pub words: Words,
    /// The most plain words it takes.
    pub most: usize,
    pub summary: &'static str,
    pub detail: &'static str,
    pub options: &'static [&'static [Opt]],
    pub examples: &'static [&'static str],
}

const fn flag(long: &'static str, short: Option<char>, help: &'static str) -> Opt {
    Opt {
        long,
        short,
        value: "",
        words: Words::Nothing,
        help,
    }
}

const fn value(
    long: &'static str,
    short: Option<char>,
    value: &'static str,
    words: Words,
    help: &'static str,
) -> Opt {
    Opt {
        long,
        short,
        value,
        words,
        help,
    }
}

const CLIENTS: Words = Words::These(&[
    "auto",
    "claude",
    "codex",
    "gemini",
    "grok",
    "anthropic-api",
    "openai-api",
    "xai-api",
    "google-api",
    "orcarouter",
    "abliteration",
    "explabs",
    "ollama",
    "agent:",
]);
const REVIEWERS: Words = Words::These(&[
    "none",
    "auto",
    "claude",
    "codex",
    "gemini",
    "grok",
    "anthropic-api",
    "openai-api",
    "xai-api",
    "google-api",
    "orcarouter",
    "abliteration",
    "explabs",
    "ollama",
]);
const ROUTES: Words = Words::These(&[
    "claude",
    "codex",
    "gemini",
    "grok",
    "anthropic-api",
    "openai-api",
    "xai-api",
    "google-api",
    "orcarouter",
    "abliteration",
    "explabs",
    "ollama",
    "agent:",
]);
const SHELLS: &[&str] = &["bash", "zsh", "fish"];
const ON: Words = Words::Nothing;

/// Options every command takes.
pub const GLOBAL: &[Opt] = &[
    flag(
        "json",
        None,
        "Write one JSON object on each line, and never ask a question",
    ),
    flag("yes", Some('y'), "Confirm what the command would ask about"),
    flag("help", Some('h'), "Show help for the command"),
];

const PROJECT: &[Opt] = &[value(
    "project",
    Some('p'),
    "NAME",
    Words::Projects,
    "The project, by name or number. Without it, the one this folder belongs to",
)];

const TEAM: &[Opt] = &[
    value(
        "answers",
        None,
        "CLIENT[:MODEL]",
        CLIENTS,
        "Who writes the change, or auto to let Formation pick for each request. Without it, a connected subscription, or else a model on this computer, never an API account",
    ),
    value(
        "reviews",
        None,
        "CLIENT[:MODEL]",
        REVIEWERS,
        "Who reviews it, always another model, or auto. 'none' leaves the review to you",
    ),
];

const LIMITS: &[Opt] = &[
    value(
        "requests",
        None,
        "N",
        ON,
        "The most model requests the run may make in total",
    ),
    value(
        "attempts",
        None,
        "N",
        ON,
        "Changes it may try for one goal, 1 to 8. The default is 3",
    ),
    value(
        "allow",
        None,
        "PATH",
        ON,
        "Only change this file or folder. Can be repeated",
    ),
    value(
        "deny",
        None,
        "PATH",
        ON,
        "Never change this file or folder. Can be repeated",
    ),
    value(
        "must",
        None,
        "CHECK",
        ON,
        "A check that must pass after every change. Can be repeated",
    ),
    value(
        "among",
        None,
        "CLIENT",
        ROUTES,
        "With auto, pick only from this client or account. Can be repeated. An API account is asked only when it is named here, and after the included ones",
    ),
    value(
        "prefer",
        None,
        "REQUEST=MODEL",
        ON,
        "With auto, take this model for evidence, criteria, change, review, split or survey once a route offers it, such as survey=grok-5. Can be repeated",
    ),
];

const QUEUE: &[Opt] = &[
    flag(
        "queue",
        Some('q'),
        "Add it to the queue instead of starting it now",
    ),
    value(
        "start",
        None,
        "TIME",
        ON,
        "Start it by itself at this time, such as 22:30, 'tomorrow 06:00' or '3d 06:00'",
    ),
];

const REMARK: Opt = value(
    "on",
    None,
    "PATH:LINE[-LINE]=TEXT",
    ON,
    "Comment on lines of the change, by their numbers in the new file. Put ~ before the number for removed lines. Can be repeated",
);

const FOLLOW: &[Opt] = &[flag(
    "follow",
    Some('f'),
    "Show each step as it happens, until there is nothing more to wait for",
)];

const AGAIN: &[Opt] = &[flag(
    "ask-again",
    None,
    "Go on although an earlier request was interrupted and may have been counted",
)];

pub const COMMANDS: &[Cmd] = &[
    Cmd {
        name: "setup",
        args: "[FOLDER]",
        words: Words::Folders,
        most: 1,
        summary: "Get ready for a first run, one step at a time",
        detail: "Checks this computer, connects a model, links the Git repository in FOLDER or in the current folder, and shows the checks Formation suggests for it. It asks before each step and skips what is already done, so it can be repeated.",
        options: &[],
        examples: &["formation setup ~/projects/calculator"],
    },
    Cmd {
        name: "connect",
        args: "[claude|codex|grok]",
        words: Words::These(&["claude", "codex", "grok"]),
        most: 1,
        summary: "Sign a subscription client in for Formation",
        detail: "Runs the client's own sign-in in a profile kept apart from your usual one. It prints an address that you can open on any device, so it works over SSH. Formation never sees the sign-in.",
        options: &[],
        examples: &["formation connect claude"],
    },
    Cmd {
        name: "account",
        args: "[PROVIDER]",
        words: Words::These(&[
            "anthropic",
            "openai",
            "xai",
            "google",
            "orcarouter",
            "abliteration",
            "explabs",
        ]),
        most: 1,
        summary: "Show API accounts, or turn one on or off",
        detail: "PROVIDER is anthropic, openai, xai, google, orcarouter, abliteration or explabs. An API account costs money for each request. Formation holds each request against your monthly ceiling before it sends it. The key stays in your own private file, and this command never reads it.",
        options: &[&[
            value(
                "key",
                None,
                "FILE",
                Words::Files,
                "A private file with the key, or FILE#NAME for one entry in it",
            ),
            value(
                "monthly",
                None,
                "USD",
                ON,
                "The most to spend in a calendar month",
            ),
            flag("off", None, "Turn the account off"),
        ]],
        examples: &["formation account anthropic --key ~/keys/anthropic --monthly 5"],
    },
    Cmd {
        name: "agent",
        args: "[add|test|sign-in|remove] [NAME]",
        words: Words::These(&["add", "test", "sign-in", "remove"]),
        most: 2,
        summary: "Show, add or remove other coding agents",
        detail: "An agent is any program that speaks the Agent Client Protocol, such as OpenCode, Kimi Code or Gemini CLI. Formation runs it in a sandbox with a private folder, a copy of the one project and the network. It answers only when you name it with agent:NAME or agent:NAME:MODEL. Its sign-in is its own, and Formation never reads it. Without NAME, lists the agents you added and those found here.",
        options: &[&[
            value(
                "program",
                None,
                "PATH",
                Words::Files,
                "Its program, when Formation does not find it",
            ),
            value(
                "arg",
                None,
                "ARG",
                ON,
                "What makes it speak the protocol, such as acp. Can be repeated",
            ),
            value(
                "sign-in",
                None,
                "ARG",
                ON,
                "What starts its own sign-in, when it does not say so itself. Can be repeated",
            ),
            value(
                "folder",
                None,
                "PATH",
                Words::Folders,
                "A folder it may also read, such as where it is installed. Can be repeated",
            ),
            value(
                "model",
                None,
                "MODEL",
                ON,
                "The model it uses when you name none",
            ),
            value(
                "pays",
                None,
                "HOW",
                Words::These(&["plan", "metered", "free"]),
                "Who pays: a plan, each request, or nobody. The default warns as if each request cost money",
            ),
            value(
                "daily",
                None,
                "N",
                ON,
                "Requests it may get in 24 hours, 1 to 500. The default is 40",
            ),
        ]],
        examples: &[
            "formation agent add opencode --pays plan",
            "formation agent sign-in opencode",
            "formation improve --answers agent:opencode \"Refuse a negative amount\"",
        ],
    },
    Cmd {
        name: "mcp",
        args: "",
        words: Words::Nothing,
        most: 0,
        summary: "Let another AI app control Formation",
        detail: "Speaks the Model Context Protocol on standard input and output, so an app starts it and nothing listens on the network. This command line is where you say what the app may do. It can only read unless you add --may, and it can never approve, raise a limit, grant a check, change an account or delete a run. An API account or an agent is asked only if you name it here.",
        options: &[
            &[
                value(
                    "may",
                    None,
                    "LEVEL",
                    Words::These(&["read", "work", "deliver"]),
                    "read, work to start and stop runs, or deliver to also add local branches. The default is read",
                ),
                value(
                    "project",
                    Some('p'),
                    "NAME",
                    Words::Projects,
                    "Only this project. Can be repeated. Without it, every linked one",
                ),
                value(
                    "daily",
                    None,
                    "N",
                    ON,
                    "Start nothing more once N runs were started in 24 hours, by anyone. The default is 10",
                ),
            ],
            TEAM,
            LIMITS,
        ],
        examples: &[
            "formation mcp",
            "formation mcp --may work --project shop --answers claude --reviews codex",
        ],
    },
    Cmd {
        name: "limits",
        args: "",
        words: Words::Nothing,
        most: 0,
        summary: "Show or set daily limits for subscription clients",
        detail: "Counts the requests Formation sent today and sets how many it may send in a day. N can be 'none'. A client that Formation paused after a warning stays paused until you let it go on.",
        options: &[&[
            value("claude", None, "N", ON, "Claude Code requests in a day"),
            value("codex", None, "N", ON, "Codex requests in a day"),
            value("gemini", None, "N", ON, "Gemini requests in a day"),
            value(
                "unpause",
                None,
                "CLIENT",
                Words::These(&["claude", "codex", "gemini"]),
                "Let a paused client go on. Check its usage page first",
            ),
        ]],
        examples: &["formation limits --claude 40"],
    },
    Cmd {
        name: "link",
        args: "[FOLDER]",
        words: Words::Folders,
        most: 1,
        summary: "Link a Git repository to a project",
        detail: "Without --project it creates a project named after the folder. Formation reads the repository and never changes its files.",
        options: &[PROJECT],
        examples: &["formation link ."],
    },
    Cmd {
        name: "repositories",
        args: "[FOLDER]",
        words: Words::Folders,
        most: 1,
        summary: "Let one goal work across several Git repositories",
        detail: "With FOLDER it adds that repository to the project, or changes what a goal may do with it. Without one it lists them and their submodules. In a private copy each repository has its own folder, and a finished change gets a branch in every repository it touches, or in none. Submodules are read and tested, and never changed.",
        options: &[
            PROJECT,
            &[
                value(
                    "name",
                    None,
                    "NAME",
                    ON,
                    "What its folder is called in private copies. Without it, its own name",
                ),
                flag("read-only", None, "Read and test it, and never change it"),
                value(
                    "closed",
                    None,
                    "PATH",
                    ON,
                    "A folder in it that no goal may change. Can be repeated",
                ),
                value(
                    "remove",
                    None,
                    "NAME",
                    ON,
                    "Take this one out of the project. The repository stays as it is",
                ),
            ],
        ],
        examples: &[
            "formation repositories ../web",
            "formation repositories ../docs --read-only",
            "formation repositories --remove web",
        ],
    },
    Cmd {
        name: "unlink",
        args: "",
        words: Words::Nothing,
        most: 0,
        summary: "Remove the link between a project and its repository",
        detail: "The repository stays as it is. Remove the project's runs first.",
        options: &[PROJECT],
        examples: &[],
    },
    Cmd {
        name: "checks",
        args: "",
        words: Words::Nothing,
        most: 0,
        summary: "Show or allow the checks that prove a change works",
        detail: "Without an option it shows what you allowed. The others propose checks, show each command and ask before they allow anything. Checks run in a sandbox with no network, under limits of time and memory.",
        options: &[
            PROJECT,
            &[
                flag(
                    "suggest",
                    Some('s'),
                    "Propose checks from the project's build files",
                ),
                flag(
                    "packages",
                    None,
                    "The same, and copy the outside packages they need from this computer into the Nix store, where every account on it can read them, or without Nix into Formation's own folder",
                ),
                flag(
                    "download",
                    None,
                    "The same, and download the packages this computer does not have from their public registry into Formation's own folder",
                ),
                flag(
                    "set-aside",
                    None,
                    "Try the allowed tests on the untouched code and propose the same checks without the tests that already fail",
                ),
                value(
                    "command",
                    Some('c'),
                    "COMMAND",
                    ON,
                    "Propose your own command as the check, with the packages Formation would use. It passes when it ends with 0",
                ),
                flag(
                    "pages",
                    None,
                    "Propose a check that opens the project's pages in a browser and compares pictures before and after a change. With --command, your command starts the project's server",
                ),
                value(
                    "page",
                    None,
                    "PATH",
                    ON,
                    "With --pages: open this page, such as /settings. Repeat it for each page",
                ),
                value(
                    "still",
                    None,
                    "PATH",
                    ON,
                    "The same, for a page no change may alter",
                ),
                value(
                    "size",
                    None,
                    "WIDTHxHEIGHT",
                    ON,
                    "With --pages: the size of the window. Repeat it for each size. Without it, 1280x800 and 390x844",
                ),
                value(
                    "port",
                    None,
                    "N",
                    ON,
                    "With --pages: the port the server answers on, when it does not use PORT",
                ),
                value(
                    "file",
                    None,
                    "FILE",
                    Words::Files,
                    "Read the checks from a runner file",
                ),
            ],
        ],
        examples: &[
            "formation checks --suggest",
            "formation checks --command \"make test\"",
            "formation checks --pages --page / --page /settings",
        ],
    },
    Cmd {
        name: "rules",
        args: "[FILE...]",
        words: Words::Files,
        most: wb::MAX_RULES,
        summary: "Show or settle the rules every run in a project follows",
        detail: "Rules files such as AGENTS.md say how work is done in a project. Formation sends the ones you approve with every request, in the exact words you read. A file that changes later waits for you again, and until then your approved words count. You can also close folders to every change and require checks that must always pass. Rules only narrow a run: none can allow a command, a check or a path. Without an option it shows how the rules stand. A project can propose its own in a file named formation.json, and nothing in it counts until you accept it. FILE is a path from the top of the project.",
        options: &[
            PROJECT,
            &[
                flag(
                    "approve",
                    Some('a'),
                    "Show the named files, or every one that is new or changed, and ask before they are followed",
                ),
                value(
                    "seen",
                    None,
                    "SHA256",
                    ON,
                    "With --approve and one file, approve it only while it still has the content with this digest, as --json shows it",
                ),
                flag("drop", None, "Stop following the named files"),
                value(
                    "close",
                    None,
                    "PATH",
                    ON,
                    "Close a folder or file to every change in this project. Can be repeated",
                ),
                value(
                    "open",
                    None,
                    "PATH",
                    ON,
                    "Open a closed folder or file again. Can be repeated",
                ),
                value(
                    "must",
                    None,
                    "CHECK",
                    ON,
                    "Require an allowed check to pass after every change. Can be repeated",
                ),
                value(
                    "not-must",
                    None,
                    "CHECK",
                    ON,
                    "Stop requiring a check. Can be repeated",
                ),
                flag(
                    "accept",
                    None,
                    "Take the rules files, closed folders and required checks that the project's formation.json proposes, after showing them",
                ),
                flag(
                    "export",
                    None,
                    "Write these rules and checks as the text of a formation.json that you can commit",
                ),
            ],
        ],
        examples: &[
            "formation rules --approve",
            "formation rules docs/STYLE.md --approve",
            "formation rules --close migrations --must unit-tests",
            "formation rules --export > formation.json",
        ],
    },
    Cmd {
        name: "chat",
        args: "[TEXT]",
        words: Words::Nothing,
        most: usize::MAX,
        summary: "Talk with an agent while it edits a private copy",
        detail: "Goes on with the project's newest conversation, or starts the first one. The agent reads and changes files in a private copy and runs the project's checks there. A message you send while it works reaches it between two of its steps. Without TEXT, a terminal becomes the conversation, and you can go on typing while it works. The number beside each of your messages is what --back takes. Your repository changes only with --deliver.",
        options: &[
            PROJECT,
            &[
                value(
                    "answers",
                    None,
                    "CLIENT[:MODEL]",
                    Words::These(&["claude", "codex"]),
                    "Who answers from now on. Without it, whoever did so far, or a connected subscription",
                ),
                flag("new", None, "Start another conversation"),
                value(
                    "in",
                    None,
                    "CHAT",
                    ON,
                    "The conversation, by the start of its name. Without it, the newest",
                ),
                REMARK,
                flag("list", None, "List the project's conversations"),
                flag("show", None, "Show the conversation and how it stands"),
                flag("diff", None, "Write the change as a patch"),
                value(
                    "since",
                    None,
                    "N",
                    ON,
                    "With --diff: only what followed message N",
                ),
                flag("stop", None, "Stop the agent and keep what it did"),
                value(
                    "back",
                    None,
                    "N",
                    ON,
                    "Go back to before your message N, with the files as they were then",
                ),
                flag(
                    "forward",
                    None,
                    "Take the last --back back, while nothing was said since",
                ),
                flag(
                    "check",
                    None,
                    "Run the project's checks on the files as they are",
                ),
                flag("deliver", None, "Put the change on a new branch"),
                value(
                    "branch",
                    Some('b'),
                    "NAME",
                    ON,
                    "With --deliver: the new branch. Without it, the name Formation suggests",
                ),
                flag(
                    "unchecked",
                    None,
                    "With --deliver: also when not every check has passed",
                ),
                flag("undo", None, "Take the branch back and keep the change"),
                flag(
                    "remove",
                    None,
                    "Remove the conversation and its private copy",
                ),
            ],
        ],
        examples: &[
            "formation chat \"Refuse a negative amount in transfer\"",
            "formation chat --on src/pay.py:40-42=\"Use the helper above\"",
            "formation chat --back 7",
        ],
    },
    Cmd {
        name: "improve",
        args: "GOAL...",
        words: Words::Nothing,
        most: usize::MAX,
        summary: "Make one improvement, test it and have it reviewed",
        detail: "Say in plain words what should be true afterwards. A GOAL of - is read from standard input. Formation shows who is asked and what is sent, and starts once you confirm. The work goes on if you press Ctrl+C or lose the connection.",
        options: &[
            PROJECT,
            TEAM,
            &[value(
                "issue",
                None,
                "N",
                ON,
                "Take the goal from open issue N of the project's repository on GitHub. Words you add come first",
            )],
            &[value(
                "split",
                None,
                "N",
                ON,
                "Split a larger goal into at most N parts, 1 to 8. You approve them first",
            )],
            &[value(
                "race",
                None,
                "CLIENT[:MODEL]",
                CLIENTS,
                "Give the goal to this model and the others you name, 2 to 4 in all. Repeat it, or put commas between them. Each works in its own copy, and the best change that passes is kept",
            )],
            &[value(
                "attach",
                None,
                "FILE",
                Words::Files,
                "Give this picture or text file with the goal, up to 8 files. Can be repeated. A PNG, JPEG or WebP picture loses its place and camera details first. The files go to every model that answers or reviews",
            )],
            LIMITS,
            QUEUE,
            &[value(
                "script",
                None,
                "FILE",
                Words::Files,
                "Take every reply from a recorded script and ask no model",
            )],
        ],
        examples: &[
            "formation improve \"Refuse a negative amount with a clear error\"",
            "formation improve --split 4 --queue - < goal.txt",
            "formation improve --race claude,codex \"Refuse a negative amount\"",
            "formation improve --attach wrong.png \"Line up the totals as in the picture\"",
            "formation improve --start 22:30 \"Cover the parser with tests\"",
            "formation improve --issue 12 \"Keep the old argument order\"",
        ],
    },
    Cmd {
        name: "revise",
        args: "WHAT TO CHANGE...",
        words: Words::Nothing,
        most: usize::MAX,
        summary: "Ask for changes to a finished result",
        detail: "Formation makes a new run that starts from the finished result, keeps what you asked for before and tests both. The earlier run and its branch stay as they are, and its limits hold unless you give others. Without --run it takes the latest verified change. WHAT TO CHANGE of - is read from standard input.",
        options: &[
            PROJECT,
            &[value(
                "run",
                Some('r'),
                "RUN",
                Words::Runs,
                "The finished run to change, by the first characters of its number",
            )],
            &[REMARK],
            TEAM,
            &[value(
                "race",
                None,
                "CLIENT[:MODEL]",
                CLIENTS,
                "Give the goal to this model and the others you name, 2 to 4 in all. Repeat it, or put commas between them. Each works in its own copy, and the best change that passes is kept",
            )],
            &[value(
                "attach",
                None,
                "FILE",
                Words::Files,
                "Give this picture or text file with the goal, up to 8 files. Can be repeated. A PNG, JPEG or WebP picture loses its place and camera details first. The files go to every model that answers or reviews",
            )],
            &[flag(
                "no-files",
                None,
                "Leave out the files that were given with the earlier goal",
            )],
            LIMITS,
            QUEUE,
            &[value(
                "script",
                None,
                "FILE",
                Words::Files,
                "Take every reply from a recorded script and ask no model",
            )],
        ],
        examples: &[
            "formation revise \"Name the wrong value in the error\"",
            "formation revise --run 3f2a \"Keep the old spelling too\"",
            "formation revise --on src/pay.py:40=\"Say which account\"",
        ],
    },
    Cmd {
        name: "ask",
        args: "[QUESTION...]",
        words: Words::Nothing,
        most: usize::MAX,
        summary: "Ask a question about a result",
        detail: "A model answers from what Formation recorded about the run: the change, the checks, the reviews and the steps. Nothing in the run changes, and the answer is an opinion that no result follows from. Without QUESTION it shows the earlier questions and answers. Without --run it takes the latest run that is not at work. It ends with exit code 3 when there is no answer or the evidence does not say. --daily lets your private voice and glasses sessions ask too.",
        options: &[
            PROJECT,
            &[
                value(
                    "run",
                    Some('r'),
                    "RUN",
                    Words::Runs,
                    "The run to ask about, by the first characters of its number",
                ),
                value(
                    "answers",
                    None,
                    "CLIENT[:MODEL]",
                    CLIENTS,
                    "Who answers. Without it, Formation picks a model that did not write the change where it can",
                ),
                flag(
                    "aloud",
                    None,
                    "Read the last answer aloud with the local voice, in the voice package",
                ),
                flag("stop", None, "Ask whoever is answering to stop"),
                value(
                    "daily",
                    None,
                    "N",
                    ON,
                    "Let private sessions ask this many questions a day in the project, or 0 for none",
                ),
            ],
        ],
        examples: &[
            "formation ask \"What was not tested?\"",
            "formation ask --run 3f2a --answers claude \"Why did the parser change?\"",
            "formation ask --daily 8 --project Calculator",
        ],
    },
    Cmd {
        name: "refresh",
        args: "[RUN]",
        words: Words::Runs,
        most: 1,
        summary: "Bring a finished result to your newest commit",
        detail: "When your project has moved on since a result was finished, Formation makes the same change again on the commit your checkout is at now, in a private copy, and runs its checks there. No model is asked, unless the change comes out different and its limits want a review. If both changed the same place, nothing is made, and --redo has a model do the goal again there. The earlier run stays as it is. Without RUN it takes the latest verified change that is not on a branch.",
        options: &[
            PROJECT,
            &[
                flag(
                    "all",
                    Some('a'),
                    "Bring along every finished result that is not on a branch",
                ),
                flag(
                    "redo",
                    None,
                    "Have a model do it again on the newest commit instead",
                ),
            ],
            TEAM,
            &[value(
                "script",
                None,
                "FILE",
                Words::Files,
                "With --redo, take every reply from a recorded script and ask no model",
            )],
        ],
        examples: &[
            "formation refresh",
            "formation refresh --all",
            "formation refresh 3f2a --redo",
        ],
    },
    Cmd {
        name: "shift",
        args: "[LOOK FOR...]",
        words: Words::Nothing,
        most: usize::MAX,
        summary: "Let Formation find the work and do it",
        detail: "Formation names what is most worth improving and does one improvement after another. It waits for you to approve its list unless you add --alone. Say what to look for, or leave that out.",
        options: &[
            PROJECT,
            TEAM,
            &[
                value(
                    "most",
                    None,
                    "N",
                    ON,
                    "Improvements it may try, 1 to 24. The default is 6",
                ),
                value(
                    "minutes",
                    None,
                    "N",
                    ON,
                    "Start nothing new after this long. 0 sets no time. The default is 120",
                ),
                flag(
                    "alone",
                    None,
                    "Start what it finds without asking. This needs a reviewer",
                ),
                value(
                    "every",
                    None,
                    "DAYS",
                    Words::These(&["day", "week"]),
                    "Repeat it: day, week or a number of days up to 30",
                ),
                value(
                    "at",
                    None,
                    "HH:MM",
                    ON,
                    "When it repeats, on this computer's clock. The default is 02:00",
                ),
            ],
            LIMITS,
            QUEUE,
        ],
        examples: &[
            "formation shift --most 4 \"Input that crashes the parser\"",
            "formation shift --alone --every day --at 01:30",
        ],
    },
    Cmd {
        name: "status",
        args: "[RUN]",
        words: Words::Runs,
        most: 1,
        summary: "Show what is going on, or follow one run",
        detail: "Without RUN it lists your projects, their latest runs and the queue. With --follow and no RUN it follows the latest run.",
        options: &[PROJECT, FOLLOW],
        examples: &["formation status --follow", "formation status 5f1c0a9e"],
    },
    Cmd {
        name: "show",
        args: "[RUN]",
        words: Words::Runs,
        most: 1,
        summary: "Read a result: checks, review, requests and the change",
        detail: "Without RUN it shows the latest run. With --patch it writes only the patch, exactly as kept when the output is a file or a pipe.",
        options: &[
            PROJECT,
            &[
                flag("patch", None, "Write only the change"),
                value(
                    "pictures",
                    None,
                    "FOLDER",
                    Words::Files,
                    "Save the pictures of the pages before and after the change in this folder",
                ),
                flag("journal", None, "Add every recorded step"),
                value("part", None, "N", ON, "Read part or improvement N instead"),
                value(
                    "model",
                    None,
                    "N",
                    ON,
                    "Read the change by model N in a race",
                ),
            ],
        ],
        examples: &[
            "formation show",
            "formation show 5f1c0a9e --patch | less",
            "formation show --part 2 --patch",
            "formation show --model 2 --patch",
        ],
    },
    Cmd {
        name: "parts",
        args: "[RUN]",
        words: Words::Runs,
        most: 1,
        summary: "Read, change and start proposed parts or improvements",
        detail: "Nothing in the list is written until you start it. Change the list with --set or --file, which name everything that is not finished yet, in order.",
        options: &[
            PROJECT,
            &[
                flag("start", None, "Start them as they stand"),
                value(
                    "set",
                    None,
                    "GOAL",
                    ON,
                    "Start this one instead. Repeat it for each part",
                ),
                value(
                    "file",
                    None,
                    "FILE",
                    Words::Files,
                    "Start the parts in FILE, one on each line. - reads standard input",
                ),
                flag(
                    "end",
                    None,
                    "Start no more and end with those that are done",
                ),
            ],
            TEAM,
            AGAIN,
        ],
        examples: &[
            "formation parts --start",
            "formation parts --set \"Add triple\" --set \"Add half\"",
        ],
    },
    Cmd {
        name: "resume",
        args: "[RUN]",
        words: Words::Runs,
        most: 1,
        summary: "Go on with a run that stopped or waits for a model",
        detail: "Continues from the last recorded step and asks for what is still needed, once you confirm. A request that was interrupted may have been counted, so going on after one needs --ask-again.",
        options: &[
            PROJECT,
            TEAM,
            &[value(
                "requests",
                None,
                "N",
                ON,
                "First raise the most requests the run may make in total to N",
            )],
            AGAIN,
        ],
        examples: &["formation resume"],
    },
    Cmd {
        name: "stop",
        args: "[RUN]",
        words: Words::Runs,
        most: 1,
        summary: "Stop a run, the queue or a trial of checks",
        detail: "Waits until Formation confirms that the work has ended. A request that already left may still be counted by its provider.",
        options: &[
            PROJECT,
            &[
                flag("queue", None, "Stop the queue and every run it started"),
                flag("checks", None, "Stop what 'checks --set-aside' is trying"),
                value(
                    "model",
                    None,
                    "N",
                    ON,
                    "Take model N out of a race, and let the others go on",
                ),
            ],
        ],
        examples: &["formation stop"],
    },
    Cmd {
        name: "leave-out",
        args: "[RUN] N...",
        words: Words::Runs,
        most: usize::MAX,
        summary: "Leave improvements out of a finished shift, by number",
        detail: "Formation puts the others together again and runs every check on them. It asks no model. If they do not pass, everything stays as it was. Leaving one out cannot be taken back.",
        options: &[PROJECT],
        examples: &["formation leave-out 2", "formation leave-out 5f1c0a9e 2 3"],
    },
    Cmd {
        name: "keep",
        args: "[RUN] N",
        words: Words::Runs,
        most: 2,
        summary: "Keep another model's change after a race, by number",
        detail: "Formation keeps the best change that passed and says why. This keeps another one that passed, until the result is on a branch, and you can change your mind again. While others still work, it ends their part in the race. It asks no model.",
        options: &[PROJECT],
        examples: &["formation keep 2", "formation keep 5f1c0a9e 1"],
    },
    Cmd {
        name: "deliver",
        args: "[RUN]",
        words: Words::Runs,
        most: 1,
        summary: "Put a verified change on a new branch",
        detail: "Your files, current branch and other branches stay as they are, and nothing is pushed. Without RUN it takes the latest verified change that is not on a branch.",
        options: &[
            PROJECT,
            &[value(
                "branch",
                Some('b'),
                "NAME",
                ON,
                "The new branch. Without it, the name Formation suggests",
            )],
        ],
        examples: &[
            "formation deliver",
            "formation deliver --branch fix/amounts",
        ],
    },
    Cmd {
        name: "pull-request",
        args: "[RUN]",
        words: Words::Runs,
        most: 1,
        summary: "Open a pull request on GitHub, follow it and answer it",
        detail: "Shows exactly what would be sent and asks before it sends anything. It uses GitHub's own command line, gh, and the account you signed in there. A run that has a pull request shows its checks and remarks instead, and ends with exit code 3 when a check failed. With --revise, a new run answers what people of the repository said since and the checks that failed. Sending that result moves the same pull request on. Nothing is ever merged for you. Without RUN it takes the latest verified change.",
        options: &[
            PROJECT,
            &[
                value(
                    "base",
                    None,
                    "BRANCH",
                    ON,
                    "The branch to merge into. Without it, the default of the repository",
                ),
                flag("draft", None, "Open it as a draft"),
                flag(
                    "status",
                    None,
                    "Show the latest pull request of the project",
                ),
                flag(
                    "revise",
                    None,
                    "Answer its remarks and failed checks with a new change",
                ),
                value(
                    "script",
                    None,
                    "FILE",
                    Words::Files,
                    "With --revise, take every reply from a recorded script and ask no model",
                ),
            ],
            TEAM,
            LIMITS,
            QUEUE,
        ],
        examples: &[
            "formation pull-request",
            "formation pull-request --base develop --draft",
            "formation pull-request 5f1c0a9e --revise",
        ],
    },
    Cmd {
        name: "undo",
        args: "[RUN]",
        words: Words::Runs,
        most: 1,
        summary: "Take a delivered branch back and keep the change",
        detail: "Removes the branch only while it still points at the commit Formation put there and no worktree is on it. The change stays, so you can deliver it again. What you already merged stays merged. Without RUN it takes the latest run that is on a branch.",
        options: &[PROJECT],
        examples: &["formation undo"],
    },
    Cmd {
        name: "remove",
        args: "RUN",
        words: Words::Runs,
        most: 1,
        summary: "Remove a run, its private copy and its results",
        detail: "This cannot be taken back. A branch you delivered stays.",
        options: &[PROJECT],
        examples: &[],
    },
    Cmd {
        name: "queue",
        args: "[ACTION [N|on|off] [COMPUTER|TIME]]",
        words: Words::These(&[
            "start",
            "stop",
            "remove",
            "slots",
            "repeat-now",
            "end-repeat",
            "background",
            "notice",
            "place",
            "start-at",
            "awake",
            "news",
        ]),
        most: 4,
        summary: "Read the queue, start it or change it",
        detail: "Without ACTION it lists the queue. 'start' works through it and goes on after the command ends, 'stop' ends it and what it started. 'remove N' takes entry N off. 'slots N' lets up to 4 runs work at once. 'repeat-now N' and 'end-repeat N' act on repeated work. 'background on' lets this computer go on with it after a restart. 'notice on' shows a desktop notice when it is done. 'place N COMPUTER' does entry N on another computer, and 'place N here' on this one. 'start-at N TIME' starts entry N by itself at a time such as 22:30, tomorrow 06:00 or 3d 06:00, and 'start-at N off' takes that back. 'awake on' keeps this computer awake on mains power while a run works. 'news on' asks GitHub once a day whether a newer Formation exists, and installs nothing.",
        options: &[FOLLOW],
        examples: &[
            "formation queue start --follow",
            "formation queue remove 3",
            "formation queue start-at 3 tomorrow 06:00",
        ],
    },
    Cmd {
        name: "find",
        args: "WORDS...",
        words: Words::Nothing,
        most: usize::MAX,
        summary: "Find an earlier run by what you remember of it",
        detail: "Lists the runs that hold every one of WORDS in a goal, a summary, a changed file, a branch or a pull request, newest first. Large and small letters are the same. The start of a run's number also finds it. Without --project it looks in every linked project.",
        options: &[PROJECT],
        examples: &[
            "formation find negative amount",
            "formation find --project calculator src/pay.py",
        ],
    },
    Cmd {
        name: "clean",
        args: "[DAYS|off]",
        words: Words::These(&["off"]),
        most: 1,
        summary: "Remove old finished runs and their private copies",
        detail: "Lists finished runs older than DAYS, 30 unless you say otherwise, and removes them once you confirm. A verified change goes only when it is on a branch of your repository now. The newest three runs of each project, stopped runs, conversations and whatever unfinished work starts from always stay. With --always the same is done once a day, and 'off' ends that.",
        options: &[&[flag(
            "always",
            None,
            "Also remove what gets this old later, once a day",
        )]],
        examples: &[
            "formation clean",
            "formation clean 14 --always",
            "formation clean off",
        ],
    },
    Cmd {
        name: "usage",
        args: "",
        words: Words::Nothing,
        most: 0,
        summary: "Show what your projects asked of each model over time",
        detail: "Requests and tokens of development work by project, model and day. The numbers come from Formation's own records only, so what you ask in a client's own window is not in them, and no provider is contacted. 'formation limits' shows what a subscription has left.",
        options: &[&[value(
            "days",
            None,
            "N",
            ON,
            "How many days to look back, 1 to 365. The default is 30",
        )]],
        examples: &["formation usage", "formation usage --days 7"],
    },
    Cmd {
        name: "issues",
        args: "[N]",
        words: Words::Nothing,
        most: 1,
        summary: "Read a project's open issues on GitHub",
        detail: "It lists the open issues, or shows the goal that issue N would make. It reads with the sign-in of GitHub's own command line, gh, and changes nothing there. 'formation improve --issue N' starts the work.",
        options: &[
            PROJECT,
            &[value(
                "label",
                None,
                "LABEL",
                ON,
                "Only issues with this label",
            )],
        ],
        examples: &["formation issues", "formation issues 12"],
    },
    Cmd {
        name: "watch",
        args: "[issues|checks|now N|end N]",
        words: Words::These(&["issues", "checks", "now", "end"]),
        most: 2,
        summary: "Let issues and failed checks on GitHub start work",
        detail: "Without an action it lists what may start work. 'issues' starts a goal for each open issue that you label yourself. A label somebody else put on does not count, and an issue edited after your label waits until you put it on again. 'checks' starts a goal when the checks of a branch's newest commit fail. 'now N' looks once at once, and 'end N' takes it back. Each project has one of each. Formation looks about every 10 to 15 minutes while 'formation queue background on' is set, needs no open port and posts nothing on GitHub. You still decide what is delivered.",
        options: &[
            PROJECT,
            &[
                value(
                    "label",
                    None,
                    "LABEL",
                    ON,
                    "With issues: the label that starts work. The default is formation",
                ),
                value(
                    "branch",
                    None,
                    "BRANCH",
                    ON,
                    "With checks: the branch. The default is the repository's own",
                ),
                value(
                    "daily",
                    None,
                    "N",
                    ON,
                    "Goals it may start in 24 hours, 1 to 12. The default is 4",
                ),
            ],
            TEAM,
            LIMITS,
            FOLLOW,
        ],
        examples: &[
            "formation watch issues --answers claude --reviews codex",
            "formation watch checks --branch main --daily 2",
            "formation watch now 1 --follow",
        ],
    },
    Cmd {
        name: "health",
        args: "",
        words: Words::Nothing,
        most: 0,
        summary: "Say whether Formation can be left alone",
        detail: "It looks at the saved work, the disk, the connection and the work that goes on by itself, and contacts nobody. The exit code is 3 when something needs you.",
        options: &[&[flag(
            "repair",
            None,
            "Put the last daily copy in place of damaged saved work. The damaged file is kept for two weeks",
        )]],
        examples: &["formation health", "formation health --repair"],
    },
    Cmd {
        name: "phone",
        args: "[ACTION [DEVICE|on|off]]",
        words: Words::These(&["on", "off", "pair", "forget", "goals"]),
        most: 2,
        summary: "See and steer runs from your phone or a browser",
        detail: "Without ACTION it shows the page and the paired devices. 'on' starts the page on this computer only and offers to let your own tailnet reach it with Tailscale. 'pair' shows a code that works once. 'forget' takes a device back, and 'off' ends the page and forgets every device. 'goals on' lets a project take new goals from a phone, with whom they ask and how much they may use decided here.",
        options: &[
            PROJECT,
            &[
                flag(
                    "read-only",
                    None,
                    "With pair: the device can look and change nothing",
                ),
                value(
                    "address",
                    None,
                    "URL",
                    ON,
                    "With on: your own HTTPS address that leads to the page, instead of Tailscale",
                ),
                flag(
                    "local",
                    None,
                    "With on: only for this computer, without asking about Tailscale",
                ),
                value(
                    "port",
                    None,
                    "N",
                    ON,
                    "With on: the port on this computer. Without it, 4717 or the next free one",
                ),
            ],
            TEAM,
            &[
                value(
                    "requests",
                    None,
                    "N",
                    ON,
                    "With goals on: the most model requests one goal may make",
                ),
                value(
                    "daily",
                    None,
                    "N",
                    ON,
                    "With goals on: goals in a day, 1 to 12. The default is 4",
                ),
            ],
        ],
        examples: &[
            "formation phone on",
            "formation phone pair --read-only",
            "formation phone goals on --project Calculator",
        ],
    },
    Cmd {
        name: "computer",
        args: "[ACTION [COMPUTER]]",
        words: Words::These(&["add", "look", "prepare", "use", "remove"]),
        most: 2,
        summary: "Name other computers and choose where checks run",
        detail: "Without ACTION it lists them. 'add' names one that you reach over SSH and shows its key, which you compare before anything is sent. 'look' asks whether it can hold a project's checks. 'prepare' brings the tools they need. 'use' runs a project's checks there from now on, and 'use here' on this computer again. 'remove' forgets one.",
        options: &[
            PROJECT,
            &[
                value(
                    "at",
                    None,
                    "[USER@]HOST[:PORT]",
                    ON,
                    "With add: where it is",
                ),
                value(
                    "program",
                    None,
                    "PATH",
                    ON,
                    "With add: the full path of formation-local on that computer",
                ),
                value(
                    "key",
                    None,
                    "FILE",
                    Words::Files,
                    "With add: the private SSH key to use. Without it, your running SSH agent. Work that goes on after a restart needs a file",
                ),
                value(
                    "fingerprint",
                    None,
                    "SHA256:TEXT",
                    ON,
                    "With add: the fingerprint you read on that computer. It is confirmed only if it matches, and --yes alone never confirms one",
                ),
            ],
        ],
        examples: &[
            "formation computer add Tower --at me@tower.lan --program /home/me/.nix-profile/bin/formation-local",
            "formation computer use Tower",
        ],
    },
    Cmd {
        name: "send",
        args: "COMPUTER [RUN]",
        words: Words::Computers,
        most: 2,
        summary: "Move an unfinished run to another computer",
        detail: "It goes on there, also while this computer is off, and comes back once it has ended or needs you. The subscriptions signed in for Formation on that computer answer, or Ollama there when you name it. No sign-in or key is sent, and an API account cannot be used there. Without --answers and --reviews, Formation there picks for each request.",
        options: &[PROJECT, TEAM, AGAIN],
        examples: &[
            "formation send Tower",
            "formation send Tower 5f1c0a9e --answers claude",
        ],
    },
    Cmd {
        name: "take-back",
        args: "[RUN]",
        words: Words::Runs,
        most: 1,
        summary: "Go on here without what another computer did",
        detail: "For a computer that will not answer again. The run is as it was when it left. If the computer does answer, use 'formation status RUN --follow', which brings its work back.",
        options: &[PROJECT],
        examples: &["formation take-back 5f1c0a9e"],
    },
    Cmd {
        name: "completion",
        args: "bash|zsh|fish",
        words: Words::These(SHELLS),
        most: 1,
        summary: "Write the completion script for a shell",
        detail: "The package installs all three. Use this for a copy that is not installed.",
        options: &[],
        examples: &["source <(formation completion bash)"],
    },
    Cmd {
        name: "man",
        args: "",
        words: Words::Nothing,
        most: 0,
        summary: "Write the manual page",
        detail: "The package installs it, so 'man formation' shows it. This writes its source.",
        options: &[],
        examples: &["formation man | man -l -"],
    },
    Cmd {
        name: "help",
        args: "[COMMAND]",
        words: Words::Nothing,
        most: 1,
        summary: "Show help",
        detail: "",
        options: &[],
        examples: &[],
    },
];

pub const EXITS: &[(&str, &str)] = &[
    (
        "0",
        "It worked. For work that was followed, the change is verified.",
    ),
    (
        "1",
        "Formation refused, or you said no. The reason is printed.",
    ),
    ("2", "The command was not understood, or needs --yes."),
    ("3", "The run waits for you."),
    ("4", "The run ended and nothing was verified."),
    ("5", "The run is stopped. 'formation resume' goes on."),
    (
        "6",
        "The run is still on another computer. 'formation status --follow' looks again.",
    ),
];

pub fn find(name: &str) -> Option<&'static Cmd> {
    COMMANDS.iter().find(|c| c.name == name)
}

impl Cmd {
    pub fn all(&self) -> impl Iterator<Item = &'static Opt> + use<> {
        self.options.iter().flat_map(|o| o.iter()).chain(GLOBAL)
    }
    pub fn usage(&self) -> String {
        let mut line = format!("formation {}", self.name);
        if self.options.iter().any(|o| !o.is_empty()) {
            line.push_str(" [OPTIONS]");
        }
        if !self.args.is_empty() {
            line.push(' ');
            line.push_str(self.args);
        }
        line
    }
}

impl Opt {
    /// Such as `-p, --project NAME`.
    pub fn shown(&self) -> String {
        let short = self.short.map_or("    ".into(), |c| format!("-{c}, "));
        let value = if self.value.is_empty() {
            String::new()
        } else {
            format!(" {}", self.value)
        };
        format!("{short}--{}{value}", self.long)
    }
}

/// A command line that was understood.
pub struct Line {
    pub cmd: &'static Cmd,
    pub words: Vec<String>,
    options: Vec<(&'static str, String)>,
}

impl Line {
    pub fn has(&self, long: &str) -> bool {
        self.options.iter().any(|(k, _)| *k == long)
    }
    pub fn all(&self, long: &str) -> Vec<String> {
        let of = self.options.iter().filter(|(k, _)| *k == long);
        of.map(|(_, v)| v.clone()).collect()
    }
    pub fn get(&self, long: &str) -> Option<&str> {
        let of = self.options.iter().rfind(|(k, _)| *k == long);
        of.map(|(_, v)| v.as_str())
    }
    pub fn number(&self, long: &str) -> Res<Option<u32>> {
        self.get(long)
            .map(|v| {
                v.parse()
                    .map_err(|_| Fail::usage(format!("--{long} takes a whole number.")))
            })
            .transpose()
    }
    /// The one plain word, if it was given.
    pub fn word(&self) -> Option<&str> {
        self.words.first().map(String::as_str)
    }
}

/// Read a command line. `None` when no command was named.
pub fn parse(args: &[String]) -> Res<Option<Line>> {
    let known = |cmd: Option<&'static Cmd>, pick: &dyn Fn(&Opt) -> bool| match cmd {
        Some(cmd) => cmd.all().find(|o| pick(o)),
        None => GLOBAL.iter().find(|o| pick(o)),
    };
    let mut cmd: Option<&'static Cmd> = None;
    let (mut words, mut options) = (vec![], vec![]);
    let mut plain = false;
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        if plain || arg == "-" || !arg.starts_with('-') {
            if cmd.is_none() {
                cmd = Some(find(arg).ok_or_else(|| {
                    Fail::usage(format!(
                        "There is no command {arg:?}. 'formation help' lists them."
                    ))
                })?);
            } else {
                words.push(arg.clone());
            }
            continue;
        }
        if arg == "--" {
            plain = true;
            continue;
        }
        let unknown = || {
            Fail::usage(match cmd {
                Some(c) => format!("{} has no option {arg}. See 'formation help {0}'.", c.name),
                None => format!("There is no option {arg}. Options of a command follow its name."),
            })
        };
        if let Some(long) = arg.strip_prefix("--") {
            let (name, given) = match long.split_once('=') {
                Some((n, v)) => (n, Some(v.to_owned())),
                None => (long, None),
            };
            let opt = known(cmd, &|o| o.long == name).ok_or_else(unknown)?;
            options.push((opt.long, taken(opt, given, &mut rest)?));
            continue;
        }
        let mut letters = arg[1..].chars();
        while let Some(letter) = letters.next() {
            let opt = known(cmd, &|o| o.short == Some(letter)).ok_or_else(unknown)?;
            if opt.value.is_empty() {
                options.push((opt.long, String::new()));
                continue;
            }
            let joined = letters.as_str().to_owned();
            let given = Some(joined).filter(|v| !v.is_empty());
            options.push((opt.long, taken(opt, given, &mut rest)?));
            break;
        }
    }
    let Some(cmd) = cmd else {
        return if options.is_empty() || options.iter().all(|(k, _)| *k != "help") {
            Ok(None)
        } else {
            Ok(find("help").map(|cmd| Line {
                cmd,
                words,
                options: vec![],
            }))
        };
    };
    if words.len() > cmd.most && !options.iter().any(|(k, _)| *k == "help") {
        return Err(Fail::usage(format!("Usage: {}", cmd.usage())));
    }
    Ok(Some(Line {
        cmd,
        words,
        options,
    }))
}

fn taken(opt: &Opt, given: Option<String>, rest: &mut std::slice::Iter<'_, String>) -> Res<String> {
    match (opt.value.is_empty(), given) {
        (true, None) => Ok(String::new()),
        (true, Some(_)) => Err(Fail::usage(format!("--{} takes no value.", opt.long))),
        (false, Some(v)) => Ok(v),
        (false, None) => {
            let next = rest.next().cloned();
            next.ok_or_else(|| Fail::usage(format!("--{} needs {}.", opt.long, opt.value)))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(text: &str) -> Res<Option<Line>> {
        let args: Vec<String> = text.split_whitespace().map(str::to_owned).collect();
        parse(&args)
    }

    #[test]
    fn a_line_is_read_the_usual_ways() {
        let l = line("improve -qp Calc --allow=src --allow tests Add -- --triple")
            .unwrap()
            .unwrap();
        assert_eq!(l.words, ["Add", "--triple"]);
        assert_eq!(l.get("project"), Some("Calc"));
        assert!(l.has("queue") && l.all("allow") == ["src", "tests"]);
        assert_eq!(line("--json status").unwrap().unwrap().cmd.name, "status");
        assert_eq!(line("--help").unwrap().unwrap().cmd.name, "help");
        assert_eq!(line("improve -").unwrap().unwrap().words, ["-"]);
        let l = line("queue start-at 3 tomorrow 06:00").unwrap().unwrap();
        assert_eq!(l.words.len(), 4);
        assert!(line("").unwrap().is_none() && line("--json").unwrap().is_none());
    }

    #[test]
    fn what_is_not_known_is_refused() {
        for bad in [
            "imprve x",
            "improve --nope x",
            "status --yes=1",
            "improve --allow",
            "status a b",
            "-p x status",
            "improve -z",
        ] {
            assert_eq!(line(bad).err().map(|e| e.code), Some(2), "{bad}");
        }
        assert!(
            line("shift --most x")
                .unwrap()
                .unwrap()
                .number("most")
                .is_err()
        );
    }

    #[test]
    fn the_table_has_no_two_of_a_kind() {
        for (i, cmd) in COMMANDS.iter().enumerate() {
            assert!(COMMANDS[..i].iter().all(|c| c.name != cmd.name));
            let all: Vec<_> = cmd.all().collect();
            for (i, a) in all.iter().enumerate() {
                assert!(
                    all[..i]
                        .iter()
                        .all(|b| a.long != b.long && (a.short.is_none() || a.short != b.short)),
                    "{} --{}",
                    cmd.name,
                    a.long
                );
            }
        }
    }
}
