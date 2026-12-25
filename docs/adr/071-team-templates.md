# ADR 071 · Start with an editable team

**2026-12-23 · Accepted for the Linux preview · B11, B14**

## Decision

Offer a project-independent gallery of [team templates](../42-develop.md#start-with-a-team-template) in the GPUI desktop. Keep Engineering as the initial three-role definition. Include four [portable examples](../../desktop/gpui/src/develop/teams) in the package. Parse them with the same strict reader as an imported team. Store no model credentials, machine paths, approval, quota facts or execution behavior. Instructions express a desired outcome. The worker and selected adapter retain responsibility for delivery controls.

Open the preview locally without checking a command, account or model. Show each role, tool, delivery method for manual recipients, instructions and expected output. The current project and written task remain in place. Cancel leaves the current team and recipients unchanged. Applying a template loads an editable team without a saved parent, selects the first role and clears extra recipients, the exact local model, suggestion attribution and prior checks. Replacing unsaved role edits or a custom unsaved copy requires a separate confirmation for the selected template. Switching templates resets that confirmation. Saving an independent team requires its own action and distinct name in the active project.

Preserve the first three direct role shortcuts and the existing return to chats. Support cycling through all eight roles from the brief or team settings. Keep the accessible application identity stable when entering Develop. Each panel can announce the current activity under the same application.

## Alternatives and consequences

Copying a JSON example into the desktop works but makes an initial team harder to discover. Detecting installed tools at startup cannot establish availability or billing. Automatic selection might contact accounts or replace a user preference. Bundled examples add a small maintenance cost and provide a predictable starting point even with no connected accounts. [An external role](064-manual-developer-tools.md) still requires manual copy. [Grok Build](058-managed-mac.md) in a template cannot start a Mac. A [role suggestion](069-role-suggestions.md) remains a separate choice.

## Evidence

[Desktop tests](../../scripts/check_team_templates_ui.py) exercise cancellation, changed selection, unsaved replacement, versioned saving, restoration and all eight role positions with synthetic clients. [Keyboard and Orca checks](../../scripts/check_develop_a11y.py) cover gallery names and role changes. On an earlier build, the focused review appeared on AT-SPI while Orca announced only the new application. [The comparison exercise](../../scripts/check_pair_a11y.py) now checks both the focused object and the actual speech output on the private bus.

## Reversal trigger

Withdraw a template if it can imply eligibility, lose existing edits without confirmation, grant access or trigger a client during inspection. Reconsider bundling if a separate, verified import source can offer equivalent offline behavior and integrity.
