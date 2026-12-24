---
name: Bragi
description: Desktop music player built on Tauri v2 + Svelte 5; offline-first, data-sovereign.
---

# Design

Bragi is an ordinary consumer of the public `@poodle64/design-tokens` and `@poodle64/ui` packages. Its near-black dark look, and its light one, are expressed as `--ds-color-*` overrides in `src/app.css` (primary, ring, background, foreground, surface-1..3, muted-foreground, border, destructive), the override point the packages are designed for. No component is forked or vendored; every shadcn-style primitive is imported from `@poodle64/ui/<name>`.

## Colour

The app's Appearance setting (System, Light or Dark) sets the native theme and every window follows it. The dark surface ladder is anchored at `oklch(0.200 0 0)` with the Bragi Blue accent at `oklch(0.647 0.152 257.2)`; `surface-3`, which carries the chosen segment and the popovers, is the lightest step in each theme. The hover/subtle `--accent` token points at the `--p11-accent-bg` translucent-blue tint rather than the package's neutral default, which keeps the blue-glow hover treatment. It is the one deviation from the package's alias mapping, made by redeclaring `--accent` after importing `@poodle64/ui/styles.css`.

## Windows

- **Player** (`main`): the app. Its look is the `--p11-*` token layer (`src/lib/styles/tokens.css`), which sits alongside the shared tokens.
- **MiniPlayer** (`mini`): replaces the player while it is open.
- **Settings** (`settings`, 680 × 580): the shared `SettingsWindow` with five icon tabs, built only from `SettingsGroup` and `SettingsRow`. A setting is one row; a description is one short line, kept for what the label does not say. Its header is sized to the native title bar, so UI scale never applies to it.

The menu bar, the tray menu and the Settings window come from the shared `desktop-shell` crate. A menu item is an action the player already has.

## Typography and radius

Typography uses the system stack (`-apple-system, BlinkMacSystemFont, Inter, Segoe UI, Roboto`) via `src/lib/styles/tokens.css`. Border radius resolves through the package's `--ds-radius-lg` (`0.625rem`).

## Rule

Do not invent values that differ from `@poodle64/design-tokens` without a recorded reason, and do not vendor a private copy of a component the package ships.
