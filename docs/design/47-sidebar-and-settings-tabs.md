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
  behind the row (the icon stays Regular: hovering is not selecting).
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
- Tab: `Type::Body` 15 px, `S6` apart, 40 px tall. Unselected `ink_2`, hover `ink`.
  Selected: `ink`, semibold, and a 2 px `accent` rule under the label, sitting on the row's
  1 px `line`. Square, no pills, no fills.
- The tab row's order and titles come from `SettingsSection::ALL` (via `Navigation::tabs`).
- Leaving Settings and coming back reopens the tab you were on (for the window's life).
- Links elsewhere (the running Deep Session's "Blocking" and "Devices & Account") open
  Settings on that tab.
- "Cat & Garden" keeps the glossary's current word; the Garden rename changes it with the rest.

## Motion

- Changing screen or tab fades the content in (the existing 240 ms `motion::FADE`, ease-out),
  keyed by the tab so a tab change is visible. Nothing else moves; the sidebar never animates.

## States

- Night: same structure; the Night tokens apply (accent is the pale teal).
- Not signed in: each tab shows its existing "isn't signed in" notice under the tab row.
