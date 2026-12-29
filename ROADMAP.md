# eloui — Evolution roadmap

Guide to upcoming additions to the library, ordered from structural
refactors to composite components.

## Current status (v0.1.0 published)

**Published on crates.io**: `eloui`, `eloui_theme`, `eloui_icon`, `eloui_icons`.
`eloui_base` is in the workspace but its crates.io publication is pending.

- ~39 public views: button, icon_button, toggle_button, menu, tag, checkbox, radio(+group),
  switch, selector, list_view, tabs, link(+with), form_field, text_input(+password),
  text_area, slider, progress(+circular), spinner, alert_banner, badge, toast,
  card, disclosure(+accordion), empty_state, skeleton, avatar(+group), divider, text, icon, dialog,
  popover, tooltip, scroll_area, button_group, toggle_button_group, pagination, breadcrumbs
- Reactive theme (`eloui_theme`), AccessKit-audited accessibility, 460 tests,
  CI running fmt/clippy/test/doc, branch protection on `main`

---

## Phase 0 — Structural refactor: `eloui_base`

Split **widgets** (Masonry) from **views** (Xilem), mirroring Xilem/Masonry's
own architecture.

**Motivation**: `crates/eloui` currently mixes widgets and views in one
crate. Splitting lets advanced users drive the widgets directly without the
view layer, and clarifies the public contract.

**Tasks**:

- [x] Create `crates/eloui_base` and move `src/widgets/` plus shared widget
      infrastructure (`test_support`, shared helpers)
- [x] `eloui` depends on `eloui_base` and re-exports whatever is needed for
      compatibility
- [x] Update internal imports, examples and tests
- [ ] Publish `eloui_base` to crates.io and bump `eloui`'s version
      *(pending — deferred to a future release)*
- [x] Document the new split in CONTRIBUTING.md (widget in `eloui_base`,
      view in `eloui`)

---

## Phase 1 — Missing fundamental widgets

Prioritized by impact on real apps (CRUD, forms, navigation).

| Widget | Why | Complexity |
| ------ | --- | ---------- |
| `FormField` | Generic label + input + helper/error; each input currently solves this alone | Low — view composition |
| `Link` | Text navigation; base for breadcrumbs and rich content | Low |
| `Accordion`/`Disclosure` | Collapsible sections; base for settings and FAQs | Medium |
| `ToggleButton`/`ButtonGroup` | Single/multi selection styled as buttons | Medium |
| `Pagination` | Buttons + text composition; can be a pure view | Low |
| `Breadcrumbs` | Flex of links + separators | Low |
| Multi-select / `Combobox` | Extends `Selector` with multiple choice and search | Medium-High |
| `OTPInput`/`PinInput` | Common authentication flow | Medium |

**Tasks**:

- [x] `FormField` — generic label, input, helper and error composition
- [x] `Link` — text navigation primitive for standalone links and rich content
- [x] `Accordion` / `Disclosure` — collapsible sections for settings and FAQs
- [x] `ToggleButton` / `ButtonGroup` — single/multi selection styled as buttons
- [x] `Pagination` — button and text page navigation as a pure view
- [x] `Breadcrumbs` — flex-based link and separator navigation
- [x] Multi-select / `Combobox` — `Selector` extension with multiple choice and search
- [x] `OTPInput` / `PinInput` — segmented one-time-code input
- [x] Keep widget logic in `eloui_base`, views in `eloui`, and theme integration in `eloui_theme`
- [x] Add accessibility coverage, interaction tests, examples, README entries and docs

---

## Phase 2 — Composite components and data

| Widget | Notes |
| ------ | ----- |
| `DataTable` | Columns, sorting, selection — no virtualization initially |
| `DatePicker`/`Calendar` | Date picker with calendar view |
| `ColorPicker` | Color selector (SVG-based, uses `eloui_icon`) |
| `CommandPalette` | Global search in Spotlight/Ctrl+K style over `Menu` |
| `Stepper`/`Wizard` | Multi-step flow |
| `TransferList` | Dual listbox (move items between two panels) |
| `ResizablePanels` | Draggable split view |
| `ContextMenu` | `Menu` already exists; missing right-click trigger |

---
| Infra / polish | Notes |
| --------------- | ----- |
| Overlay animations | Fade/slide on open/close for `Overlay` (Dialog, Popover, Toast, Tooltip) |
| Virtualization | `ListView`/`DataTable` for large lists |
| Focus trap | Complete it in `Dialog` (focus cycles inside the panel) |
| `SelectorItem` a11y | Expose `selected` in the menu subwindow |
| Popover `expanded` state | Sync when the overlay closes on its own |
| Icons | Grow `eloui_icons` on demand or document full-set integration |
| Rich text editor | Largest item — likely a separate crate or optional feature |

---

## Conventions for new widgets

Follow CONTRIBUTING.md:

1. Widget in `crates/eloui_base/src/widgets/<name>.rs`, independent from
   `eloui_theme`
2. View in `crates/eloui/src/view/<name>.rs` with snake_case builder +
   theming via `eloui_theme`
3. Accessibility: `Role`, `disabled`, relevant states,
   `request_accessibility_update()` in setters
4. Interaction tests using the Masonry harness
5. Example `examples/<name>.rs` wrapped in `scroll_area`
6. README entry (component table) + doc comments without links to private
   items
