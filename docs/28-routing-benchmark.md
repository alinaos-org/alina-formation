# 28 · Routing benchmark

**2026-12-22 · Offline Linux run · [Decision](adr/032-routing-preferences.md)**

How often does the router recognize the work requested, and does it select the expected eligible model under different allowances? Each prompt runs through the actual local task detector and Rust ranker. No prompt goes to a model. The benchmark measures selection and abstention. It cannot measure answer quality, actual quota consumed, speed or provider billing behavior.

## Method

The [48 development prompts](../local/src/router_tasks.tsv) cover coding, writing, research and everyday tasks in equal numbers. These are original examples of real workflows with no private conversations. We ran the previous classifier before tuning, then improved recognition of deliverables, technical tasks and research requests. A [separate 16-prompt set](../local/src/router_challenge.tsv) was written after those edits and scored without further tuning. Both sets were authored here. The smaller set is a useful check for mistakes, with no independent annotators or random sampling.

The [test](../local/src/route_benchmark.rs) crosses each task with twelve fixed availability snapshots. Each mode sees 768 cases. The snapshots are independent, with no attempt to predict the cost of future turns. Codex and Gemini report remaining percentages. Claude has no verified authorization for automatic use. The personal reserve is 5%. The scenarios include close margins in each direction, two large imbalances, a tie, both at reserve, exhaustion, Codex credits, a paused Gemini profile, a consumed Codex daily cap, unknown Codex allowance with Gemini credits blocked, and missing Ollama.

For each case we compare the result with the expected selection for the human-readable task label and mode, including deliberate refusal. Eligibility is checked separately. The test also feeds the reference label directly to the ranker to separate classification mistakes from ranking failures. When only one provider qualifies or both are blocked, a wrong label can still produce a correct route.

## Results

The original classifier recognized 27/48 development tasks and 9/16 additional tasks. The revised classifier recognized 48/48 and 13/16 respectively. Treat the development result as in-sample. The three additional misses were a pagination bug, softening the tone of a memo and a request for public datasets. All three defaulted to General. The user can correct the category in the preview.

| Mode | Development agreement | Additional agreement | Ineligible selections | Lower allowance chosen | Withheld |
|---|---:|---:|---:|---:|---:|
| Original classifier and balanced ranking | 549/576 | 187/192 | 0 | 26/256 | 256 |
| Balanced | 576/576 | 189/192 | 0 | 30/256 | 256 |
| Task first | 576/576 | 187/192 | 0 | 60/256 | 256 |
| Most allowance | 576/576 | 192/192 | 0 | 0/256 | 256 |
| Local only | 576/576 | 192/192 | 0 | — | 64 |

The last three columns span both prompt sets. Four of twelve scenarios have two eligible clients with unequal remaining percentages, giving 256 opportunities to choose the lower one. Local only never checks subscriptions and withholds only when Ollama is unavailable. Most allowance and Local only ignore task type by design. Their perfect agreement says nothing about classification or model quality.

**Recommendation.** Keep Balanced as the default. Task first chose the scarcer subscription twice as often. Choose Most allowance when preserving scarce windows matters, or Local only to avoid all subscription checks during auto routing. Relative percentages alone cannot establish absolute capacity.

## Reproduce

From the checkout with the local Rust dependencies cached, run the following command.

```sh
cargo test --manifest-path local/Cargo.toml --locked --offline benchmark::workload -- --nocapture
```

The test preserves the original detector for paired comparisons. Run the [packaged checks](../README.md#verify-the-preview) separately to exercise synthetic client probes, user confirmation, stale choices and actual dispatch to isolated fixtures.
