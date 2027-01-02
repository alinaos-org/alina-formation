# 52 · Use Formation from your phone

See what Formation is doing, start a goal, approve its parts, read a change, put it on a branch or stop it, from any phone or browser of your own. Your computer does the work. The phone shows a page that your computer serves, so there is no app to install, no Formation account and no server of ours in between.

<p>
  <img src="previews/phone-home.png" width="240" alt="The overview on a phone, with a result that is ready">
  <img src="previews/phone-result.png" width="240" alt="A finished run with its checks before and after the change">
  <img src="previews/phone-change.png" width="240" alt="The change, line by line">
</p>

## Turn it on

```sh
formation phone on
```

This starts the page on your computer and with every sign-in. It listens on that computer only. To let your phone in, Formation offers [Tailscale](https://tailscale.com/), if you have it on both. It shows the command it would run and asks first. Only devices in your own tailnet can then open the page, over HTTPS.

Your tailnet needs HTTPS certificates, which you turn on once on the DNS page of Tailscale's admin console. The name of your computer then appears in the [public list of certificates](https://tailscale.com/kb/1153/enabling-https). If your account may not change what Tailscale serves, Formation prints the command for you to run.

| Without Tailscale | |
|---|---|
| Your own HTTPS address | Let your proxy lead to `http://127.0.0.1:4717` and keep the `Host` header. Then `formation phone on --address https://NAME`. The address must be reachable only by people you trust |
| A browser on another computer | `ssh -L 4717:localhost:4717 COMPUTER`, then open `http://localhost:4717` |
| Only this computer | `formation phone on --local` |

## Pair a phone

```sh
formation phone pair
```

Scan the code in the terminal, or open the address and type the eight letters. A code works once, for ten minutes. Five wrong ones close it.

**On an iPhone or iPad,** open the address, choose **Share**, then **Add to Home Screen**. Open Formation from there and type the code in the app. Alerts reach only that app, and it does not share its sign-in with Safari.

`formation phone pair --read-only` pairs a device that sees everything and changes nothing. `formation phone` lists your devices and `formation phone forget DEVICE` takes one back at once. A device that stays away for 30 days has to pair again.

## Let a project take new goals

A paired phone can read, approve, go on, deliver and stop from the start. Starting a **new** goal also needs to know whom to ask and how much they may use. You decide that once for each project, at your computer.

```sh
formation phone goals on --project calculator --requests 12 --daily 4
```

It shows who answers, who reviews and where your project's text goes, and asks. This is the same arrangement that private [voice and glasses sessions](48-project-controls.md#development-runs) use, so it also lets those start goals. `formation phone goals off` takes it back.

To show what is wrong, choose **Pictures and text files** and take a photo or choose a screenshot. The phone makes it smaller and sends it to your computer, which [removes the location](49-development-workbench.md#give-a-goal-pictures-and-files) and lists it with the models it will go to. Nothing goes to a model before you say yes.

## Alerts

Turn them on under **Settings** on the phone. It then hears when a run needs you, when a result is ready and when a run ended without one. An alert says only how many, because a locked screen shows it. You can have it name the project and goal.

Alerts travel through the push service of the browser's maker: Apple, Google, Mozilla or Microsoft. Their words are encrypted for your phone, so that service learns only when something was sent, and how long it was. Nothing is sent unless you turn alerts on.

## What a phone can and cannot do

| It can | It cannot |
|---|---|
| Read runs, checks, reviews, parts, racing models and changes | Allow checks, or link a project |
| Start a goal now or at a time today or tomorrow, with pictures or text files, and ask for changes, where you arranged that | Choose models, or raise a limit |
| Change, leave out and start proposed parts | Turn on an API account or see a key |
| Go on with a run, or stop it | Remove a run |
| Put a result on a branch, take that back, bring it up to date | Push, merge or change your files |
| Start and stop the queue, and do repeated work now | Change background work or other computers |
| See [what GitHub may start](49-development-workbench.md#start-goals-from-github) and what holds it up | Turn that on or off. Labelling an issue works from the GitHub app |

Each step shows what it does and waits for your yes. If the run moved on since you read it, the step is refused and you look again. If the connection drops, the page asks whether your request arrived and never does it twice. Once it cannot tell, it says so.

Work goes on when you close the page, lose the connection or restart the page.

## Turn it off

```sh
formation phone off
```

This ends the page, closes what Formation opened in Tailscale and forgets every device. It changes nothing else that Tailscale serves.

## If something does not work

| What you see | What to do |
|---|---|
| "This address is not one Formation knows" | Open the address that `formation phone` shows. With your own proxy, name it with `--address` and keep the `Host` header |
| The phone cannot open the address | Is Tailscale connected on the phone? Your computer has to be awake |
| "The program it starts is gone" | Run `formation phone on` again after an upgrade from a folder that no longer exists |
| No alerts on an iPhone | Open Formation from the Home Screen and turn them on there |
| The page is on and does not answer | `journalctl --user -u formation-phone` says why |

## How it is kept safe

* **Nothing but your computer is trusted.** The page's program, `formation-phone`, listens on `127.0.0.1`. It is a separate program, so the worker that holds your library still opens no port.
* **A device holds a random secret** in a cookie that scripts cannot read. Your computer keeps only its digest.
* **Requests are checked** for the address they came through, the page they came from and the device. Anything from Tailscale Funnel, which is open to the whole internet, is refused.
* **A phone sends one of a few named requests.** It cannot send a command of its own. The computer makes the real request, with the limits you set there.
* **Goals, model answers and file names are shown as text only.** The page loads nothing from anywhere else.

Whoever holds an unlocked, paired phone can do what the left column above says. Forget a lost phone at your computer. [ADR 108](adr/108-a-page-for-the-phone.md) has the reasons.

**Tested** in Chromium at the size of a phone, with stand-ins for Tailscale and the push service. Not yet tested on a real iPhone or Android phone.
