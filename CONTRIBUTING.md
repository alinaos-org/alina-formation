# Contributing to Formation

Problems, ideas and pull requests are welcome.

## Report a problem

[Open an issue](https://github.com/alinaos-org/alina-formation/issues/new/choose). The most useful reports name the version (`formation --version`), the system, what you did and what you saw. `formation health` and `formation setup` print most of what is needed. Read their output before you post it, and leave out names, paths and project text that you would not publish.

For a security problem, read [SECURITY.md](SECURITY.md) first.

## Change something

For anything larger than a small fix, open an issue first, so that nobody writes a change that cannot be merged.

1. Read [Working on Formation](AGENTS.md). It holds the rules for people and agents alike, such as keeping a way to use every feature without a screen.
2. Build and test with Rust 1.99.1. These need no account, no model and no Nix:

   ```sh
   cargo test --locked -p formation
   cargo test --locked --manifest-path local/Cargo.toml
   cargo test --locked --manifest-path cli/Cargo.toml
   ```

   The window needs a few system libraries as well. [check.yml](.github/workflows/check.yml) lists them, and every check that a pull request must pass.
3. With Nix, `nix build .` makes the whole application. The [reference](docs/reference.md#verify-the-preview) lists the tests that run on it.
4. Say in the pull request what you ran and what you did not.

Never put credentials, private conversations or other people's data in a test, an issue or a commit.

Contributions are made under the project's license, [AGPL-3.0-only](LICENSE). Changes written with an AI model are fine. You are responsible for what you send.
