# Weft Kit — Common UI Bugs & Design-System Invariants

Check this list before adding or modifying any `weft-kit` component or `weft-gallery` page.
Every rule here has a structural helper in `kit/src/look.rs` or an automated check in `kit/tests/design_system.rs`. Prefer the structural helper over repeating inline styling.

---

## 1. Asymmetric Insets Inside Framed Controls

**Symptom:** A pill, icon button, or knob inside a rounded, bordered container has a different gap on top/bottom vs. left/right (e.g., `Switch` knob 1 px top/bottom vs. 2 px left/right; `StatusBar` pill 2 px top/bottom vs. 3 px left/right; `TextInput` hover button sitting off-center near the trailing border).

**Root cause:** Container `height`, `border`, child `size`, and horizontal `pad` were chosen independently.

**Invariant:** For any child of height `child_h` centered vertically inside a container of height `H` with `border = b` on all four sides:
```text
inset = ((H - 2 * b) - child_h) / 2
pad_edge == inset   (tolerance <= 0.5 px)
```
Examples:
- `Switch` (`border = 1.0`, `pad = 2.0`): `knob_d = track_h - 6.0` (`Small: 28×16 -> 10`, `Medium: 36×20 -> 14`, `Large: 44×24 -> 18`) yields exact `2.0 px` on all four sides.
- `StatusBar` (`h = 28.0`, `border = 1.0`, `item h = 22.0`): `inset = (26.0 - 22.0) / 2 = 2.0 px` → `.pad_xy(2.0, 0.0)`.
- `TextInput` (`border = 1.0`, trailing square button `btn = H - 8.0` → `24 / 28 / 32 px` for `Small / Medium / Large`): `inset = ((H - 2) - (H - 8)) / 2 = 3.0 px` on top, bottom, and right across every input size.

---

## 2. Misaligned Vertical Rails Across Stacked Controls

**Symptom:** Stacked inputs, form rows, or list items have trailing icons, clear buttons, keycaps, badges, or values that zig-zag horizontally by 2–10 px.

**Root cause:** Mixing sizes (`InputSize::Small` under `InputSize::Medium`) inside one column, or sizing trailing slots dynamically to their text width instead of fixed-width aligned rails.

**Rule:**
- Stacked sibling inputs in a form or specimen use the same `InputSize` and uniform trailing slot geometry (`28×28` button box, `14 px` glyph, `3 px` inset on `Medium`).
- Stacked rows with trailing metadata (shortcuts, percentages, durations, deltas) reserve fixed right-aligned column widths.

---

## 3. Duplicate or Child-Swallowing Hover Colors

**Symptom:** Hovering a button, pill, or row makes it disappear into its parent background, or makes an inner badge/divider vanish because both use the same surface color.

**Root cause:** Using raw surface tokens (`c.overlay` in dark mode, `c.sunken` in light mode) as hover fills.

**Rule:**
- Transparent / ghost controls and nested rows MUST use translucent veils: `hover(t)`, `held(t)`, `selected_fill(t)`, `hover_selected(t)`.
- Opaque controls (`c.raised`, `c.sunken`, cards, tiles, chips) MUST use surface-shifted fills: `hover_surface(t, base)` and `held_surface(t, base)`.
- Never write `.hover_fill(c.overlay)` or `.hover_fill(c.sunken)` in `kit/src/` or `gallery/src/pages/` (its `engine` pages aside).

---

## 4. Inconsistent Button Interaction & Trigger Parity

**Symptom:** Some buttons animate on press while others stay static; two sibling triggers (such as a Menu trigger and a Popover trigger) use different variants, heights, or overlay panels.

**Root cause:** Hand-rolling `row().role(Role::Button)` instead of composing `Button`/`IconButton` or canonical press helpers.

**Rule:**
- Use `Button` / `IconButton` whenever possible.
- Custom interactive buttons MUST press through `look::Pressing::press(t, Press::X)` (the Toolbar's press: scale plus the quick `animate`):
  - `Press::Standard` (`0.97`) for standard buttons, pills, tags and triggers
  - `Press::Compact` (`0.95`) for compact square icon buttons, switches and checkboxes
  - `Press::Card` (`0.99`) for full clickable cards
- Rows never zoom: a `Disclosure` or other header that opens a section (`.expanded(..)`), an `OptionRow`, a menu, list or tree row only highlight. What opens and closes moves through `look::disclosure_body` / `expand_body` (rows of a flat tree through `look::expand_row`). `kit/tests/design_system.rs` enforces both.
- A `Button`, `IconButton`, `Card` or `Tag` that opens a section takes `.expanded(open)` on the builder: it tells tools and drops the press. Never `.press(..)` and `.expanded(..)` on one element.
- A handle the pointer drags (a gradient stop, a calendar event), or an app's own element, presses with `press_in_place(Press::X)`: the scale without the `animate`, so its place follows the pointer at once.
- Every interactive control pairs `.hover_fill(...)` and `.pressed_fill(...)` with the press.
- Sibling action triggers (e.g., Menu and Popover openers) share the same `ButtonVariant` and `ButtonSize`.

---

## 5. Divergent Card, Panel, and Overlay Surfaces

**Symptom:** Cards, panels, dialogs, sheets, popovers, and menus show mismatched background shades, border weights, or missing open/close transitions.

**Root cause:** Inline `.fill(...)` / `.border(...)` / `.enter(...)` definitions drifting per module.

**Rule:**
- All cards, panels, dialogs, sheets, popovers, menus, command palettes, and floating surfaces use the canonical `c.raised` fill via `Card` (or the crate-private `card_frame`) / `overlay_surface(t)` (with `c.line_strong` in dark / `c.line` in light for floating overlays, `c.line` for inline cards).
- All anchored floating overlays (`Menu`, `ContextMenu`, `Popover`, `HoverCard`, `PopupList`, `Select`, `Combobox`, `DatePicker`, `ColorInput`, `MultiSelect`, `Suggest`) share identical anchor gap (`4.0 px`) and `popover_enter(t)` / `popover_exit(t)` motion, on the `overlay()` itself: `overlay_surface(t, overlay())`, never `overlay_surface` on a panel inside it. Only a keyed element with its own exit stays while it leaves, so a panel's exit never runs when its overlay closes.
- Zero drop shadows anywhere in `weft-kit`.

---

## 6. Snap Expand/Collapse Instead of Canonical Disclosure Motion

**Symptom:** Expanding or collapsing a section, tree node, test trace, or panel pops open/closed in one frame without chevron rotation or height easing.

**Root cause:** Conditional `if open { body }` without a height-eased clip wrapper.

**Rule:** Every expandable/collapsible section uses the canonical disclosure parts:
- `Disclosure` — the header row (title, optional icon, subtitle and trailing slot, the turning chevron, expanded state, focus ring), used by `Collapsible`, `Accordion`, `Inspector`, `Sidebar` and `ReasoningCard`. Its chevron is `disclosure_chevron` in `kit/src/look.rs`: `Builtin::ChevronRight` rotated `0° -> 90°` with `slip_spring()`.
- `disclosure_body(key, open, t, content)` — `col().key(...).w_full().clip().ease_height(expand_spring())` wrapping content with `.enter(reveal_slip(-4.0)).exit(collapse_exit(t))`.
- Settled state produces `0 Hz` idle wakeups; reduced motion is respected automatically via `Theme::motion`.

---

## 7. Layer Violations & Duplicated Composites

**Symptom:** High-level pages and domain modules hand-roll their own buttons, cards, tabs, badges, inputs, and accordions with divergent spacing, typography, and contrast.

**Rule:** Follow the strict 5-layer dependency order (`A < B` means `B` composes from `A`, never the reverse):
```text
foundations  <  primitives  <  controls & dataviz  <  modules  <  blocks
```
1. **Foundations**: theme tokens, color/surface helpers, spacing, radii, typography, icons, motion, disclosure helpers.
2. **Primitives & Effects**: `Button`, `IconButton`, `Tag`, `Card`, `Dialog`, `Sheet`, `Popover`, `Tooltip`, `Tabs`, `Collapsible`, `Accordion`, `StatusBar`, `Toolbar`, shaders, tactile/motion primitives.
3. **Controls & DataViz**: form inputs, pickers, sliders, switches, charts, tables, trees, diffs, gauges, telemetry.
4. **Modules**: AI/agent views, chat, code editor, inspector, command palette, media, studio tools, enterprise workflows.
5. **Blocks**: composed landing heroes, CTA sections, dashboards, pricing/billing, settings, auth, onboarding templates.
