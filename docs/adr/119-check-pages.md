# 119 · Check what a page looks like

**Date:** 2027-01-01 · **Status:** implemented in Linux preview. Extends [080](080-delivery-and-setup.md) and [093](093-real-projects.md)

## Context

Formation's checks saw exit codes and text. A change to a user interface could pass all of them and look wrong. [The comparison with T3 Code](../53-t3-code-comparison.md) names this as a gap. Its agents drive a browser themselves and show pictures, which leaves the judgment to the agent and to an owner with a screen.

## Decision

* **A check, not a tool for the agent.** A granted check can also name a browser, pages, sizes and steps. Formation drives the browser. The model that writes the change never does.
* **Frozen with the criteria.** The author of the tests can add pages and say which must stay the same or must differ. Nobody can change that after the change is known.
* **The same sandbox.** Server and browser run together with no network, home folder or sign-in, and with an empty profile. Formation talks to the browser over two pipes, not over a port that the project could find.
* **Pictures only count against a change.** A broken page, a failed step or a broken promise fails the check. Nothing in a picture can turn a failure into a pass, and the recorded result of the check itself is not rewritten.
* **Words from the pictures, not from a model.** Formation compares the dots and what the page showed, and writes plain sentences. They are the same each time, cost nothing and work by voice.
* **Still pages.** The clock, chance and animations are fixed, and a picture counts once two in a row are equal. A page that keeps moving proves nothing, also not that it stayed the same.
* **The owner's installed browser.** Formation finds one and shows its name before it is allowed. It downloads none.

## Alternatives

* **Playwright as a dependency.** It brings Node.js, its own browsers and its own test runner. The part Formation needs is small, and the browser's own protocol is stable enough for it.
* **Give the agent a browser.** It helps an agent to look around, but the one who wrote the change would also say how it looks.
* **Have a model describe the pictures.** It costs requests, varies, and sends pictures of the project away. It can come later as a second opinion.
* **Fail on any difference.** Most changes to an interface are meant to be seen. Owners would stop reading the failures.
* **Allow a small share of changed dots.** A missing button is less than 1 percent of a page. The share is reported and decides nothing.

## Consequences

The workbench ledger moves to version 19, so an older Formation cannot open it afterwards. Each check can keep up to 24 pictures, removed with the run. Code of the project runs beside the browser and could draw a false picture, as it can fake a test. Content from the internet is missing. Reviewers read the description, because requests to models carry text only.

**Reversal trigger:** a page that reaches the network or the owner's profile, a picture that lets a failed test pass, or unchanged pages that are often reported as changed.

## Evidence

[`check_looks.py`](../../scripts/check_looks.py) runs a real Chromium on a made-up site with a clock, chance, an animation and a page that tries to reach the computer. [`check_looks_ui.py`](../../scripts/check_looks_ui.py) sets the check up and reads the result in the window through its accessibility tree.
