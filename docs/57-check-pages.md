# 57 · Check what a page looks like

A change can pass every test and still look wrong. Formation can start your project's own server in the sandbox, open its pages in a browser and take pictures before and after a change. It compares them and says in words what changed, so you can judge the result without a screen.

## Set it up

You need a linked project that serves web pages and Chromium, Chrome, Edge or Brave on this computer.

**In the window,** open **Runs**, press **Ctrl U** and then **Ctrl Shift X**. Read what Formation will run and open, then allow it with **Ctrl Shift U**.

**In a terminal,** go to the project's folder:

```sh
formation checks --pages
```

Formation finds the `dev`, `start`, `preview` or `serve` script of a Node.js project, or a folder with an `index.html`. For anything else, give the command and the port it answers on:

```sh
formation checks --pages --command "python3 app.py" --port 8000 --page / --page /settings
```

| Option | What it does |
|---|---|
| `--page /settings` | Opens this page. Repeat it for each page |
| `--still /` | Opens this page too, and no change may alter how it looks |
| `--size 1280x800` | The size of the window. Without it, 1280 by 800 and 390 by 844 |
| `--port 8000` | The port your server answers on. Formation also sets `PORT` for it |

This adds one check named `pages` beside the checks you allowed before. Its name, command, pages and sizes are shown before you agree.

If you let Formation choose the other checks again later, add this one again too. The new list replaces the old one.

### Use a page before the picture

A page can take up to 20 steps first. Write them in a [runner file](49-development-workbench.md#use-the-runs-page) and load it with `formation checks --file`:

```json
{
  "name": "settings",
  "path": "/settings",
  "steps": [
    { "do": "fill", "on": "Your name", "text": "Ada" },
    { "do": "click", "on": "Save" },
    { "do": "see", "text": "Saved for Ada" }
  ]
}
```

The steps are `click`, `fill`, `press`, `see` and `gone`. `on` is the visible name of a control, or a CSS selector.

## What a run does with it

1. The model that writes the tests can add pages and steps of its own. It can name pages that must stay the same and pages that must look different. This is frozen with the other criteria before the change is written.
2. Formation takes the pictures on the untouched code and again on the change, with the same pages, sizes and steps.
3. The check fails if a page does not open, answers with an error, or a step cannot be done. It also fails if a page that must stay the same does not, or one that must change does not.
4. Any other difference does not decide the result. You see it, and the reviewer reads it.

A picture never makes up for a failed test.

## Read the result

The window shows each changed page before and after, side by side, with the description above them. A page that looks the same gets one line. The [phone page](52-phone.md) shows the same under the change.

```sh
formation show
formation show --pictures ~/Pictures/dark-mode
```

The first prints the descriptions. The second saves the pictures in a folder.

By voice and on glasses, the result card says how many pictures look different, and describes up to three pages. For example:

> Settings at 800 by 600 changed at the top, in less than 1 percent of the picture. It now shows the button “Dark mode”.

The description names what appeared, what is gone, and what moved or changed its colour or size. It is worked out from the two pictures and from what is on the page. No model writes it.

## What the browser can reach

It runs in the same sandbox as your other checks: no network, no home folder and no sign-ins. Its profile is empty and is deleted afterwards, so your own browser is not touched. Pictures stay with the run in Formation's own folder and go when you remove the run.

The clock stands still, chance gives the same numbers and animations are off, so that two pictures of an unchanged page are the same. A page that never stands still is reported as such.

## Limits

* Anything a page loads from the internet is missing from its pictures, such as fonts from another site.
* Up to 24 pictures for each check, and up to 5,000 dots down a long page.
* Small sizes are a narrow window, not a phone. Touch is not tried.
* Your project's own code runs beside the browser. Code that wants to deceive could draw a false picture, as it could fake a test.
* Reviewers get the description and not the pictures.
* A browser from Snap or Flatpak does not start in the sandbox.
* A server that needs a database or another service needs a command that starts it too.
* A folder of plain pages needs `python3`.
* It works on Linux. macOS and Windows are not supported yet.

[Why it works this way](adr/119-check-pages.md)
