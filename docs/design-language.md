# Isonomic UI design language

The rules every Isonomic UI component follows. Components read these values
from the theme (`cx.theme()`); nothing hard-codes a colour, radius or duration.

## Status

| Area | State |
|---|---|
| Colour, light and dark | In the default theme |
| Radius | In the default theme |
| Typeface and icons | Bundled and on by default |
| Type scale and control density | Applied: text roles in `look::TextRole`, a 13/20 default line in the window root, button and field sizes |
| Elevation, motion, focus | Raised and field surfaces and the hover fade live in `look`; components are being moved onto them (issue #396) |

## Principles

1. Quiet surfaces. Near-white or near-black backgrounds, hairline borders,
   one strong colour: the ink itself.
2. Translucent neutrals. Borders, fills and hovers are black or white at low
   alpha, so they sit correctly on any surface.
3. Colour means something. Hue is reserved for status, selection and data.
4. Dense but calm. Small controls on a 2px grid, with generous line height.
5. Motion confirms, it does not perform. Short, eased, and off under reduced
   motion.

## Colour

### Neutrals

| Token | Light | Dark |
|---|---|---|
| Background | `#ffffff` | `#121213` |
| Foreground (ink) | `#1f1f1f` | `#e8e8e8` |
| Muted foreground | `#707070` | `#8a8a8b` |
| Border | black 8% | white 14% |
| Input border | black 13% | white 20% |
| Muted fill | black 3% | white 4% |
| Hover fill | black 5% | white 7% |
| Secondary fill | black 4% (6% hover, 8% pressed) | white 6% (9% hover, 12% pressed) |
| Popover | `#ffffff` | `#1f1f22` |
| Raised panel | black 3% | `#1c1c1e` |
| Sidebar, title bar, status bar | `#fafafa` | `#0c0c0d` |

### Primary

The primary action is ink on the surface, not a brand hue.

| Token | Light | Dark |
|---|---|---|
| Primary | `#1f1f1f` | `#e8e8e8` |
| Primary hover | `#333333` | `#ffffff` |
| Primary pressed | `#141414` | `#d4d4d4` |
| On primary | `#ffffff` | `#161618` |

### Status

| Token | Light | Dark |
|---|---|---|
| Danger | `#c4320a` | `#ff8a7a` |
| Warning | `#b25e00` | `#ffb35c` |
| Success | `#1b8049` | `#7dcf9f` |
| Info | `#0070d6` | `#4fb0fe` |
| Text on status | `#ffffff` | `#161618` |

### Selection and focus

| Token | Light | Dark |
|---|---|---|
| Focus ring | `#4d90eb` | `#4174d0` |
| Selected row fill | `#0190fe` at 10% | `#4fb0fe` at 10% |
| Selected row border | `#0190fe` | `#4fb0fe` |

### Full-window pages

A full-window page, such as onboarding or a welcome screen, needs no tokens
of its own: the theme's tokens cover it in both appearances. Read them from
the theme, never as fixed values, and the page follows the dark appearance.

| Part | Token |
|---|---|
| The page | `background` |
| Ink: headings, values | `foreground`, or `look::ink::strong` |
| Quiet text: hints, a lead's second line | `muted_foreground`, or `look::ink::subtle` |
| Hairlines between parts | `border`, or `look::ink::hairline` inside a surface |
| A field's or a card's fill | `muted` for a quiet fill; `look::surface::field` for a field's edge, `look::surface::resting` for a card's |
| A tray that holds a card | `look::ink::tray` (black 2%, white 3% in dark) with a hairline edge, its corners 2px wider than the card's |
| A sidebar beside the page | `sidebar`, with `sidebar_foreground` and `sidebar_border` |
| A selected step | `primary`, its number or check in `primary_foreground` (the `Stepper` paints both) |
| A done step | `primary`, as the `Stepper` paints it, with the line after it in `primary` too; pass a check icon if the page wants one; `success` only where the step's outcome is the point |
| A step still to come | `secondary`, its number in `secondary_foreground` |
| The glow under the main call to action | `look::surface::call_to_action` (the `CallToAction` button draws it) |

### Data palette

Used in order for chart series, and for any other set of categories told
apart by colour alone: agents, lanes, sources, kinds of span. Components
take it from `look::data_palette`, which follows the theme into dark mode;
past the fifth category the colours start again from the first.

Fixed colours stay only where the colour itself carries meaning:

- Status: failed or error in the danger red, waiting or needing a person
  in amber, done in green, in every diagram and timeline.
- The free part of a context or usage meter, in the muted foreground.
- Decorative gradients that are the component's point: the gradient text
  and the gradient floor.
- Views that already colour status in amber and green keep their own
  category colours, since the data palette's second and third colours are
  those same green and amber: the agent timing, the handoff swimlanes, the
  agent metro map, the Petri net and the repository map.
- The reasoning summary, whose six built-in kinds are more than the data
  palette holds.
- Shades that mean a part of one whole rather than separate categories:
  the parts of the context usage grid and the models of the usage summary.
- Colours that carry their own meaning in a view: the memory panel's scope
  pills, the latency range's over-target and latest-hour marks, and a
  renamed file in a file change review.

| # | Light | Dark |
|---|---|---|
| 1 | `#0190fe` | `#4fb0fe` |
| 2 | `#5fc88a` | `#7dcf9f` |
| 3 | `#e8b000` | `#e6c24d` |
| 4 | `#f28a2e` | `#f2a15c` |
| 5 | `#a651f0` | `#b98af0` |

## Shape

| Token | Value | Used for |
|---|---|---|
| Radius | 6px | Controls: buttons, inputs, tags, menu items |
| Radius, large | 10px | Containers: cards, popovers, dialogs |

## Typography

- The typefaces are IBM Plex Sans, IBM Plex Mono and IBM Plex Serif, and the icons are IBM Carbon; Isonomic uses no others. See [brand.md](brand.md) for what each is for and for the wordmark.
- Interface text uses the bundled sans family (`assets::SANS`); code and
  tabular figures use the bundled mono family (`assets::MONO`).
- Long-form reading, such as an article in a read mode, uses the bundled
  serif family (`assets::SERIF`, the theme's `serif_font_family`), in
  regular or medium. Wordmarks, headings, greetings and interface text
  never do.
- Text roles (`look::TextRole`), each a size, a line height and a weight:

| Role | Size / line | Weight | Used for |
|---|---|---|---|
| `text_display` | 32 / 40 | 600 | The largest heading, one to a page or a window |
| `text_heading` | 24 / 32 | 600 | A page heading |
| `text_step_title` | 20 / 28 | 600 | A step's title in a setup or onboarding flow |
| `text_subheading` | 18 / 26 | 600 | A section heading |
| `text_sheet_title` | 16 / 24 | 600 | A sheet's or a clause's title |
| `text_heading_small` | 15 / 22 | 600 | The smallest heading, inside a page or a card |
| `text_title` | 15 / 22 | 500 | Panel and dialog titles |
| `text_lead` | 15 / 24 | 400 | A lead paragraph under a heading |
| `text_message` | 14 / 22 | 400 | A chat message's text, for reading in a thread |
| `text_body_large` | 14 / 20 | 400 | Roomy interface text, such as a setup step's explanation |
| `text_label` | 13 / 20 | 500 | Control labels, row and card titles |
| `text_body` | 13 / 20 | 400 | Running text; the window's default |
| `text_label_small` | 12 / 16 | 500 | Small controls |
| `text_caption` | 12 / 16 | 400 | Hints, meta, secondary lines |
| `text_badge` | 11 / 16 | 500 | Counts and status pills |
| `text_eyebrow` | 10 / 16 | 500 | Small section headings, in capitals, spaced |

- Headings step up in size, not weight: 15, 16, 18, 20, 24 and 32px, all at
  weight 600. `text_heading_small` heads a part of a page or a card;
  `text_title`, at 500, names a panel or a dialog. Long reading pages take
  `text_message`'s looser line.
- Ink levels (`look::ink`) are the foreground at fixed strengths: strong
  (titles, values), muted (quiet controls at rest, about 61% black), icon,
  subtle (hints, the muted-foreground token) and faint (shortcuts, counters).
- Every text colour meets 4.5:1 against the surface it sits on, in both
  themes. Muted text is the lightest grey that does.

## Spacing and density

- Everything sits on a 2px grid. The steps are 2, 4, 6, 8, 12, 16 and 24px.
- Button heights: 24px small, 28px medium (the default), 32px large. Text
  fields are 32px at medium and 36px at large.
- Horizontal padding in a button: 10px (8px beside a leading icon), 8px small
  (6px beside an icon), 12px large (10px beside an icon). The gap between an
  icon and its label is 6px, 4px in a small button. Icons are 16px, 14px in a
  small button. A text field pads 10px each side.

## Elevation

Edges come from a hairline ring, depth from a soft shadow. Borders are not
drawn on raised surfaces.

| Level | Used for | Shadow |
|---|---|---|
| Card (`look::surface::resting`) | Raised controls, cards, the default button | 0.5px ring (black 6%, white 10% in dark), 0 1px 1px -1px at 10% and 0 1px 2px at 5%; the ring firms to 10% (16%) under the pointer |
| Sunken (`look::surface::sunken`) | A quiet chosen surface | A firmer 0.5px ring (black 14%, white 20% in dark) with only the contact shadow, 0 1px 2px at 5% (30%) |
| Chosen card | A picked option card | A 1.5px ring in the text colour, the contact shadow, and an 18px filled check in the top end corner |
| Raised (`look::surface::raised`) | A question waiting for an answer, the front card of a stack | The card level plus 0 10px 28px -12px at 16% (60% in dark) |
| Well (`look::surface::well`) | A recessed area inside a surface | A 0.5px hairline drawn inside the edge |
| Field (`look::surface::field`) | Text fields | 0.5px ring at 8% (14%), firming to 22% (32%) on hover and a full 1px at 28% (30%) with the caret in it; no blue halo |
| Call to action (`look::surface::call_to_action`) | A page's single main call to action | The card level plus 0 8px 24px -6px at 14% (50% in dark), deepening to 20% (60%) under the pointer |
| Popover (`look::surface::floating`) | Menus, popovers, tooltips | 0.5px ring at 10%, plus 0 12px 32px -8px at 16% |
| Modal | Dialogs, drawers | Popover shadow over a dimmed page |

The card, sunken, raised, call to action and field levels drop their soft
shadows when the theme turns shadows off; the ring stays, as it is the edge.
Shadows that carry meaning, such as a status ring, a selected span or a
tilting card, are drawn by their component.

GPUI's shadow blur is the gaussian's deviation, half of what CSS calls the
blur radius, so `look` halves every CSS blur it stands for.

Stacking order, top first: modal, overlays, toasts, page.

## Motion

| Token | Value |
|---|---|
| Ease | `cubic-bezier(0.22, 1, 0.36, 1)` |
| Spring (pop only) | `cubic-bezier(0.34, 1.56, 0.64, 1)` |
| Durations | 140 (fast), 200 (normal), 320ms (slow) in the theme's motion tokens |
| Long duration | 600ms |

- Hover: fills, ink and rings fade over 140ms on the plain ease curve
  (`look::hover_fade`); they never snap.
- Overlays rise 4px and fade in over 160-220ms.
- A pop scales from 0.86 to 1 with the spring curve.
- Rolling digits use the long duration with the ease curve, each digit
  starting 24ms after the one to its right. Nothing else is this slow.
- Under reduced motion the state still changes; the movement does not play.

## Focus

- A 2px ring in the focus colour, shown for keyboard focus only.
- The ring sits 2px outside a control, and 2px inside a row or cell.
- Text fields show no ring: their border steps up to the input-border colour.

## Cursor

- Anything a person can press shows the pointing hand while it can be pressed:
  buttons of every variant, links, checkboxes, switches, radios, toggles, tabs,
  menu items, select and date triggers, accordion headers, pagination, sidebar
  rows, list rows and the clickable parts of extras.
- A disabled or loading control shows the arrow.
- Text fields and selectable text keep the text cursor; elements that cannot be
  pressed set no cursor.
- Components apply this with `PressableExt::pressable(enabled)` from the base
  crate, before the caller's style, so one instance can still override it.
  New code uses it rather than `cursor_pointer()`, so disabled is handled too.
- Something a person drags to move shows the open hand, and the closed hand
  while held: `PressableExt::grabbable(dragging)`. Edges that resize show the
  resize cursor for their axis.
- A pointing hand promises a press, so the surface answers the hover and the
  press too. Library controls draw their own states. A plain row, chip, card or
  bar uses `PressTintExt::press_tint(cx)`, the wash on hover and a stronger wash
  while held, or `press_tint_on(fill, cx)` over a coloured fill. A selected
  surface keeps its selected fill and takes no tint. A text link underlines on
  hover.
- `crates/ui/tests/cursor_rule.rs` checks the sources. A press handler on a
  plain element in a function with no cursor fails it, and so does a pointing
  hand with no hover or press state. Exceptions on purpose, such as a press that
  only stops propagation, are listed with a count and the reason in
  `crates/ui/tests/cursor_rule_baseline.txt`; an entry with no reason fails.
  Entries marked `open:` are known gaps waiting on a design call. That count
  only goes down.

## States

- Disabled: 40% opacity, no hover, no pointer cursor (the arrow).
- Danger actions: a soft danger fill with danger-coloured text, solid only for
  the final confirmation.
- Ghost actions: no fill at rest, the hover fill on hover.

## Icons

- Drawn on a 32px grid and shown at 12, 14, 16 or 20px.
- Muted at rest, ink on hover or when selected.
- Refer to icons by `IconName`; never embed an SVG path in a component.
