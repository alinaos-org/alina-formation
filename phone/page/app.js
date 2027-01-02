// The page for a phone or a browser. Text from projects and models is only
// ever put in as text. What can be done, and the words to confirm, come from
// the computer. This page adds none of its own.
"use strict";

const main = document.getElementById("main");
const dialog = document.getElementById("ask");
const told = document.getElementById("told");
const offline = document.getElementById("offline");

let me = null;
let board = null;
let version = 0;
// What was typed and not sent. Gone when the page closes.
const draft = { goal: "", at: "", project: 0, notes: {}, parts: {}, files: [] };

// ---- Small helpers.

function h(tag, props, ...inside) {
  const el = document.createElement(tag);
  for (const [k, v] of Object.entries(props || {})) {
    if (k === "class") el.className = v;
    else if (k.startsWith("on")) el.addEventListener(k.slice(2), v);
    else if (k in el && typeof v !== "string") el[k] = v;
    else if (v !== false && v != null) el.setAttribute(k, v === true ? "" : v);
  }
  el.append(...inside.flat(Infinity).filter((x) => x != null && x !== false && x !== ""));
  return el;
}

// Control characters and marks that reorder text would mislead a reader.
const clean = (t) =>
  String(t ?? "").replace(/[\u0000-\u0008\u000b-\u001f\u007f-\u009f\u200e\u200f\u061c\u202a-\u202e\u2066-\u2069]/g, "");

function ago(at) {
  const s = Math.max(0, Date.now() / 1000 - at);
  if (s < 60) return "now";
  if (s < 3600) return `${Math.floor(s / 60)} min`;
  if (s < 86400) return `${Math.floor(s / 3600)} h`;
  return `${Math.floor(s / 86400)} d`;
}

const many = (n, one, more) => `${n} ${n === 1 ? one : more}`;

let toldTimer = 0;
function tell(text) {
  told.textContent = clean(text);
  clearTimeout(toldTimer);
  toldTimer = setTimeout(() => (told.textContent = ""), 7000);
}

class Refused extends Error {
  constructor(status, message) {
    super(message);
    this.status = status;
  }
}

async function call(path, body, signal) {
  const how = body === undefined ? { signal } : {
    method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(body), signal,
  };
  const answer = await fetch(path, { ...how, cache: "no-store", credentials: "same-origin" });
  let data;
  try {
    data = await answer.json();
  } catch {
    // What stands in front answered, and not Formation.
    throw new TypeError("no answer");
  }
  if (!answer.ok) throw new Refused(answer.status, data.error || "This did not work.");
  return data;
}

function away(text) {
  offline.textContent = text || "";
  offline.hidden = !text;
}

// ---- Confirming.

// One question at a time. Gives null when its owner says no.
function confirm(title, text, label, { unsure = "", grave = false, more = null } = {}) {
  return new Promise((done) => {
    const known = h("input", { type: "checkbox" });
    const yes = h("button", { class: grave ? "grave" : "main", type: "submit", disabled: !!unsure }, label);
    known.addEventListener("change", () => (yes.disabled = !known.checked));
    let agreed = null;
    const form = h("form", {
      method: "dialog",
      onsubmit: () => (agreed = { again: known.checked }),
    },
      h("h2", { id: "ask-title" }, title),
      more,
      h("p", {}, clean(text)),
      unsure && h("div", { class: "note" }, h("p", {}, clean(unsure)),
        h("label", { class: "tick" }, known, "I know that this may use one more request.")),
      h("div", { class: "acts" }, h("button", { type: "button", onclick: () => dialog.close() }, "Cancel"), yes));
    // A closed question is told so a moment later. Settle it now, or that late
    // word would empty this one.
    dialog.onclose?.();
    dialog.replaceChildren(form);
    dialog.onclose = () => {
      if (dialog.open) return;
      dialog.onclose = null;
      dialog.replaceChildren();
      done(agreed);
    };
    dialog.showModal();
  });
}

// Send what was confirmed once. If the answer is lost, the same name is
// asked for again, and the computer never does it twice.
async function act(what) {
  const once = [...crypto.getRandomValues(new Uint8Array(16))].map((b) => b.toString(16).padStart(2, "0")).join("");
  for (let n = 0; ; n++) {
    try {
      const { say } = await call("/api/act", { once, act: what });
      tell(say);
      return true;
    } catch (e) {
      if (e instanceof Refused) {
        tell(e.message);
        if (e.status === 401) start();
        return false;
      }
      if (n === 3) {
        tell("No answer came, so it is not known whether this was done. Look at the list before you ask again.");
        return false;
      }
      away("No connection. Asking again…");
      await new Promise((r) => setTimeout(r, 1500 * (n + 1)));
    }
  }
}

const GRAVE = new Set(["stop", "undo", "leave_out", "stop_queue"]);

function actButton(can, body, { label = can.label, main: first = false, then = null } = {}) {
  const grave = GRAVE.has(can.do);
  return h("button", {
    class: grave ? "grave" : first ? "main" : "",
    type: "button",
    onclick: async (e) => {
      const button = e.currentTarget;
      const extra = typeof body === "function" ? body() : body;
      if (!extra) return;
      const yes = await confirm(label, can.text, label, { unsure: can.unsure, grave });
      if (!yes) return;
      button.disabled = true;
      const what = { do: can.do, ...extra };
      if (can.mark) what.mark = can.mark;
      if (can.unsure) what.again = yes.again;
      const done = await act(what);
      button.disabled = false;
      if (done && then) then();
      else render();
    },
  }, label);
}

// ---- Screens.

const title = (text) => h("h1", { tabindex: "-1" }, text);
const back = (to = "#", text = "‹ All runs") => h("a", { class: "back", href: to }, text);
const dot = (stand) => h("span", { class: `dot ${stand}`, "aria-hidden": "true" });

const STANDS = {
  you: "Needs you", working: "Working", ready: "Ready", stopped: "Stopped", done: "On a branch", ended: "No result",
};

function row(run) {
  return h("li", {}, h("a", { class: "row", href: `#run/${run.id}` },
    h("span", { class: "goal" }, clean(run.goal)),
    h("span", { class: "under" }, dot(run.stand),
      h("span", {}, `${clean(run.name)} · ${clean(run.line)}`, run.late && " · Older than your project", run.simulated && " · Example"),
      h("span", { class: "time" }, ago(run.updated)))));
}

let shown = 12;
function home() {
  const { runs, queue, projects } = board;
  const part = (name, all) => all.length > 0 && [h("h2", {}, name), h("ul", { class: "list" }, all.map(row))];
  const of = (...stands) => runs.filter((r) => stands.includes(r.stand));
  const rest = of("done", "ended", "stopped");
  const may = !me.read_only;
  const open = of("you", "working", "ready").length + queue.entries.length;
  const first = (id) => ({ mark: undefined, ...id });
  return [
    h("div", { class: "top" }, title("Formation"),
      h("a", { class: "button icon", href: "#settings", "aria-label": "Settings" }, "⚙")),
    h("p", { class: "quiet small" }, `On ${clean(me.computer)}`, me.read_only && ". This device only looks."),
    part("Needs you", of("you")),
    part("Working", of("working")),
    queue.entries.length > 0 && [
      h("h2", {}, queue.paused ? "In the queue, which is paused" : "In the queue"),
      h("ul", { class: "list" }, queue.entries.map((i) => h("li", { class: "row" },
        h("span", { class: "goal" }, clean(i.goal)),
        h("span", { class: "under" }, h("span", {}, `${clean(i.name)}${i.starts ? ` · Starts at ${clean(i.starts)}` : ""}${i.note ? ` · ${clean(i.note)}` : ""}`))))),
    ],
    may && queue.can.length > 0 && h("div", { class: "acts" }, queue.can.map((c) => actButton(c, first()))),
    part("Ready for you", of("ready")),
    open === 0 && h("p", { class: "quiet" }, projects.length ? "Nothing is going on." : "No project is linked yet. Link one on the computer with “formation setup”."),
    queue.repeats.length > 0 && [
      h("h2", {}, "Repeats"),
      h("ul", { class: "list" }, queue.repeats.map((r) => h("li", { class: "row" },
        h("span", { class: "goal" }, clean(r.goal)),
        h("p", { class: "small quiet" }, `${clean(r.name)} · ${r.every}${r.note ? ` · ${clean(r.note)}` : ""}`),
        may && actButton(r.can, first({ repeat: r.id }))))),
    ],
    queue.watches.length > 0 && [
      h("h2", {}, "Starts from GitHub"),
      h("ul", { class: "list" }, queue.watches.map((w) => h("li", { class: "row" },
        h("span", { class: "goal" }, `${clean(w.name)}: ${clean(w.what)}`),
        h("p", { class: "small quiet" }, `${clean(w.repository)} · ${w.used} of ${w.daily} used in the last day${w.note ? ` · ${clean(w.note)}` : ""}`)))),
    ],
    part("Earlier", rest.slice(0, shown)),
    rest.length > shown && h("div", { class: "acts" }, h("button", {
      type: "button", onclick: () => { shown += 30; render(); },
    }, "Show more")),
    may && projects.length > 0 && h("div", { class: "bar" }, h("a", { class: "button main", href: "#new" }, "New goal")),
  ];
}

// ---- Files that go with a goal.

const MOST_FILES = 8;

// A phone's photo is far larger than a model can use. Drawing it again here
// also leaves its place and camera details on the phone.
async function smaller(file) {
  let picture;
  try {
    picture = await createImageBitmap(file);
  } catch {
    throw new Error(`${clean(file.name)} is not a picture this browser can read.`);
  }
  const scale = Math.min(1, 2000 / Math.max(picture.width, picture.height));
  const canvas = h("canvas", {});
  canvas.width = Math.max(1, Math.round(picture.width * scale));
  canvas.height = Math.max(1, Math.round(picture.height * scale));
  const draw = canvas.getContext("2d");
  draw.fillStyle = "#fff";
  draw.fillRect(0, 0, canvas.width, canvas.height);
  draw.drawImage(picture, 0, 0, canvas.width, canvas.height);
  picture.close();
  const made = await new Promise((done) => canvas.toBlob(done, "image/jpeg", 0.9));
  if (!made) throw new Error("This picture could not be made smaller.");
  return made;
}

async function plainBytes(blob) {
  const bytes = new Uint8Array(await blob.arrayBuffer());
  let text = "";
  for (let i = 0; i < bytes.length; i += 32768) text += String.fromCharCode(...bytes.subarray(i, i + 32768));
  return btoa(text);
}

async function addFiles(files) {
  for (const file of files) {
    if (draft.files.length >= MOST_FILES) { tell("A goal takes up to 8 files."); break; }
    try {
      const picture = file.type.startsWith("image/");
      if (!picture && file.size > 65536) throw new Error(`${clean(file.name)} holds more than 64 KB of text.`);
      const data = await plainBytes(picture ? await smaller(file) : file);
      const ready = await call("/api/attach", { name: file.name || "picture", data });
      for (const f of ready.files) if (!draft.files.some((x) => x.sha256 === f.sha256)) draft.files.push(f);
      tell(`${file.name} is ready. Nothing was sent to a model.`);
    } catch (e) {
      tell(e instanceof TypeError ? "Your computer did not answer. Try again." : e.message);
    }
  }
  render();
}

function filesRow() {
  const pick = h("input", {
    id: "files", type: "file", multiple: true, accept: "image/*,text/*,.log,.md,.json,.csv",
    onchange: (e) => addFiles([...e.target.files]),
  });
  return [
    h("label", { for: "files" }, "Pictures and text files"), pick,
    draft.files.length > 0 && h("ul", { class: "list" }, draft.files.map((f) => h("li", { class: "row" },
      h("span", {}, clean(f.name)),
      h("button", {
        type: "button", "aria-label": `Leave out ${clean(f.name)}`,
        onclick: () => { draft.files = draft.files.filter((x) => x !== f); render(); },
      }, "Leave out")))),
    draft.files.length > 0 && h("p", { class: "quiet small" }, "These go to every model that answers or reviews this goal."),
  ];
}

function fresh() {
  const all = board.projects;
  const open = all.filter((p) => p.goals);
  let p = all.find((x) => x.id === Number(draft.project)) || open[0] || all[0];
  const top = [back(), title("New goal")];
  if (!p) return [top, h("p", {}, "No project is linked yet. Link one on the computer with “formation setup”.")];
  draft.project = p.id;
  const goal = h("textarea", {
    id: "goal", maxlength: "4000", placeholder: "What should be better? Say it as you would to a colleague.",
    oninput: (e) => (draft.goal = e.target.value),
  });
  goal.value = draft.goal;
  const at = h("input", { id: "at", type: "time", onchange: (e) => { draft.at = e.target.value; render(); } });
  at.value = draft.at;
  const later = draft.at ? ` It starts by itself the next time the computer's clock shows ${draft.at}.` : "";
  return [
    top,
    h("label", { for: "project" }, "Project"),
    h("select", { id: "project", onchange: (e) => { draft.project = Number(e.target.value); render(); } },
      all.map((x) => h("option", { value: String(x.id), selected: x.id === p.id }, clean(x.name)))),
    p.goals
      ? [
        h("label", { for: "goal" }, "Goal"), goal,
        filesRow(),
        h("label", { for: "at" }, "Start at, or leave empty for now"), at,
        h("p", { class: "quiet small" }, clean(p.goals.text) + later),
        h("p", { class: "quiet small" }, `${p.goals.left} of ${p.goals.daily} goals are left for today.`),
        h("div", { class: "acts" }, actButton(
          {
            do: "start", label: draft.at ? `Start at ${draft.at}` : "Start", mark: p.goals.mark,
            text: p.goals.text + later + (draft.files.length ? ` These files go along: ${draft.files.map((f) => f.name).join(", ")}.` : ""),
          },
          () => {
            const text = goal.value.trim();
            if (!text) { goal.focus(); tell("Describe the goal first."); return null; }
            return {
              project: p.id, goal: text,
              ...(draft.at && { at: draft.at }),
              ...(draft.files.length && { attached: draft.files }),
            };
          },
          { main: true, then: () => { draft.goal = ""; draft.at = ""; draft.files = []; location.hash = "#"; } })),
      ]
      : h("div", { class: "note" },
        h("p", {}, p.checks ? "This project does not take goals from a phone yet. You decide on the computer who answers and how much they may use." : "This project allows no checks yet, so nothing could be proved."),
        h("p", {}, "Run this there: ", h("code", {}, p.checks ? `formation phone goals on --project "${clean(p.name)}"` : `formation checks --suggest --project "${clean(p.name)}"`))),
  ];
}

const OUTCOMES = {
  passed: ["Passed", "good"], failed: ["Failed", "bad"], running: ["Running", ""], stopped: ["Stopped", "bad"],
  timed_out: ["Out of time", "bad"], limit: ["Reached a limit", "bad"], interrupted: ["Interrupted", "bad"], refused: ["Could not start", "bad"],
};
const outcome = (o) => h("td", { class: o ? OUTCOMES[o]?.[1] || "" : "quiet" }, o ? OUTCOMES[o]?.[0] || o : "Not yet");

const results = (rows, name) => rows.length > 0 && [
  h("h2", {}, name),
  h("div", { class: "list" }, h("table", {},
    h("thead", {}, h("tr", {}, ["Check", "Before", "After"].map((t) => h("th", { scope: "col" }, t)))),
    h("tbody", {}, rows.map((r) => h("tr", {}, h("th", { scope: "row" }, clean(r.check)), outcome(r.before), outcome(r.after)))))),
];

function parts(run, can) {
  const ask = run.ask?.ask === "approve" && run.state === "waiting" ? run.ask.parts : null;
  if (ask) {
    const kept = (draft.parts[run.id] ??= { step: run.step, all: [...ask] });
    if (kept.step !== run.step) Object.assign(kept, { step: run.step, all: [...ask] });
    const approve = can.find((c) => c.do === "approve");
    const may = approve && !me.read_only;
    return [
      h("h2", {}, "Proposed parts"),
      h("ol", { class: "list" }, kept.all.map((goal, i) => h("li", { class: "part" },
        h("span", {}, String(i + 1)),
        h("div", {}, may
          ? [
            h("textarea", { "aria-label": `Part ${i + 1}`, maxlength: "4000", oninput: (e) => (kept.all[i] = e.target.value) }, clean(goal)),
            kept.all.length > 1 && h("button", { type: "button", class: "grave", "aria-label": `Leave out part ${i + 1}`, onclick: () => { kept.all.splice(i, 1); render(); } }, "Leave out"),
          ]
          : clean(goal))))),
      may && h("div", { class: "acts" },
        kept.all.join("\n") !== ask.join("\n") && h("button", { type: "button", onclick: () => { delete draft.parts[run.id]; render(); } }, "Put them back"),
        actButton(approve, () => {
          const all = kept.all.map((p) => p.trim()).filter(Boolean);
          const same = all.length === ask.length && all.every((p, i) => p === ask[i].trim());
          return { run: run.id, ...(same ? {} : { parts: all }) };
        }, { main: true })),
    ];
  }
  if (!run.parts?.length) return null;
  const leave = can.find((c) => c.do === "leave_out");
  return [
    h("h2", {}, "Parts"),
    h("ol", { class: "list" }, run.parts.map((p, i) => h("li", { class: "part" },
      h("span", {}, p.done ? "✓" : String(i + 1)),
      h("div", {},
        p.run ? h("a", { href: `#run/${p.run}` }, clean(p.goal)) : clean(p.goal),
        h("p", { class: "small quiet" }, clean(p.summary || p.left || (p.done ? "Done" : p.state || "Not started"))),
        p.done && leave && !me.read_only && actButton(leave, { run: run.id, number: i + 1 }))))),
  ];
}

function racers(run) {
  if (!run.racers?.length) return null;
  return [
    h("h2", {}, "Models in the race"),
    h("ol", { class: "list" }, run.racers.map((r, i) => h("li", { class: "part" },
      h("span", {}, r.kept ? "✓" : String(i + 1)),
      h("div", {},
        r.run ? h("a", { href: `#run/${r.run}` }, clean(r.by)) : clean(r.by),
        h("p", { class: "small quiet" }, clean([r.kept ? "Kept" : "", r.why || r.doing].filter(Boolean).join(". "))))))),
  ];
}

function runScreen(page) {
  const run = page.run;
  const can = page.can;
  const may = !me.read_only;
  const find = (act) => can.find((c) => c.do === act);
  const changes = find("revise");
  const plain = ["resume", "deliver", "refresh", "undo", "stop"].map(find).filter(Boolean);
  const note = h("textarea", {
    id: "note", maxlength: "4000", placeholder: "What should be different?",
    oninput: (e) => (draft.notes[run.id] = e.target.value),
  });
  note.value = draft.notes[run.id] || "";
  const warn = [
    run.unconfirmed && `A request to ${run.unconfirmed} was interrupted. Whether it was counted is not known.`,
    run.altered?.length && `It rewrites tests that were already there: ${run.altered.join(", ")}`,
    run.searching?.length && `These tests only search the code and never run it: ${run.searching.join(", ")}`,
    page.late && "Your project has moved on since this was made.",
    run.simulated && "This is an example. No model was asked.",
  ].filter(Boolean);
  const stuck = page.stand === "you" && !find("resume") && !find("approve");
  const worse = (run.beside || []).filter((b) => b.after !== "passed");
  return [
    back(run.whole ? `#run/${run.whole}` : "#", run.whole ? "‹ The whole goal" : "‹ All runs"),
    title(clean(run.goal)),
    h("p", { class: "quiet small" }, `${clean(page.name)} · ${many(run.consults, "request", "requests")} of ${run.policy.consults} used`),
    h("p", { class: "now", role: "status" }, dot(page.stand), `${STANDS[page.stand]}. ${clean(page.line)}`),
    warn.map((w) => h("div", { class: "note" }, clean(w))),
    stuck && h("div", { class: "note" }, page.allowed
      ? "This needs the computer. Run “formation status” there."
      : ["To go on from here, allow goals from a phone in this project. Run on the computer: ", h("code", {}, `formation phone goals on --project "${clean(page.name)}"`)]),
    run.revises && h("p", { class: "small quiet" }, "Comes from ", h("a", { href: `#run/${run.revises.run}` }, clean(run.revises.goals?.at(-1) || "an earlier result"))),
    may && plain.length > 0 && h("div", { class: "acts" }, plain.map((c, i) => actButton(c, { run: run.id }, { main: i === 0 && !GRAVE.has(c.do) }))),
    parts(run, can),
    racers(run),
    ["verified", "unverified"].includes(run.state) && h("div", { class: "acts" },
      h("a", { class: "button", href: `#change/${run.id}` }, run.state === "verified" ? "Read the change" : "What was tried")),
    run.criteria && [h("h2", {}, "What success means"), h("p", {}, clean(run.criteria.statement))],
    results(run.table, "Checks"),
    results(worse, "Other checks"),
    may && changes && [
      h("h2", {}, "Ask for changes"),
      h("label", { for: "note", class: "quiet small" }, "A new run starts from this result."), note,
      h("div", { class: "acts" }, actButton(changes, () => {
        const text = note.value.trim();
        if (!text) { note.focus(); tell("Say what should be different first."); return null; }
        return { run: run.id, goal: text };
      }, { then: () => { delete draft.notes[run.id]; location.hash = "#"; } })),
    ],
    h("h2", {}, "What happened"),
    h("ol", { class: "list" }, [...(run.current?.journal || []), ...run.journal]
      .sort((a, b) => b.at - a.at || b.seq - a.seq).slice(0, 40)
      .map((s) => h("li", { class: "row" }, h("span", {}, clean(s.summary)),
        h("span", { class: "under" }, h("span", { class: "time" }, ago(s.at)))))),
  ];
}

// One block for each file of a patch.
function split(patch) {
  const files = [];
  for (const line of patch.split("\n")) {
    if (line.startsWith("diff --git ")) files.push({ name: line.slice(11), lines: [], plus: 0, minus: 0, body: false });
    const f = files.at(-1);
    if (!f) continue;
    if (line.startsWith("@@")) f.body = true;
    if (!f.body) {
      if (line.startsWith("+++ b/")) f.name = line.slice(6);
      else if (line.startsWith("--- a/")) f.name = line.slice(6);
      continue;
    }
    if (line.startsWith("+")) f.plus++;
    if (line.startsWith("-")) f.minus++;
    f.lines.push(line);
  }
  return files;
}

let wrapped = true;
function changeScreen(e) {
  const files = split(e.patch);
  const few = files.length <= 4;
  const body = h("div", { class: wrapped ? "wrap" : "" }, files.map((f) => {
    const pre = h("pre", { tabindex: "0", "aria-label": `Changes in ${clean(f.name)}` });
    let drawn = false;
    const draw = () => {
      if (drawn) return;
      drawn = true;
      pre.append(...f.lines.slice(0, 3000).map((l) => h("span", {
        class: l.startsWith("@@") ? "hunk" : l[0] === "+" ? "add" : l[0] === "-" ? "cut" : "",
      }, clean(l) || " ")));
      if (f.lines.length > 3000) pre.append(h("span", { class: "hunk" }, "The rest is on the computer."));
    };
    const open = few && f.lines.length < 400;
    if (open) draw();
    return h("details", { open, ontoggle: draw },
      h("summary", {}, clean(f.name), " ", h("span", { class: "plus" }, `+${f.plus}`), " ", h("span", { class: "minus" }, `−${f.minus}`)), pre);
  }));
  const SAID = { accept: "accepted", reject: "rejected" };
  return [
    back(`#run/${e.run}`, "‹ The run"),
    title(e.state === "verified" ? "The change" : "What was tried"),
    h("p", { class: "quiet" }, clean(e.goal)),
    e.opinions.length > 0 && [h("h2", {}, "Reviews"), h("ul", { class: "list" }, e.opinions.map((o) => h("li", { class: "row" },
      h("strong", {}, `${clean(o.by)} ${SAID[o.verdict] || o.verdict} change ${o.attempt}`),
      o.findings.map((f) => h("p", { class: "small" }, clean(f))))))],
    e.attempts.length > 0 && [h("h2", {}, "Attempts"), h("ol", { class: "list" }, e.attempts.map((a) => h("li", { class: "row" },
      h("span", {}, clean(a.summary)),
      h("p", { class: "small quiet" }, `${clean(a.by)} · ${clean(a.reason || a.standing)}`))))],
    e.sights.length > 0 && [h("h2", {}, "Pages before and after"), h("ul", { class: "list" }, e.sights.map((s) => h("li", { class: "row" },
      h("p", {}, clean(s.say)),
      s.fault && h("p", { class: "small bad" }, clean(s.fault)),
      (s.state !== "same" || s.fault) && h("div", { class: "pair" }, ["before", "after"].map((side) => s[side] && h("figure", {},
        h("figcaption", { class: "small quiet" }, side === "before" ? "Before" : "After"),
        h("img", { loading: "lazy", src: `/api/picture?run=${e.run}&sha=${s[side]}`, alt: `The page ${clean(s.page)} ${side} the change` })))))))],
    files.length > 0 && [
      h("h2", {}, many(files.length, "file", "files")),
      h("label", { class: "tick" }, h("input", { type: "checkbox", checked: wrapped, onchange: (ev) => {
        wrapped = ev.target.checked;
        body.classList.toggle("wrap", wrapped);
      } }), "Wrap long lines"),
      body,
      e.cut && h("p", { class: "note" }, "This change is too long for a phone. Read the rest on the computer."),
    ],
  ];
}

// ---- Alerts.

const canPush = () => "serviceWorker" in navigator && "PushManager" in window && "Notification" in window;
const isPhoneApp = () => matchMedia("(display-mode: standalone)").matches || navigator.standalone === true;
const isApple = () => /iPhone|iPad|iPod/.test(navigator.userAgent) || (navigator.platform === "MacIntel" && navigator.maxTouchPoints > 1);
const raw = (text) => Uint8Array.from(atob(text.replace(/-/g, "+").replace(/_/g, "/")), (c) => c.charCodeAt(0));

async function alerts(on, names) {
  if (!on) {
    const reg = await navigator.serviceWorker?.getRegistration();
    await (await reg?.pushManager.getSubscription())?.unsubscribe();
    await call("/api/alerts", null);
    return;
  }
  if ((await Notification.requestPermission()) !== "granted") {
    throw new Refused(0, "This browser does not let Formation show alerts. Allow notifications for this page in its settings.");
  }
  const reg = await navigator.serviceWorker.ready;
  const options = { userVisibleOnly: true, applicationServerKey: raw(me.key) };
  let sub;
  try {
    sub = await reg.pushManager.subscribe(options);
  } catch {
    // One made for an earlier key stands in the way.
    await (await reg.pushManager.getSubscription())?.unsubscribe();
    sub = await reg.pushManager.subscribe(options);
  }
  const { endpoint, keys } = sub.toJSON();
  await call("/api/alerts", { endpoint, p256dh: keys.p256dh, auth: keys.auth, names });
}

function settings() {
  const on = !!me.alerts;
  const set = (wanted, names) => async (e) => {
    e.target.disabled = true;
    try {
      await alerts(wanted, names);
      tell(wanted ? "Alerts are on." : "Alerts are off.");
    } catch (err) {
      tell(err instanceof Refused ? err.message : "This browser's push service did not answer. Try again.");
    }
    me = await call("/api/me").catch(() => me);
    render();
  };
  return [
    back(), title("Settings"),
    h("h2", {}, "Alerts"),
    canPush()
      ? [
        h("p", {}, on ? "This device is told when a run needs you, when a result is ready and when one ends without a result." : "Be told when a run needs you, when a result is ready and when one ends without a result."),
        on && h("label", { class: "tick" }, h("input", { type: "checkbox", checked: me.alerts.names, onchange: set(true, !me.alerts.names) }),
          "Name the project and goal. They then show on a locked screen."),
        h("div", { class: "acts" },
          h("button", { type: "button", class: on ? "" : "main", onclick: set(!on, false) }, on ? "Turn alerts off" : "Turn alerts on"),
          on && h("button", { type: "button", onclick: async () => {
            try {
              tell((await call("/api/alerts/test", {})).say);
            } catch (err) {
              tell(err instanceof Refused ? err.message : "No connection.");
            }
          } }, "Send a test")),
        h("p", { class: "quiet small" }, "Alerts come through the push service of this browser's maker. Their words are encrypted for this device."),
      ]
      : h("p", {}, isApple() && !isPhoneApp()
        ? "On an iPhone or iPad, alerts need the Home Screen app. Choose Share, then Add to Home Screen, and open Formation from there."
        : "This browser cannot show alerts from a page."),
    h("h2", {}, "This device"),
    h("p", {}, `${clean(me.name)}${me.read_only ? ", which only looks" : ""}. Formation ${me.version} on ${clean(me.computer)}.`),
    h("p", { class: "quiet small" }, "It has to pair again after 30 days without a visit."),
    h("div", { class: "acts" }, h("button", { type: "button", class: "grave", onclick: async () => {
      if (!(await confirm("Unpair this device", "Unpair this device? It needs a new code to come back.", "Unpair", { grave: true }))) return;
      try {
        await call("/api/forget", {});
        (await navigator.serviceWorker?.getRegistration())?.unregister();
        start();
      } catch {
        tell("No connection. This device is still paired.");
      }
    } }, "Unpair this device")),
  ];
}

// ---- Pairing.

function deviceName() {
  const ua = navigator.userAgent;
  const kind = /iPhone/.test(ua) ? "iPhone" : isApple() ? "iPad" : /Android/.test(ua) ? "Android" : /Mac/.test(ua) ? "Mac" : /Windows/.test(ua) ? "Windows" : /Linux/.test(ua) ? "Linux" : "Browser";
  const browser = /Edg\//.test(ua) ? "Edge" : /Firefox|FxiOS/.test(ua) ? "Firefox" : /Chrome|CriOS/.test(ua) ? "Chrome" : /Safari/.test(ua) ? "Safari" : "";
  return isPhoneApp() ? `${kind} app` : `${kind} ${browser}`.trim();
}

let offered = "";
function pairing() {
  const code = h("input", {
    type: "text", id: "code", class: "code", autocomplete: "off", autocapitalize: "characters", spellcheck: "false",
    maxlength: "12", placeholder: "ABCD-EFGH", required: true,
  });
  code.value = offered;
  const name = h("input", { type: "text", id: "name", maxlength: "40", autocomplete: "off" });
  name.value = deviceName();
  const button = h("button", { class: "main", type: "submit" }, "Pair");
  const first = isApple() && !isPhoneApp();
  return [
    title("Pair this device"),
    h("p", {}, "Run ", h("code", {}, "formation phone pair"), " on your computer and type the code it shows."),
    first && h("div", { class: "note" },
      h("p", {}, "For alerts on an iPhone or iPad, first choose Share, then Add to Home Screen. Open Formation from there and type the code in the app."),
      offered && h("p", {}, "The code is ", h("strong", {}, clean(offered)), ". It works once."),
      h("p", {}, "You can also pair this browser now, without alerts.")),
    h("form", {
      onsubmit: async (e) => {
        e.preventDefault();
        button.disabled = true;
        try {
          await call("/api/pair", { code: code.value, name: name.value });
          offered = "";
          await start();
        } catch (err) {
          tell(err instanceof Refused ? err.message : "No connection.");
        }
        button.disabled = false;
      },
    },
      h("label", { for: "code" }, "Code"), code,
      h("label", { for: "name" }, "Name of this device"), name,
      h("div", { class: "acts" }, button)),
  ];
}

// ---- Showing the right screen.

let drawing = 0;
let last = "";
async function render() {
  const turn = ++drawing;
  const place = location.hash;
  const [where, id = ""] = place.slice(1).split("/");
  let screen;
  try {
    if (!me) screen = pairing();
    else if (!board) screen = [title("Formation"), h("p", { class: "quiet" }, "Loading…")];
    else if (where === "run" && /^[0-9a-f]{32}$/.test(id)) screen = runScreen(await call(`/api/run?run=${id}`));
    else if (where === "change" && /^[0-9a-f]{32}$/.test(id)) {
      // A finished change stays as it is, so nothing folds up while it is read.
      if (place === last) return;
      screen = changeScreen(await call(`/api/evidence?run=${id}`));
    } else if (where === "new") screen = fresh();
    else if (where === "settings") screen = settings();
    else screen = home();
  } catch (e) {
    if (e instanceof Refused && e.status === 401) return start();
    if (!(e instanceof Refused)) {
      away("No connection to your computer. Trying again…");
      if (place === last) return;
    }
    screen = [back(), title("This cannot be shown"), h("p", {}, e instanceof Refused ? clean(e.message) : "There is no connection to your computer now.")];
  }
  if (turn !== drawing) return;
  const moved = place !== last;
  // Somebody who is typing keeps their place.
  const at = document.activeElement;
  const typing = !moved && at?.id && main.contains(at) && { id: at.id, from: at.selectionStart, to: at.selectionEnd };
  if (!moved && at?.tagName === "TEXTAREA" && !at.id) return;
  const y = scrollY;
  main.replaceChildren(...[screen].flat(Infinity).filter((x) => x));
  last = place;
  document.title = `${main.querySelector("h1")?.textContent.slice(0, 60) || "Formation"}`;
  if (typing) {
    const same = document.getElementById(typing.id);
    same?.focus({ preventScroll: true });
    if (same && typing.from != null && "setSelectionRange" in same && same.tagName !== "SELECT") same.setSelectionRange(typing.from, typing.to);
  }
  if (moved) {
    scrollTo(0, 0);
    main.querySelector("h1")?.focus({ preventScroll: true });
  } else scrollTo(0, y);
}

// Ask for what changed, one question at a time, while the page is in view.
let listening = null;
async function listen() {
  listening?.abort();
  const mine = (listening = new AbortController());
  let pause = 1000;
  while (!mine.signal.aborted && me) {
    if (document.hidden) return;
    try {
      const now = await call(`/api/board?after=${version}`, undefined, mine.signal);
      if (mine.signal.aborted) return;
      away("");
      pause = 1000;
      const changed = now.version !== version || !board;
      ({ version, board } = now);
      // A question on the screen stays as it was read.
      if (changed && !dialog.open) await render();
    } catch (e) {
      if (mine.signal.aborted) return;
      if (e instanceof Refused && e.status === 401) return start();
      away(e instanceof Refused ? clean(e.message) : "No connection to your computer. Trying again…");
      await new Promise((r) => setTimeout(r, pause));
      pause = Math.min(pause * 2, 20000);
    }
  }
}

async function start() {
  listening?.abort();
  dialog.open && dialog.close();
  [me, board, version, last] = [null, null, 0, ""];
  try {
    me = await call("/api/me");
    away("");
  } catch (e) {
    if (!(e instanceof Refused) || e.status !== 401) {
      away(e instanceof Refused ? clean(e.message) : "No connection to your computer. Trying again…");
      setTimeout(start, 4000);
      return;
    }
  }
  await render();
  if (me) listen();
}

// A link from the computer brings a code after the #, which no server sees.
// It leaves the address bar at once.
function takeCode() {
  const code = /^#pair=([A-Za-z0-9-]{8,12})$/.exec(location.hash)?.[1];
  if (!code) return;
  offered = code.toUpperCase();
  history.replaceState(null, "", "/");
}

addEventListener("hashchange", () => {
  takeCode();
  render();
});
document.addEventListener("visibilitychange", () => {
  if (!document.hidden && me) listen();
});
addEventListener("online", () => (me ? listen() : start()));
if ("serviceWorker" in navigator) {
  navigator.serviceWorker.register("/worker.js").catch(() => {});
  navigator.serviceWorker.addEventListener("message", (e) => {
    if (typeof e.data?.open === "string") location.hash = e.data.open || "#";
  });
}
takeCode();
start();
