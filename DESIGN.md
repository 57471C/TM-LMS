---
name: Triple M Learning — Staff LMS & WHS Training Portal
description: Staff-facing WHS induction, training, and compliance LMS aligned with the Triple M Brand Guide (v20250123) and Forklift Operations Console.
colors:
  primary: "#042464"
  primary-dark: "#02163D"
  primary-hover: "#00113C"
  primary-light: "#0D3B8E"
  primary-tint: "#EFF6FF"
  primary-tint-border: "#DBEAFE"
  secondary-silver: "#C0C0C0"
  secondary-light-grey: "#E6E6E6"
  neutral-bg: "#F8FAFC"
  neutral-surface: "#FFFFFF"
  neutral-surface-alt: "#F1F5F9"
  neutral-border: "#CBD5E1"
  neutral-border-subtle: "#E2E8F0"
  text-main: "#0F172A"
  text-secondary: "#475569"
  text-muted: "#64748B"
  text-disabled: "#94A3B8"
  text-inverse: "#FFFFFF"
  status-compliant: "#1E7B34"
  status-compliant-bg: "#E2EFDA"
  status-compliant-border: "#B8DAB0"
  status-warning: "#92400E"
  status-warning-accent: "#C99700"
  status-warning-bg: "#FFFBEB"
  status-warning-border: "#FDE68A"
  status-warning-alert: "#FFE600"
  status-due-soon: "#C2410C"
  status-due-soon-accent: "#E36C0A"
  status-due-soon-bg: "#FFF7ED"
  status-due-soon-border: "#FED7AA"
  status-critical: "#B91C1C"
  status-critical-solid: "#D00000"
  status-critical-hover: "#B00000"
  status-critical-bg: "#FEE2E2"
  status-critical-border: "#FECACA"
  status-info: "#0D3B8E"
  status-info-accent: "#1F6FEB"
  status-info-bg: "#EFF6FF"
  status-info-border: "#BFDBFE"
  status-pending: "#475569"
  status-pending-bg: "#F1F5F9"
  status-pending-border: "#CBD5E1"
typography:
  display:
    fontFamily: "Lexend, \"Segoe UI Variable\", \"Segoe UI\", system-ui, -apple-system, sans-serif"
    fontSize: "28px"
    fontWeight: 700
    lineHeight: "1.2"
    letterSpacing: "-0.02em"
  headline:
    fontFamily: "Lexend, \"Segoe UI Variable\", \"Segoe UI\", system-ui, -apple-system, sans-serif"
    fontSize: "20px"
    fontWeight: 700
    lineHeight: "1.3"
    letterSpacing: "-0.02em"
  title:
    fontFamily: "Lexend, \"Segoe UI Variable\", \"Segoe UI\", system-ui, -apple-system, sans-serif"
    fontSize: "16px"
    fontWeight: 600
    lineHeight: "1.35"
    letterSpacing: "-0.01em"
  body:
    fontFamily: "Inter, \"Segoe UI Variable\", \"Segoe UI\", system-ui, -apple-system, sans-serif"
    fontSize: "16px"
    fontWeight: 400
    lineHeight: "1.6"
  body-compact:
    fontFamily: "Inter, \"Segoe UI Variable\", \"Segoe UI\", system-ui, -apple-system, sans-serif"
    fontSize: "14px"
    fontWeight: 400
    lineHeight: "1.45"
  label:
    fontFamily: "Inter, \"Segoe UI Variable\", \"Segoe UI\", system-ui, -apple-system, sans-serif"
    fontSize: "12px"
    fontWeight: 600
    lineHeight: "1.3"
    letterSpacing: "0.02em"
  label-micro:
    fontFamily: "Inter, \"Segoe UI Variable\", \"Segoe UI\", system-ui, -apple-system, sans-serif"
    fontSize: "11px"
    fontWeight: 600
    lineHeight: "1.2"
    letterSpacing: "0.06em"
  code:
    fontFamily: "JetBrains Mono, ui-monospace, Consolas, monospace"
    fontSize: "13px"
    fontWeight: 500
    lineHeight: "1.4"
rounded:
  sm: "4px"
  md: "6px"
  lg: "8px"
  xl: "12px"
  full: "9999px"
spacing:
  xs: "4px"
  sm: "8px"
  md: "12px"
  lg: "16px"
  xl: "24px"
  2xl: "32px"
components:
  button-primary:
    backgroundColor: "{colors.primary}"
    textColor: "{colors.text-inverse}"
    typography: "{typography.label}"
    rounded: "{rounded.md}"
    padding: "8px 16px"
    height: "36px"
  button-primary-hover:
    backgroundColor: "{colors.primary-hover}"
    textColor: "{colors.text-inverse}"
  button-secondary:
    backgroundColor: "{colors.neutral-surface}"
    textColor: "{colors.text-secondary}"
    typography: "{typography.label}"
    rounded: "{rounded.md}"
    padding: "8px 14px"
    height: "36px"
  button-secondary-hover:
    backgroundColor: "{colors.neutral-surface-alt}"
    textColor: "{colors.text-main}"
  button-success:
    backgroundColor: "{colors.status-compliant}"
    textColor: "{colors.text-inverse}"
    typography: "{typography.label}"
    rounded: "{rounded.md}"
    padding: "8px 16px"
    height: "36px"
  button-destructive:
    backgroundColor: "{colors.status-critical-solid}"
    textColor: "{colors.text-inverse}"
    typography: "{typography.label}"
    rounded: "{rounded.md}"
    padding: "8px 16px"
    height: "36px"
  button-destructive-hover:
    backgroundColor: "{colors.status-critical-hover}"
    textColor: "{colors.text-inverse}"
  badge-compliant:
    backgroundColor: "{colors.status-compliant-bg}"
    textColor: "{colors.status-compliant}"
    typography: "{typography.label-micro}"
    rounded: "{rounded.full}"
    padding: "2px 10px"
  badge-warning:
    backgroundColor: "{colors.status-warning-bg}"
    textColor: "{colors.status-warning}"
    typography: "{typography.label-micro}"
    rounded: "{rounded.full}"
    padding: "2px 10px"
  badge-due-soon:
    backgroundColor: "{colors.status-due-soon-bg}"
    textColor: "{colors.status-due-soon}"
    typography: "{typography.label-micro}"
    rounded: "{rounded.full}"
    padding: "2px 10px"
  badge-critical:
    backgroundColor: "{colors.status-critical-bg}"
    textColor: "{colors.status-critical}"
    typography: "{typography.label-micro}"
    rounded: "{rounded.full}"
    padding: "2px 10px"
  badge-info:
    backgroundColor: "{colors.status-info-bg}"
    textColor: "{colors.status-info}"
    typography: "{typography.label-micro}"
    rounded: "{rounded.full}"
    padding: "2px 10px"
  badge-pending:
    backgroundColor: "{colors.status-pending-bg}"
    textColor: "{colors.status-pending}"
    typography: "{typography.label-micro}"
    rounded: "{rounded.full}"
    padding: "2px 10px"
  nav-item-active:
    backgroundColor: "{colors.primary-tint}"
    textColor: "{colors.primary}"
    typography: "{typography.body-compact}"
    rounded: "{rounded.md}"
    padding: "8px 12px"
  card-surface:
    backgroundColor: "{colors.neutral-surface}"
    textColor: "{colors.text-main}"
    rounded: "{rounded.lg}"
    padding: "16px"
  input-field:
    backgroundColor: "{colors.neutral-surface}"
    textColor: "{colors.text-main}"
    typography: "{typography.body-compact}"
    rounded: "{rounded.md}"
    padding: "8px 12px"
    height: "40px"
  quiz-option-default:
    backgroundColor: "{colors.neutral-surface}"
    textColor: "{colors.text-main}"
    typography: "{typography.body}"
    rounded: "{rounded.lg}"
    padding: "14px 16px"
    height: "52px"
  quiz-option-selected:
    backgroundColor: "{colors.primary-tint}"
    textColor: "{colors.primary}"
    typography: "{typography.body}"
    rounded: "{rounded.lg}"
    padding: "14px 16px"
    height: "52px"
---

# Design System: Triple M Learning — Staff LMS & WHS Training Portal

## Overview

**Creative North Star: "The Triple M Precision Safety Campus"**

This system extends **Triple M's heritage industrial identity** (established 1967 in *Manufacturing, Machinery, and Maintenance*; governed by the **Triple M Branding Guide v20250123**) from the single-operator **Forklift Operations & Compliance Console** into a staff-facing Learning Management System (LMS) built to replace paid-by-seat tools like TapIntoSafety.

Where the Forklift Console serves one compliance administrator on a Windows desktop, the LMS serves two distinct daily contexts under one unified Triple M visual language:
1. **Learner Mode (Operate & Read):** Calm, clear, mobile- and kiosk-friendly workflows for workshop, fabrication, logistics, and office staff completing WHS inductions, Safe Work Procedures (SWPs), refresher modules, and competency quizzes.
2. **Admin Mode (Operate):** High-density desktop tables, status matrices, and exportable compliance registers sharing the exact structural chrome, navy action anchors, and status semantics of the Forklift Console.

Rather than generic consumer e-learning gradients or loud floating pills, the interface relies on crisp white work surfaces, cool daylight slate framing, authoritative **Triple M Navy (`#042464`)** anchors, and unmistakable WHS compliance indicators so staff across every site immediately recognize they are inside official Triple M software.

**Key Characteristics:**
- **Forklift Console Visual Parity:** Identical white chrome (`#FFFFFF`), `#F8FAFC` canvas, `1px` `#E2E8F0`/`#CBD5E1` containment borders, `#042464` primary actions, and Lucide iconography (`lucide-svelte`).
- **Official Brand Lockups:** Explicit rules for deploying `logo-navy.png` and `logo-white.png` across portals, login/SSO screens, and printable completion certificates.
- **Dual-Density Ergonomics:** Generous `16px` prose and `44px+` touch targets for floor staff on phones/tablets; compact `32px–40px` tabular density for WHS administrators.
- **WCAG AA Compliance Semantics:** Shared green, amber, orange, red, and slate status meanings paired with explicit accessible contrast pairs (no raw yellow text on white).
- **Restrained, Interruptible Motion:** Fast `150ms–250ms` state transitions (`cubic-bezier(0.23, 1, 0.32, 1)`), subtle press feedback (`scale(0.97)`), and strict `prefers-reduced-motion` support.

---

## Colors

The palette anchors Triple M's official brand colors inside a cool, low-glare daylight canvas engineered for both bright office monitors and workshop tablets.

### Primary
- **Triple M Navy** (`#042464`): The dominant brand anchor. Used for primary action buttons (`Add Operator` / `Start Course` / `Submit Assessment`), active sidebar navigation text and icons, modal header bars, branded login/SSO panels, and certificate headers.
- **Deep Command Navy** (`#02163D`): Reserved for high-authority structural anchors such as the desktop telemetry footer bar (`StatusBar`), destructive/confirm dialog borders, and high-contrast print headers.
- **Pressed Navy** (`#00113C`): Hover and pressed background fill for primary navy buttons, matching the exact interactive shift in the Forklift Console `TopActionBar`.
- **Royal Navy Accent** (`#0D3B8E`): Secondary brand emphasis, active link highlights, and informational state text.
- **Soft Navy Tint** (`#EFF6FF` with `#DBEAFE` border): Active navigation item background in the left sidebar, selected quiz option fill, and subtle highlighted callout banners.

### Secondary
- **Cool Silver** (`#C0C0C0`): Inspired by Triple M aluminium and galvanised manufacturing componentry. Used strictly for muted dividers and secondary icons on dark `#042464`/`#02163D` surfaces (never as body text on white).
- **Industrial Light Grey** (`#E6E6E6`): Secondary text on dark navy footer/header bars and subtle zebra/print grid accents.

### Neutral
- **Daylight Canvas** (`#F8FAFC`): Primary application background behind cards, tables, and lesson containers, preventing harsh white glare.
- **Elevated Pure Surface** (`#FFFFFF`): Cards, course tiles, sidebar, top action bar, modals, form inputs, and table rows.
- **Recessed Surface** (`#F1F5F9`): Table header strips, card footers, disabled input fills, and subtle hover backgrounds.
- **Structural Border** (`#CBD5E1`): Default stroke for secondary buttons, form inputs, modal footers, and primary card dividers.
- **Subtle Grid Border** (`#E2E8F0`): Hairline dividers for sidebars, top bars, table cell borders, and card containment.
- **Ink Primary** (`#0F172A`): Primary body copy, headings, and high-contrast data values.
- **Ink Secondary** (`#475569`): Secondary button labels, table headers, and supporting instructional text.
- **Ink Muted** (`#64748B`): Subtitles, metadata timestamps, course durations, and inactive captions.
- **Ink Disabled / Placeholder** (`#94A3B8`): Disabled controls, inactive icons, and placeholder hints.
- **Inverse Text** (`#FFFFFF`): Text and icons placed on `#042464`, `#02163D`, `#1E7B34`, or `#D00000` solid fills.

### Semantic Compliance & Assessment Status
Identical meaning across Forklift Console and Triple M Learning so WHS status is recognized at a glance:
- **Compliant / Passed / Active** (`#1E7B34` text on `#E2EFDA` fill, `#B8DAB0` border): Completed courses, active inductions, passing quiz scores, and current certificates.
- **Warning / Expiring 30–90 Days** (`#92400E` text on `#FFFBEB` fill, `#FDE68A` border; `#C99700` icon accent): Approaching renewal windows and non-blocking cautionary notices.
- **High-Vis Alert Yellow** (`#FFE600`): Strictly reserved for high-contrast accents against `#042464` or `#02163D` dark navy backgrounds (e.g., destructive modal warning icon, version badge, or dark-banner alert pill).
- **Due Soon / Action Required ≤14 Days** (`#C2410C` text on `#FFF7ED` fill, `#FED7AA` border; `#E36C0A` icon accent): Imminent refresher deadlines and in-progress mandatory assignments nearing cutoff.
- **Critical / Overdue / Failed** (`#B91C1C` text on `#FEE2E2` fill, `#FECACA` border; `#D00000` solid fill / `#B00000` hover for destructive buttons): Overdue mandatory training, failed quiz attempts requiring review, and lockout/compliance breaches.
- **In Progress / Informational** (`#0D3B8E` text on `#EFF6FF` fill, `#BFDBFE` border; `#1F6FEB` progress bar fill): Active modules in progress, newly assigned courses, and informational system notices.
- **Pending / Not Started / Standby** (`#475569` text on `#F1F5F9` fill, `#CBD5E1` border): Unstarted enrollments, queued onboarding, and archived or optional modules.

### Named Color Rules
**The White-Chrome Navy-Anchor Rule.** Keep application chrome (sidebar, top header, card backgrounds) crisp white (`#FFFFFF`) over `#F8FAFC`. Reserve `#042464` for the Triple M logo, primary CTAs, active nav states, modal headers, and login/certificate hero bands so navy carries unmistakable authority without fatiguing staff during long training sessions.

**The Shared Compliance Signal Rule.** Green, amber, orange, red, and slate are reserved exclusively for compliance and assessment states across both Forklift Console and the LMS. Never use red or green purely for decorative course category tags.

**The High-Vis Yellow Containment Rule.** Never place `#FFE600` as text, icon, or thin border on `#FFFFFF` or `#F8FAFC` surfaces. On light backgrounds, always use `#92400E` on `#FFFBEB` (`>7:1` contrast). Use `#FFE600` only on `#042464`, `#02163D`, or `#000000`.

---

## Typography

**Display & Headings Font:** **Lexend** (with `"Segoe UI Variable", "Segoe UI", system-ui, -apple-system, sans-serif` fallback)
**Body & UI Font:** **Inter** (with `"Segoe UI Variable", "Segoe UI", system-ui, -apple-system, sans-serif` fallback)
**Identifiers & Telemetry Font:** **JetBrains Mono** (with `ui-monospace, Consolas, monospace` fallback)

**Character:** While the Windows-only Forklift Console relies on local `Segoe UI Variable` and `Calibri`, the staff-facing LMS runs across workshop kiosks, iOS/Android phones, and desktops. Pairing **Lexend** (engineered specifically for reading fluency and low-fatigue comprehension) with **Inter** preserves the clean, neutral precision of `Segoe UI` identically across every operating system.

Drop-in CSS import for web builds:
```css
@import url('https://fonts.googleapis.com/css2?family=Inter:wght@400;500;600;700&family=JetBrains+Mono:wght@500;600&family=Lexend:wght@600;700&display=swap');
```

### Hierarchy
- **Display** (`700`, `28px`, `1.2` line-height, `-0.02em` tracking): Login welcome headlines, portal hero titles, and completion certificate course titles.
- **Headline** (`700`, `20px`, `1.3` line-height, `-0.02em` tracking): Top action bar view titles (desktop `18px–20px`) and module/lesson section headers.
- **Title** (`600`, `16px`, `1.35` line-height, `-0.01em` tracking): Course card titles, quiz question prompts, modal section headings, and KPI panel headers.
- **Body** (`400`, `16px`, `1.6` line-height): Lesson reading prose, WHS procedure steps, quiz answer option labels, and staff-facing instructions.
- **Body Compact** (`400` / `500`, `14px`, `1.45` line-height): Sidebar navigation labels, admin data table cells, form inputs, and helper descriptions (`12px–14px` in dense Admin registers).
- **Label** (`600`, `12px`, `1.3` line-height, `+0.02em` tracking): Button labels, form field labels, table column headers, and filter chips.
- **Label Micro** (`600`, `11px`, `1.2` line-height, `+0.06em` tracking, uppercase): Sidebar section dividers (`MY TRAINING`, `WHS ADMIN`), status badges, and keyboard shortcut hints.
- **Code / Identifier** (`500`, `13px`, `1.4` line-height): Course codes (`WHS-104`), SWP revision numbers, certificate serials, employee IDs, and timestamps.

### Named Typography Rules
**The Tabular Numerals Rule.** Apply `font-variant-numeric: tabular-nums` to every completion percentage, quiz score, due date, count badge, progress counter, and compliance table column so numbers align vertically without jitter.

**The Lesson Readability Rule.** Staff-facing lesson content, safety procedures, and quiz questions must never render below `16px` (`1rem`) body size and must stay constrained to a `65ch–75ch` maximum line measure (`max-w-3xl`) for effortless scanning.

---

## Layout

The LMS enforces two calibrated layout densities built on a strict `4px` spacing increment (`4px`, `8px`, `12px`, `16px`, `24px`, `32px`), adapting cleanly across `375px` (mobile), `768px` (tablet), `1024px` (laptop/kiosk), and `1440px` (desktop monitor) with zero horizontal viewport scroll.

### Learner Mode (Mobile-First & Distraction-Free)
- **Navigation Shell:** Below `1024px`, replace the sidebar with a compact `56px` sticky top brand header (Triple M logo + page title + user avatar/menu) and a fixed bottom navigation bar (`56px` height + `env(safe-area-inset-bottom)`) capped at **4–5 top-level destinations** (e.g., *My Training*, *Catalog*, *Certificates*, *Profile*; plus *Admin* switch if authorized). At `≥1024px`, expand to the standard `256px` left sidebar.
- **Catalog & Dashboard Grid:** Centered fluid container (`max-width: 1152px`, `16px` mobile / `24px` desktop padding) using responsive `1 / 2 / 3` column grids with `16px` (`1rem`) card gutters.
- **Lesson & Quiz Canvas:** Focused single-column reading and assessment container (`max-width: 768px`) with `overscroll-behavior: contain` during active quizzes to prevent accidental pull-to-refresh loss.
- **Touch Ergonomics:** Every clickable learner control (buttons, nav tabs, quiz options) must meet a minimum `44×44px` hit target (`52px` min-height for quiz options) with at least `8px` (`gap-2`) separation between adjacent targets.

### Admin Mode (Desktop Parity with Forklift Console)
- **App Shell:** Fixed `256px` (`w-64`) white left sidebar (`border-r` `#E2E8F0`), sticky `64px` (`min-h-16`) white top action bar (`px-4 sm:px-6 lg:px-8`), fluid `#F8FAFC` workspace, and optional `32px` `#02163D` bottom telemetry/status bar for compliance counts and keyboard shortcut hints (`Ctrl+F` Search, `Esc` Close).
- **Compliance Tables:** Full-width horizontal scroll container (`overflow-x-auto`) with `32px–40px` row heights, sticky header bar, and `12px–16px` cell padding so multi-site staff matrices remain scannable without cramping.

### Named Layout Rule
**The Two-Density Contract.** Never force workshop staff on phones into `32px` admin table rows, and never force WHS administrators auditing 200+ staff records into oversized mobile cards. Switch deliberately between Learner Density (`16px` body, `44px+` targets) and Admin Density (`12px–14px` cells, `36px` actions) by surface role.

---

## Elevation & Depth

Visual hierarchy relies on crisp `1px` architectural borders and deliberate surface-tone stepping (`#F8FAFC` canvas → `#FFFFFF` cards → `#F1F5F9` headers/footers) rather than heavy ambient drop shadows.

### Shadow Vocabulary
- **Level 0 — Flat Structural** (`box-shadow: none`): Default state for sidebar, top bar, data tables, alert banners, and static containers; separated strictly by `1px solid #E2E8F0` or `#CBD5E1`.
- **Level 1 — Subtle Containment** (`0 1px 2px rgba(15, 23, 42, 0.05)`): Secondary buttons, active sidebar pill, and interactive course cards at rest.
- **Level 2 — Raised Primary / Popover** (`0 2px 6px rgba(4, 36, 100, 0.12)`): Primary `#042464` CTA buttons, hovered course cards, and portaled filter/select dropdown menus.
- **Level 3 — Floating Notification** (`0 10px 15px -3px rgba(15, 23, 42, 0.10), 0 4px 6px -4px rgba(15, 23, 42, 0.05)`): Non-blocking status toasts anchored bottom-right (`bottom-10 right-5`).
- **Level 4 — Modal Dialog & Scrim** (`0 25px 50px -12px rgba(2, 22, 61, 0.25)` over `rgba(0, 0, 0, 0.60)` backdrop with optional `2px` blur): Confirmation modals, quiz submission prompts, and certificate/document previews.

### Named Elevation Rule
**The Flat-By-Default Rule.** Surfaces are flat and border-contained at rest (`1px solid #E2E8F0`). Shadows signal interactivity, transient overlays, or modal focus — never stack multiple blurred shadows inside nested cards.

---

## Shapes

The system bridges rugged industrial precision with modern staff usability through a disciplined, restrained corner-radius ladder and authentic Triple M brand motifs.

- **Corner Radius Ladder:**
  - `4px` (`rounded-sm`): Compact inline tags, keyboard `<kbd>` chips, small desktop table badges.
  - `6px` (`rounded-md`): Buttons, form inputs, dropdowns, sidebar navigation items.
  - `8px` (`rounded-lg`): Course cards, KPI tiles, quiz option cards, inline callout alerts, toasts.
  - `12px` (`rounded-xl`): Modal dialogs, branded login/SSO card, hero summary banners.
  - `9999px` (`rounded-full`): Status pills, roster/count pills, progress bar tracks/fills, live indicator dots.
- **Brand Geometry ("Influence of Three"):** Honor Triple M's chevron/tripartite heritage subtly through structure rather than ornament — favor 3-column summary strips (*Assigned / Due Soon / Completed*) and clean `3px` solid `#042464` left or top accent rules on featured announcement cards and completion certificates.

### Brand Logo Assets & Lockup Rules
Official logo assets live at `static/logo-navy.png` and `static/logo-white.png` (served at `/logo-navy.png` and `/logo-white.png`):
- **Light Surfaces (`#FFFFFF`, `#F8FAFC`):** Always use `logo-navy.png`. Standard sidebar/header height is `28px` (`max-width: 175px`, `object-contain object-left`); login card and printable certificate height is `36px–40px`.
- **Dark Navy Surfaces (`#042464`, `#02163D`):** Always use `logo-white.png`.
- **Sub-Brand Lockup:** Stack the Triple M logo directly above the uppercase `11px` semibold (`+0.06em` tracking) product label (`TRIPLE M LEARNING` or `WHS & STAFF TRAINING`) with a `4px` vertical gap. Maintain at least `12px` clear space around the lockup; never stretch, tint, outline, or place `logo-navy.png` on a dark surface.

---

## Components

Every interactive component implements **all seven states** (`default`, `hover`, `focus-visible`, `active`, `disabled`, `loading`, `error`), uses `transition` with explicit properties (`background-color`, `border-color`, `color`, `transform`, `opacity` — never `transition: all`), runs within `150ms–250ms` using `--ease-out: cubic-bezier(0.23, 1, 0.32, 1)` (exits faster than enters), gates hover transforms behind `@media (hover: hover) and (pointer: fine)`, and respects `prefers-reduced-motion: reduce` (removing movement while keeping gentle opacity fades).

### Buttons
Crisp, tactile actions that match Forklift Console's button proportions while scaling comfortably for mobile staff.
- **Primary (`#042464`):** Solid `#042464` fill, `#FFFFFF` `12px`–`14px` semibold label, `6px` radius, `36px` height desktop / `44px` height mobile learner views. Hover shifts to `#00113C`; active applies `transform: scale(0.97)` over `150ms`; focus-visible shows `2px solid #042464` outline with `2px` offset; disabled reduces to `50%` opacity with `cursor-not-allowed`; loading locks width and swaps leading icon for a `16px` spinner.
- **Secondary (`#FFFFFF`):** `#FFFFFF` background, `1px solid #CBD5E1` border, `#475569` text. Hover shifts to `#F1F5F9` background and `#0F172A` text.
- **Success (`#1E7B34`):** Used sparingly for final completion confirmations (e.g., *Complete Module*, *Issue Certificate*).
- **Destructive (`#D00000`):** Used for irreversible admin actions (e.g., *Revoke Enrollment*, *Delete Course*), hovering to `#B00000`, paired with confirmation dialog.
- **Ghost:** Transparent fill, `#475569` text, `#F1F5F9` hover fill for low-emphasis toolbar or cancel actions.

### Status Badges & Chips
Always pair semantic color with a concise label and a `12px` leading Lucide icon — never rely on color alone.
- **Style:** `9999px` pill radius (`2px 10px` padding), `11px` semibold `tabular-nums` text, `1px` semantic border:
  - *Compliant / Completed:* `#E2EFDA` bg, `#B8DAB0` border, `#1E7B34` text (`CheckCircle2`).
  - *Expiring Soon:* `#FFFBEB` bg, `#FDE68A` border, `#92400E` text (`Clock`).
  - *Due Soon:* `#FFF7ED` bg, `#FED7AA` border, `#C2410C` text (`AlertTriangle`).
  - *Overdue / Failed:* `#FEE2E2` bg, `#FECACA` border, `#B91C1C` text (`XCircle`).
  - *In Progress:* `#EFF6FF` bg, `#BFDBFE` border, `#0D3B8E` text (`PlayCircle`).
  - *Not Started:* `#F1F5F9` bg, `#CBD5E1` border, `#475569` text (`CircleDashed`).

### Cards & Course Tiles
Structured white containers (`#FFFFFF`, `1px solid #E2E8F0`, `8px` radius, `16px`–`20px` padding) with clear vertical rhythm and zero decorative clutter.
- **Course Tile Anatomy:** Top row holds compliance status badge + course code (`JetBrains Mono`, `#64748B`); middle holds course title (`16px` Lexend semibold, max 2 lines) + concise metadata (*Duration · Due Date* in `tabular-nums`); bottom holds a `6px` full-radius progress track (`#E2E8F0` track, `#1F6FEB` active / `#1E7B34` complete fill) and **one** clear primary/secondary action (*Start Course*, *Resume Lesson*, or *View Certificate*).
- **KPI Summary Cards:** 3-column or 4-column top strip with `11px` uppercase label, `24px` bold `tabular-nums` count, and subtle status dot/icon.

### Lesson Player & Assessment / Quiz Controls
Focused, distraction-free learning environment replacing TapIntoSafety's dated screens with high-clarity typography and touch ergonomics.
- **Header & Progress:** Sticky `56px` minimal bar showing *Back to My Training*, module title, and explicit `Step X of Y` progress (`tabular-nums`) above a `4px` full-width `#042464` progress bar.
- **Content Stage:** Centered `max-w-3xl` `#FFFFFF` card (`8px` radius, `1px solid #CBD5E1`, `24px`–`32px` padding) supporting video embeds (`16:9` aspect ratio with captions), callout safety notices (`3px` left border), and `16px` readable prose.
- **Quiz Answer Options:** Stacked vertical cards (`min-height: 52px`, `8px` radius, `12px` gap) with visible radio/checkbox indicator and `16px` option text:
  - *Default:* `#FFFFFF` bg, `1px solid #CBD5E1`.
  - *Selected:* `#EFF6FF` bg, `2px solid #042464` border, `#042464` text.
  - *Post-Submit Correct:* `#E2EFDA` bg, `2px solid #1E7B34` border, `CheckCircle2` icon, explanatory rationale below.
  - *Post-Submit Incorrect:* `#FEE2E2` bg, `2px solid #B91C1C` border, `XCircle` icon, plus highlighted correct answer so staff learn immediately.
- **Result Summary Card:** Clear Pass (`#E2EFDA`/`#1E7B34`) or Needs Review (`#FEE2E2`/`#B91C1C`) banner showing exact score (`85% — Pass mark 80%`), timestamp, and immediate next step (*Download Certificate* or *Review Missed Questions & Retry*).

### Inputs, Forms & Validation
- **Controls:** `40px` desktop / `44px` mobile height, `#FFFFFF` fill, `1px solid #CBD5E1` border, `6px` radius, persistent visible `<label>` above every field (never placeholder-only labels).
- **Focus:** `2px solid #042464` outline with `2px` offset (`focus-visible` only).
- **Validation & Recovery:** Inline field error message (`12px`, `#B91C1C`, `role="alert"`) positioned directly beneath the invalid input with `#B91C1C` border. On multi-field form submission failure, render a focusable error summary banner (`role="alert" tabindex="-1"`) at the top of the form listing anchor links to each invalid field.

### Navigation & Branded Entry
- **Branded Login / SSO Gate:** Split or centered card (`max-w-md` on `#F8FAFC` or split `#042464` left brand panel + `#FFFFFF` right auth panel). Features `logo-white.png` (`36px–40px`) on `#042464` header/panel with *Triple M Learning — Staff WHS & Training Portal*, employee ID/SSO sign-in button, and clear forgot-access/supervisor help copy.
- **Desktop Sidebar (`256px`):** Matches Forklift Console `Sidebar.tsx` — `logo-navy.png` header (`64px` height), uppercase `11px` group labels, `6px` nav items with `16px` icon and right-aligned `tabular-nums` count pill, active item styled with `#EFF6FF` fill, `#DBEAFE` border, and `#042464` semibold text.
- **Mobile Navigation (`<1024px`):** Fixed bottom tab bar (`4–5` items max, `11px` labels + `20px` icons, `#042464` active indicator, `44px+` tap zones) + overflow drawer for secondary links.
- **Overlays & Menus:** Dropdowns, selects, and filter popovers must render via portal or `position: fixed` so they never clip inside `overflow: auto` table or card wrappers.

### Data Tables (Admin Compliance Matrix)
Direct parity with Forklift Console (`OperatorsView` / `ChecksheetsView`) for WHS administrators tracking completions across sites and departments:
- **Structure:** `#FFFFFF` container, `1px solid #CBD5E1` border, `8px` radius, sticky `#F1F5F9` (or `#02163D` inverse for printable/high-priority) column headers with interactive sort indicators and portaled column filter dropdowns.
- **Rows:** `36px–40px` row height, alternating `#FFFFFF` / `#F8FAFC` zebra striping, `#EFF6FF` hover highlight, `1px solid #E2E8F0` dividers, `tabular-nums` on all dates and percentages.

### Modals, Toasts, Empty / Loading / Error States
- **Modals:** Entry starts from `scale(0.95)` + `opacity: 0` (never `scale(0)`), `200ms` enter / `150ms` exit, centered `transform-origin: center`. Uses `#042464` header bar (`12px` uppercase bold white title + `X` dismiss), `#FFFFFF` body, and `#F8FAFC` `#CBD5E1`-bordered footer (`ConfirmModal` parity), with focus trap and `Esc` close.
- **Toasts:** White `#FFFFFF` card (`8px` radius, `384px` max-width) with semantic `20px` leading icon, `12px` bold title, `11px` `#64748B` subtitle, `aria-live="polite"`, pausing auto-dismiss on hover or `document.hidden`.
- **Loading States:** Use structural skeleton placeholders matching card/table geometry rather than centered blank-screen spinners.
- **Empty & Error States:** Empty states explain what belongs in the view and offer one clear action (*"No overdue courses across your team"* or *"Assign your first module"*). Error states state what failed in plain English and provide a visible *Retry* button.

### Certificates & Printable Outputs
Matches Forklift Console `@media print` discipline (`src/index.css`):
- **Print Surface:** Force `#FFFFFF` background, `#000000` body text, `-webkit-print-color-adjust: exact`, and strip all `box-shadow`, `text-shadow`, `filter`, and navigation chrome.
- **Certificate Layout:** Crisp `1px solid #042464` outer frame with a `#042464` top brand header band carrying `logo-white.png`, staff member full name, site/department, completed course title, issue & expiry dates, and a `JetBrains Mono` Certificate Verification ID.

### Iconography
- **Library:** Lucide (`lucide-svelte` / Lucide SVG icons) exclusively (`1.75–2px` stroke width), matching Forklift Console.
- **Sizing:** `16px` (`w-4 h-4`) in buttons, inputs, and sidebar nav; `20px` (`w-5 h-5`) in mobile nav and toasts; `24px` (`w-6 h-6`) in empty states and hero highlights.
- **Accessibility:** Decorative icons must carry `aria-hidden="true"`. Icon-only buttons (close, filter, download, menu) must carry an explicit `aria-label`.

---

## Do's and Don'ts

### Do:
- **Do** keep the white `#FFFFFF` / `#F8FAFC` shell from the Forklift Console and reserve `#042464` for Triple M logos, primary CTAs, active nav states, modal headers, and login/certificate brand bands.
- **Do** use `/logo-navy.png` on light surfaces and `/logo-white.png` on `#042464`/`#02163D` surfaces (from `static/`).
- **Do** use `Lexend` + `Inter` + `JetBrains Mono` with `tabular-nums` so cross-platform typography renders cleanly on workshop tablets, phones, and Windows desktops.
- **Do** enforce `16px` minimum body text, `65ch–75ch` lesson width, `44×44px` minimum touch targets (`52px` quiz cards), and `≥8px` target gaps in Learner Mode.
- **Do** pair every status color with an icon and text label, and pair `#92400E` on `#FFFBEB` for warnings on light backgrounds.
- **Do** implement all interactive states (default, hover, focus-visible, active `scale(0.97)`, disabled, loading, error) plus skeleton loaders and actionable empty/error states.
- **Do** animate only `transform` and `opacity` (`150ms–250ms` `--ease-out`), and keep `prefers-reduced-motion: reduce` respected globally.

### Don't:
- **Don't** place `#FFE600` yellow text, icons, or borders on white or light-slate surfaces (`#FFFFFF`, `#F8FAFC`), where contrast fails WCAG AA.
- **Don't** paint full-screen sidebars or reading backgrounds solid `#042464` — heavy dark chrome fatigues learners reading multi-step procedures.
- **Don't** use emojis (`✅`, `⚠️`, `🎓`) as UI icons; use Lucide SVGs.
- **Don't** repurpose compliance colors (green/amber/orange/red) for decorative course category pills.
- **Don't** animate from `scale(0)`, use `transition: all`, use `ease-in` on popovers/modals, or animate `width`/`height`.
- **Don't** ship placeholder-only form fields, clipped dropdowns inside `overflow-hidden`/`overflow-auto` tables, or horizontal page overflow at `375px`.
- **Don't** invent fake dashboard metrics, activity feeds, or decorative charts when building LMS views — display real training status and clear next actions.
