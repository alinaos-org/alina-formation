# 12 · Workflow engine and visual designer

**Recommendation.** Begin with fixed Single and Parallel run shapes. Add a headless declarative graph after learning from manual handoffs. A canvas edits the same definition the CLI validates and runs. Every execution pins a definition digest and an independently resolved environment manifest.

## Prior art and choices

* [n8n licensing documentation](https://github.com/n8n-io/n8n/blob/master/docs/backend/licensing.md) distinguishes community and enterprise files. Study node configuration, credentials and reusable automation. Avoid assuming permission to embed its engine.
* [ComfyUI API example](https://github.com/comfyorg/comfyui/blob/master/script_examples/basic_api_example.py) shows an exported graph with typed nodes and linked inputs. [PromptExecutor](https://github.com/Comfy-Org/ComfyUI/blob/master/execution.py) separates execution from the editor. Keep semantic and visual state separate while avoiding a second user-maintained execution format.
* [React Flow and Svelte Flow](https://github.com/xyflow/xyflow) offer MIT-licensed node components. The [React instance](https://github.com/xyflow/xyflow/blob/main/packages/react/src/types/instance.ts) exposes serialization. Save its viewport and layout to a separate file keyed by stable node IDs. Never let presentation order dictate execution.
* [Langflow](https://github.com/langflow-ai/langflow) combines visual composition with API and MCP serving. [Dify](https://github.com/langgenius/dify) combines workflows, agents and knowledge, with [additional license conditions](https://github.com/langgenius/dify/blob/main/LICENSE). Both are useful service-design comparisons. [AgentFlow](https://github.com/v1xerunt/AgentFlow) is closer to Formation's coding use case. Test genuine execution parity across surfaces before claiming differentiation.

Sources accessed 2026-12-16. Incorporation requires a version-specific review.

## Illustrative Git file, not an implemented schema

```json
{
  "schema": "formation.workflow/1",
  "id": "compare-requirement",
  "revision": 3,
  "inputs": {"brief": "artifact.text"},
  "limits": {"attempts": 6, "parallel": 2, "seconds": 600, "usdMicros": 500000},
  "nodes": [
    {"id": "a", "kind": "model", "route": "local", "input": "$brief"},
    {"id": "b", "kind": "model", "route": "cloud", "input": "$brief"},
    {"id": "pair", "kind": "merge", "strategy": "all", "inputs": ["a.text", "b.text"]},
    {"id": "check", "kind": "review", "role": "reviewer", "input": "pair.bundle"},
    {"id": "accept", "kind": "approval", "input": "check.report"}
  ],
  "outputs": {"decision": "accept.decision"}
}
```

The caller binds local route names, roles, policies and secrets outside Git. Before any cloud dispatch check the active disclosure policy. Standing permission for the selected provider can satisfy this check. If a reviewer needs the paired answers too, its approved input includes their immutable references. The decision records acceptance or rejection and never grants shell authority.

## Compilation and run rules

1. Parse bounded JSON. Reject duplicate keys, unknown required versions, missing references, path escapes, duplicate IDs, incompatible ports, unbound variables, unbounded recursion, impossible limits and undeclared secrets. Migrate only into a new reviewable revision. Hash canonical semantics with a versioned normalization rule.
2. Expand pinned subworkflows with namespaced IDs and inherited upper bounds. Validate each possible path. Use an acyclic dependency graph with explicit bounded repeat nodes enclosing their own graph. Ban general embedded JavaScript, shell expressions and runtime code generation.
3. Compute a worst-case envelope for parallel branches, retries, loop counts and reviewer charges. Require explicit progress predicates for repeats and a global deadline. Static validation and a dry run produce a plan, disclosure list and unresolved bindings with no dispatch.
4. Derive ready nodes from committed inputs. Materialize each output as an immutable artifact typed by schema. Branch predicates operate on validated enums or scalar comparisons. An invalid predicate goes to a typed error port. Never treat a free-form “yes” as human consent.
5. Join **all** requires every selected predecessor. **Quorum** records missing inputs and permits only explicitly optional failures. **First valid** cancels unnecessary work and retains late usage. Deterministic merge preserves declared input order. A generative merge is a distinct priced model node.
6. Persist each transition and external intent before execution. Checkpoint at node boundaries. On resume verify digests, policy, deadlines and side effects. A retry gets a new attempt ID. Cache pure transformations by version, parameters and input digests within one authorized scope. Do not cache mutable tool reads, approvals or paid generations as deterministic computations.

| Node family | Inputs and output | Hard boundary |
|---|---|---|
| Prompt, transform, validate | Typed variables or artifact to text, converted artifact or structured verdict | Pure, bounded, isolated transforms |
| Model, agent, review | Snapshot to answer, proposal or rubric report | Route and tool grants rechecked |
| Tool, approval | Canonical action to receipt or user decision | No implicit approval, no reusable nonce |
| Branch, parallel, merge | Predicate or ordered edges to selected outputs | Explicit skip and failure semantics |
| Repeat, error handler, subworkflow | Versioned graph and typed error to result or escalation | Parent limits always dominate |

## Editor and CLI acceptance

[Monitorless clients](47-monitorless-computing.md) address a step by a stable reference and the current graph revision. Support finding a blocker, explaining a dependency, changing a condition, checking the plan and stopping a run without seeing the canvas. Clarify duplicate names and reject stale changes. Compare the resulting graph, receipts and effects across clients using the same inputs.

The canvas offers keyboard node insertion, typed port hints, visible invalid paths, nesting, run overlays and a synchronized list editor. Side panel shows inputs, outputs, cost, permissions and effects for the selected version. Live edits fork, never mutate an active graph. Proposed CLI verbs are validate, plan, run, inspect, resume and cancel. Headless approval parks the run and supplies an opaque approval ID. A deterministic fake clock and fixtures must yield identical semantic digests, events and output hashes from desktop and CLI. Real-provider equivalence means matching requests and policy, not identical generated text.
