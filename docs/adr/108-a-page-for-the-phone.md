# 108 · A page for the phone

**Date:** 2026-12-31 · **Status:** implemented in Linux preview. Follows [075](075-monitorless-computing.md), [085](085-new-goals-from-a-session.md), [091](091-command-line.md) and [094](094-another-computer.md)

## Context

The owner wants to use Formation away from the computer: see runs, start one, approve and be told. [T3 Code](https://raw.githubusercontent.com/pingdotgg/t3code/main/docs/user/remote-access.md) offers this with a hosted relay and account, or by pairing over a local network or Tailscale. Its alerts need the relay. Formation has no account and no server, and ADR 094 promised that Formation opens nothing on a network by itself.

## Decision

* **A web page, served by the owner's computer.** `formation-phone` is a program of its own beside the worker. It listens on loopback only. Something that speaks HTTPS stands in front, by default Tailscale Serve, which the owner confirms after reading the exact command.
* **It adds no rule about runs.** It asks the worker for views, offers what fits them and hands confirmed work to `formation --drive` or the worker. That work runs in its own process group and outlives the page.
* **Devices pair with a code** of eight letters, once, within ten minutes. Five wrong ones close every open code. A device holds a 256-bit secret, and the computer its digest. Devices can be paired only to look.
* **A closed set of requests.** Allowing checks, linking, accounts, models, other computers, background work and removal stay at the computer. New goals use the arrangement of ADR 085, so whom to ask and how much they may use are decided ahead.
* **A confirmation is bound to what was shown.** The computer writes the words and a digest of the run's state, the people asked and the limits. If any of it changed, the step is refused. Each request has a name, so one that is sent again after a lost answer is done once.
* **Alerts use standard Web Push** ([RFC 8291](https://www.rfc-editor.org/rfc/rfc8291), [RFC 8292](https://www.rfc-editor.org/rfc/rfc8292)) straight from the computer to the browser maker's service. Only known services are ever contacted. An alert says counts, and names only if the owner of that device wants them.
* **Funnel is refused.** Tailscale marks [requests from the open internet](https://github.com/tailscale/tailscale/blob/main/ipn/ipnlocal/serve.go), and none of them is answered.

## Alternatives

* **A native app.** It needs two stores, a signing identity and a push relay that we would run. The page gives alerts on [iOS 16.4 and later](https://webkit.org/blog/13878/web-push-for-web-apps-on-ios-and-ipados/) once it is on the Home Screen.
* **A hosted relay.** It works anywhere without Tailscale. It also adds an account, a server that sees who works when, and a target that reaches every user's computer.
* **Listen on the local network.** A browser keeps a secure cookie and allows alerts only over HTTPS, and everybody on that network could try to pair.
* **Serve from the worker.** The program that holds the library would then also read requests from a network.
* **A web framework.** The page needs one request for each connection, a handful of addresses and strict limits. That is about 250 lines with a known parser, and every dependency here is already in the worker.
* **Trust Tailscale's identity headers instead of pairing.** Another program on the computer can send the same headers to loopback, and other ways in have none.

## Consequences

Phones, tablets and any browser work, also for somebody who cannot use the desktop. Whoever holds an unlocked paired phone can start and approve work inside the limits, so forgetting a device has to be quick. The name of the computer appears in public certificate logs when Tailscale gets its certificate. Arranging goals for a phone also allows voice and glasses sessions, because the limits belong to the project and not to the device.

A phone without Tailscale or an own address cannot reach the page. That is the price of no relay.

**Reversal trigger:** a request that acts without a paired device or beyond what was confirmed, or owners who cannot use it because Tailscale is out of reach for them.

## Evidence

[`check_phone.py`](../../scripts/check_phone.py) drives a private Chromium at the size of a phone and tries by hand what a page never would. Node's own cryptography opens the alerts. The sealing also reproduces the example in RFC 8291. Sources were read on 2026-12-31. No real phone, tailnet or push service was used.
