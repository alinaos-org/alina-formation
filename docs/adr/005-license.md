# ADR 005 · Strong copyleft for Formation

**Adopted 2026-12-16.** Matt chose open source with the strongest practical copyleft. ALINA selected **AGPL-3.0-only** as the interpretation for Formation. This record covers the project's own material. Dependencies, proprietary runtimes, external services and model weights retain their own terms.

## Why this license

Open-source licenses have different obligations. There is no single strictness ranking. The [Open Source Definition](https://opensource.org/osd) requires freedom to redistribute and use software commercially. A commercial-use ban would conflict with that goal.

Formation may run on a personal desktop today and a remote server later. The [GNU Affero General Public License, version 3](https://opensource.org/license/agpl-3.0) covers distribution and includes a network requirement in section 13. If someone modifies Formation and users interact with that modified version remotely over a network, those users must be prominently offered its corresponding source at no charge. The obligation concerns program source. It does not make users' projects, conversations or credentials public.

Permissive licenses would allow proprietary derivatives. GPLv3 lacks the same network interaction requirement. The [AGPL-3.0-only identifier](https://spdx.org/licenses/AGPL-3.0-only.html) pins the chosen terms to version 3. The example notice in the [unmodified GNU license text](https://www.gnu.org/licenses/agpl-3.0.txt) illustrates another version choice. The root README specifies the terms for Formation.

## Consequences

Keep the [license](../../LICENSE) with releases, preserve third-party notices and make the corresponding source and necessary build materials available as required. Plan a visible source link tied to the deployed revision for networked builds. Check compatibility of linked dependencies and redistribution rights before bundling any provider tool. Prefer supported interfaces to user-installed proprietary clients.

Revisit if Matt's distribution goals change or a material compatibility issue arises. Review rights from contributors before any future relicensing. Publishing a repository, granting a license to project material and sending user content to a processor are separate actions.

All external sources accessed 2026-12-16.
