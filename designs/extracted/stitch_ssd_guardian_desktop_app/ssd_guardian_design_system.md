---
name: "SSD Guardian"
description: "Dark-first, precision Windows desktop utility design system combining Linear's crisp hierarchy, Arc Browser's layered dark surfaces, and enterprise telemetry clarity."
---

## Overview

SSD Guardian is a serious, professionally engineered Windows desktop utility designed to protect SSD longevity through real-time write monitoring, per-application attribution, and safe, reversible storage optimizations. The interface evokes calm hardware stewardship: deep obsidian-slate surfaces, restrained warm-gold (`#FFE547`) focus accents, muted sage-grey (`#8A9A8F`) secondary indicators, and disciplined data visualization with zero decorative clutter.

Target users—everyday PC users, students, developers, and AI enthusiasts—need immediate clarity on three questions: how healthy their SSD is, how much data is being written, and what can be safely optimized. Every surface, chart, and recommendation prioritizes legibility, scannability, and trust.

## Colors

The palette is strictly dark-first, anchored by `#0C0F14` as the primary canvas background, `#151A22` for elevated cards and sidebars, and `#1B222C` for secondary interactive surfaces and table headers.

- **Primary (`#FFE547`):** Used sparingly for active navigation indicators, primary call-to-action buttons, active protection profile highlights, and primary chart series. Paired with `#141200` (`on-primary`) for high-contrast legibility.
- **Secondary (`#8A9A8F`):** Muted sage-grey for secondary controls, baseline comparison series, and supporting badges.
- **Semantic Status:** Muted emerald green (`#34A876`) for healthy/safe states, warm amber (`#E5A93B`) for caution/user-approved states, and restrained red (`#D9635B`) for critical warnings or destructive confirmations. Never used decoratively.
- **Text Hierarchy:** Off-white (`#F1F4F8`) for primary headings and data values, cool grey (`#9AA4B2`) for secondary labels and descriptions, and muted slate (`#687385`) for tertiary metadata and subtle dividers.

```yaml
colors:
  primary: "#FFE547"
  on-primary: "#141200"
  primary-container: "#2B2710"
  on-primary-container: "#FFE547"
  secondary: "#8A9A8F"
  on-secondary: "#0C0F14"
  secondary-container: "#1F2622"
  on-secondary-container: "#B9C7BD"
  background: "#0C0F14"
  on-background: "#F1F4F8"
  surface: "#0C0F14"
  on-surface: "#F1F4F8"
  surface-elevated: "#151A22"
  on-surface-elevated: "#F1F4F8"
  surface-secondary: "#1B222C"
  on-surface-secondary: "#F1F4F8"
  surface-container-low: "#151A22"
  surface-container: "#1B222C"
  surface-container-high: "#232B38"
  on-surface-variant: "#9AA4B2"
  outline: "#687385"
  outline-variant: "#262E3B"
  success: "#34A876"
  on-success: "#071A12"
  success-container: "#122B20"
  on-success-container: "#7CE0B5"
  warning: "#E5A93B"
  on-warning: "#1C1300"
  warning-container: "#2B2110"
  on-warning-container: "#F6CB77"
  error: "#D9635B"
  on-error: "#1F0806"
  error-container: "#2E1514"
  on-error-container: "#F29C96"
```

## Typography

**Inter** provides crisp geometric legibility across dense telemetry tables, sidebar navigation, and analytical cards. **JetBrains Mono** supports technical identifiers, SMART hex values, firmware versions, and live write-rate counters. All numeric metrics, timestamps, percentages, and table figures use `tabular-nums`.

```yaml
typography:
  display-md:
    fontFamily: "Inter"
    fontSize: 36px
    fontWeight: 600
    lineHeight: 42px
    letterSpacing: -0.75px
  display-md-mobile:
    fontFamily: "Inter"
    fontSize: 28px
    fontWeight: 600
    lineHeight: 34px
    letterSpacing: -0.5px
  headline-lg:
    fontFamily: "Inter"
    fontSize: 24px
    fontWeight: 600
    lineHeight: 32px
    letterSpacing: -0.4px
  headline-md:
    fontFamily: "Inter"
    fontSize: 18px
    fontWeight: 600
    lineHeight: 24px
    letterSpacing: -0.2px
  title-md:
    fontFamily: "Inter"
    fontSize: 15px
    fontWeight: 600
    lineHeight: 20px
    letterSpacing: -0.1px
  body-md:
    fontFamily: "Inter"
    fontSize: 14px
    fontWeight: 400
    lineHeight: 20px
    letterSpacing: 0px
  body-sm:
    fontFamily: "Inter"
    fontSize: 13px
    fontWeight: 400
    lineHeight: 18px
    letterSpacing: 0px
  label-lg:
    fontFamily: "Inter"
    fontSize: 13px
    fontWeight: 500
    lineHeight: 18px
    letterSpacing: 0px
  label-md:
    fontFamily: "Inter"
    fontSize: 12px
    fontWeight: 500
    lineHeight: 16px
    letterSpacing: 0.1px
  label-sm:
    fontFamily: "Inter"
    fontSize: 11px
    fontWeight: 500
    lineHeight: 14px
    letterSpacing: 0.25px
  mono-md:
    fontFamily: "JetBrains Mono"
    fontSize: 13px
    fontWeight: 500
    lineHeight: 18px
    letterSpacing: 0px
  mono-sm:
    fontFamily: "JetBrains Mono"
    fontSize: 11px
    fontWeight: 400
    lineHeight: 16px
    letterSpacing: 0px
```

## Layout & Spacing

Designed for a **1440 × 900** Windows desktop viewport with a persistent **240px** left sidebar, a **60px** top utility bar, and a flexible fluid main content area using CSS Grid (12-column grid with `20px` gutters and `24px` page padding). A 4px base step governs all internal component padding and section spacing.

```yaml
spacing:
  gutter-xs: 4px
  gutter-sm: 8px
  gutter-md: 12px
  gutter-lg: 16px
  gutter-xl: 20px
  page-margin: 24px
  section: 28px
```

## Elevation & Depth

Hierarchy relies on **tonal surface stepping** (`#0C0F14` → `#151A22` → `#1B222C` → `#232B38`) paired with hairline `1px` low-contrast borders (`#262E3B`) rather than heavy drop shadows or excessive glassmorphism. Subtle soft shadows (`0 8px 24px rgba(0, 0, 0, 0.35)`) are reserved for floating modals, confirmation dialogs, and command-palette overlays.

## Shapes

Inspired by Samsung One UI's comfortable spacing and Linear's precision, cards use a `12px` radius, inner panels and inputs use `8px`, and status pills or protection profile badges use `9999px` or `6px`. Avoid overly rounded, cartoonish pill cards.

```yaml
rounded:
  sm: 6px
  DEFAULT: 8px
  md: 12px
  lg: 16px
  full: 9999px
```

## Motion & Micro-interaction

Interactions feel immediate and engineered. Hover states and tab switches settle in `120ms`; modal confirmations and drawer transitions enter smoothly in `200ms`. No decorative pulsing dots or idle animations.

```yaml
motion:
  state-change:
    duration: 120ms
    delay: 0ms
    timingFunction: ease-out
  surface-enter:
    duration: 200ms
    delay: 0ms
    timingFunction: cubic-bezier(0.2, 0, 0, 1)
  surface-exit:
    duration: 140ms
    delay: 0ms
    timingFunction: cubic-bezier(0.3, 0, 1, 1)
```

## Voice & Content Strategy

- **Tone of voice:** Calm, precise, trustworthy, and transparent. Never alarmist, never salesy.
- **Capitalisation:** Sentence case for headings, descriptions, and button labels; Title Case only for proper product/drive names and top-level navigation items.
- **Honesty & Clarity:** Clearly distinguish directly measured telemetry (SMART/NVMe counters) from estimated or inferred attribution. Label endurance projections explicitly as estimates, never guarantees or countdowns.
- **Action Labels:** Specific verb-object labels (`Apply optimization`, `Revert change`, `Inspect process`, `Dismiss`), never vague `OK` or `Submit`.

## Components

Component implementations live as individual HTML sticker sheet files in
`components/`. Each file contains the canonical, styled HTML components with
`<!-- COMPONENT: name -->` comment markers. Read each file before use.

- **Badge** → `@components/badge.html` — `badge-numeric`, `badge-dot`
- **Button** → `@components/button.html` — `button-primary`, `button-icon`, `button-with-icon`
- **Card** → `@components/card.html` — `card-elevated`, `card-action`, `card-interactive`, `card-interactive-2`
- **Table** → `@components/table.html` — `table-standard`, `table-interactive`, `table-selectable`
- **Typography** → `@components/typography.html` — `typography-display`, `typography-body`, `typography-label`
