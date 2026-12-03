# 47 · Sidebar with Phosphor icons, and Settings as one entry with tabs

Design pass for #47 (spec #42), made with the frontend-design skill. Agreed for now; the owner
reviews it afterwards. It stays inside Cloister's existing identity (`theme.rs`): the depth
ramp, brass for records, EB Garamond for display, Source Sans 3 for everything you operate,
square controls (2 px radius), tone and a line instead of shadows.

## Idea

One mark says where you are: **the selected entry's icon is filled**. Everything else in the
sidebar is quiet line icons in a muted ink. No coloured pills, no left bars, no badges. The
fill is the single bold thing; the rest stays disciplined.

## Sidebar (240 px, `sunk`)

```
┌──────────────────────────┐
│ [icon] Cloister          │  wordmark (unchanged)
│                          │
│ ☀  Today                 │  ← entries, 40 px rows, 2 px apart
│ ▦  Day Plan              │     (until Today shows the plan, #48)
│ ▥  Weekly Review         │
│ ✿  Garden                 │
│ ⚇  Cloister              │
│ ⚙  Settings              │
│                          │
│ DEEP HOURS               │  unchanged below
│ 12.5 h  this week        │
│ …                        │
│ ■ Online                 │  (the Cat takes the bottom spot in #51)
└──────────────────────────┘
```

- Order and labels come from the app model (`Navigation::sidebar`). Settings is the last
  entry, in the same list: no "Settings" eyebrow and no sub-pages in the sidebar any more.
- Row: 40 px high, `S3` horizontal padding, icon 20 px, `S3` gap, label `Type::Body` at 15 px.
- Unselected: Phosphor **Regular**, icon in `ink_3`, label in `ink_2`. Hover: `surface` tone
  behind the row and the label in `ink` (the icon stays Regular and `ink_3`: hovering is not
  selecting).
- Selected: Phosphor **Fill**, icon in `accent` (Depth 4 by day, the pale teal by Night),
  label in `ink` at semibold, `surface` tone behind the row.
- Icons (Phosphor 2.1.1, MIT, vendored in `desktop/crates/cloister-app/assets/icons/phosphor`):

  | Entry         | Icon             | Why                                   |
  |---------------|------------------|---------------------------------------|
  | Today         | `sun`            | the day you're in                     |
  | Day Plan      | `calendar-check` | one day's planned Slots               |
  | Weekly Review | `chart-bar`      | the week's Deep Hours, looked back on |
  | Garden         | `plant`          | it grows a piece at a time            |
  | Cloister      | `users-three`    | your Friends                          |
  | Settings      | `gear-six`       | the plain, expected mark              |

  Schedule (#50) is expected to take `calendar-dots` (a repeating week), placed after Today.

## Settings screen

```
  Settings                                     Display, 48/52, serif

  Workday   Blocking   Cloister   Cat & Garden   Devices & Account
  ═══════───────────────────────────────────────────────────────  1 px line, 2 px accent under the tab

  The shape of your day: your Workdays, when …  the tab's line (Body, ink_2)

  [the section's fields, with their loosening notes, as before]
```

- One heading, "Settings", then the tab row, then the selected section's one-line description,
  then its content. The section's line and every loosening note stay exactly as they were.
- Tab: Source Sans 3 at 16 px (gpui-kit's Large tab), 20 px apart, 44 px tall. Unselected
  `ink_2`, hover `ink`. Selected: `ink`, semibold, and a 2 px rule under the label in the
  theme's primary (Depth 4, the same as `accent` by day), sitting on the row's 1 px `line`.
  An underline: no pills, no fills (ADR 0009).
- The tab row's order and titles come from `SettingsSection::ALL` (via `Navigation::tabs`).
- Leaving Settings and coming back reopens the tab you were on (for the window's life).
- Links elsewhere (the running Deep Session's "Blocking" and "Devices & Account") open
  Settings on that tab.
- "Cat & Garden" keeps the glossary's current word; the Garden rename changes it with the rest.

## Motion

Revised by [55](55-desktop-layout-and-motion-interview.md).

- Changing screen or tab brings the content in: it fades in as it rises 6 px (`ui::fade_in`, `motion::ARRIVE` 220 ms, ease-out), keyed by the tab so a tab change is visible. Only the content area moves; the sidebar stays still. The selected tab's rule glides to the new tab (gpui-kit's own indicator, a 280 ms spring).
- A pressed button sinks 1.5 px and springs back on release (`ui::press`) on top of its press colour. See 55.
- Under the system's reduce-motion setting all of this is instant.

## States

- Night: same structure; the Night tokens apply (accent is the pale teal on the selected
  screen's icon). The tab rule stays Depth 4 by Night: see Components.
- Not signed in: each tab shows its existing "isn't signed in" notice under the tab row.

## Components

Built on gpui-kit (CONTRIBUTING.md, "gpui-kit components first"), themed from `theme.rs`
(`use_palette` sets gpui-kit's `sidebar*` and `tab*` colours through `Theme::update`). The app
model (`Navigation`) still decides what is listed and what is selected.

- **Sidebar**: `component::sidebar::Sidebar`, not collapsible, 240 px. Background `sidebar` =
  `sunk`; its edge line `sidebar_border` is also `sunk`, so there is no visible line (as before).
  - Header: the wordmark.
  - Content (scrolls if the window is short): a `SidebarMenu` of `SidebarMenuItem`s, one per
    `Navigation::sidebar` entry, `active` on the selected one (`sidebar_accent` = `surface`,
    `sidebar_accent_foreground` = `ink`; others `sidebar_foreground` = `ink_2`). Each item is
    restyled to the rows above: `min_h` 40 px over the component's 28, `S3` padding and gap,
    15 px; the selected label is semibold through `label_style`.
  - Then this week's record (Deep Hours, the Quit-Social Block): an app `SidebarItem` (`Record`
    in `sidebar.rs`) so it stays under the screens. It isn't a menu row (nothing in it is
    clicked), so it is drawn as type, as before.
  - Footer: the sync status, then the Cat at the very bottom.
  - Insets: the component pads 12 px; the app adds 8 px so content still lines up 32 px in.
- **Icons**: Phosphor, through gpui-kit's `Icon` (`Icon::new(icons::Phosphor(icon, weight))`,
  20 px, tinted per state). The app's asset source serves the vendored Phosphor SVGs and falls
  back to gpui-kit's bundled icons for its own components (Checkbox tick, Spinner, Dialog close).
- **Settings tabs**: `component::tab::TabBar`, `underline()`, `large()`, one `Tab` per
  `Navigation::tabs` entry; `selected_index` from the model, `on_click` calls `show_tab`.
  `tab_foreground` = `ink_2`, `tab_active_foreground` = `ink`, the bar's line is `border` =
  `line`.

What didn't fit a component, and why:

- **The tab rule's colour by Night.** The underline indicator is painted from the theme's
  primary token, which is Depth 4 for every primary button. Making it the Night `accent` would
  repaint every primary button by Night too, so the rule stays Depth 4. The selected tab still
  reads by its ink and semibold label.
- **Tab size and spacing.** The TabBar fixes its gap and height per size; Large (20 px apart,
  44 px, 16 px text) is the closest to the hand-drawn 24 px, 40 px, 15 px, and is used as is.
- **Deep Hours / Quit-Social record and the Cat**: no gpui-kit component is a "figure with a
  caption" or an illustrated figure; they stay hand-drawn inside the Sidebar's slots.
