# 089 · A designed window with a choice of appearance

**Date:** 2026-12-27 · **Status:** implemented in Linux preview

## Context

The owner said the window looked as if a model had made it, and asked for a design at the level of popular tools with options for appearance. A review of the pages agreed. Every page used mint on blue-grey, rounded cards around everything, captions in capitals, numbered tags and shortcut text inside buttons. Development runs opened in a second window with its own navigation. Colours were written as numbers in 36 files, so no theme was possible.

ALINA compared the published design notes and product pages of [Linear](https://linear.app/now/behind-the-latest-design-refresh), [Zed](https://zed.dev/), [Cursor](https://cursor.com/) and [Conductor](https://www.conductor.build/), read on 2026-12-27. What they share: neutral greys, one restrained accent, a navigation column quieter than the content, few dividers, small plain icons, sentence case, and dense consistent rows. Linear also [describes](https://linear.app/now/how-we-redesigned-the-linear-ui) making a theme from a base colour, an accent and a contrast value in a perceptual colour space.

## Decision

* **Views name roles, not colours.** A role is for example body text, a raised surface, focus or a warning. The theme gives each role its value.
* **Themes are generated.** Each has ten seed colours. The rest is derived in Oklab and adjusted until text and controls reach set contrast ratios. This also holds for themes that owners write.
* **Appearance is a page and a file.** It offers 22 themes, following the system, an accent, contrast, density, corners, text size from 90 to 175%, fonts and shortcut hints. Choices are in `~/.config/formation/appearance.json` and themes in `~/.config/formation/themes/`, so both can be changed without a display.
* **One window.** One navigation column leads to every page and can shrink to icons. Runs are a page of the main window. Private voice and glasses controls stay separate, because switching windows locks them.
* **Home starts with the work.** It asks what to improve and carries the words to the run's settings. It starts nothing.
* **F1 opens a list of places and actions** that can be searched by name.
* **Fonts and icons are packaged.** Inter (as Formation Sans) and JetBrains Mono carry the Open Font License. The icons were drawn for Formation. Nothing is fetched.
* **Window checks press controls by accessible name.** A layout change then cannot break them, and a control without a name fails.

## Alternatives

* **Copy one product.** It would be quicker and leave Formation with someone else's identity.
* **Change only the colours.** The second window, the cards and the captions caused as much of the impression.
* **Offer free choice of every colour.** Most combinations are unreadable. Ten seeds with enforced contrast give freedom without that.
* **Keep runs in a second window.** It allowed two views side by side. It also doubled the navigation and hid the main feature.

## Consequences

* Every new view has to use roles. A raw colour is acceptable only for a brand's own artwork.
* Some themes are based on well-known community palettes. Contrast correction can move a colour away from the original.
* Two run pages can no longer be open side by side.
* Whether it is beautiful is the owner's judgement. The checks show contrast, names, reachability and layout only.

## Reversal trigger

Return runs to their own window, as an option, if owners need two at once. Reduce the themes if keeping them all readable costs more than the choice is worth.
