# Assistant artwork

The Linux desktop shows the services you select with their product icons and characters. All names and third-party artwork belong to their respective owners. Their display serves identification only and implies no affiliation or endorsement. The AGPL-3.0-only license for Formation's own code does not grant rights to third-party artwork.

The Nix recipe identifies four unmodified vendor files by their SHA-256 digests. The packaged desktop loads them locally. It makes no web request to draw them. Check vendor terms before redistributing artwork. Build `nix build .#native-without-artwork` to omit the vendor downloads.

* [Meta Muse](https://muse.ai/) · [Hatch](https://muse.ai/images/landing/brand/hatch-avatar-134.webp)
* [Anthropic Claude Duet](https://claude.com/product/claude-duet) · [Duet app mark](https://assets.claude.com/a1dfa29eb8cc8993f5a1b91b2cc420ce3eb24179.svg)
* [OpenAI ChatGPT Dots](https://openai.com/index/introducing-dots/) · [Iggy](https://images.ctfassets.net/8su2tbn87fck/7CWQv0rfN2pMgFb84Q2bC3/f58361d25e71dbaaf21aa91ff1ffa459/poster-iggy.webp)
* [Google Gemini](https://gemini.google.com/) · [Gemini sparkle](https://www.gstatic.com/lamda/images/gemini_sparkle_4g_512_lt_f94943af3be039176192d.png)

[Grok Bot](https://grok.com/product/bot) uses the installed NixOS application's own icon when present. All entries have a local fallback. Artwork checked 2026-12-23.
