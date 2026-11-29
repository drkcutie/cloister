# 50 · The Schedule screen: your repeating week

Design pass for #50 (spec #42), made with the frontend-design skill. Agreed for now; the owner
reviews it afterwards. It stays inside Cloister's identity (`theme.rs`) and #47's sidebar
language: the depth ramp, EB Garamond for the one heading, Source Sans 3 for everything you
operate, Source Code Pro for times and figures, square controls (2 px), tone and a 1 px line,
no shadows.

## Idea

**The week is one picture.** Seven columns side by side on one time axis, Workday Start at the
top and Shutdown Time at the bottom. Deep Slots are solid Depth 4 bars with light ink; other
Slots are pale `surface` boxes with a line. So the shape of your deep work across the week
reads at a glance, as a pattern of dark bars. That pattern is the screen's one bold thing;
everything else (the editor, the notes) is quiet type.

The screen edits the template, not a day: no dates in the grid, no "now" line.

## Layout (content area beside the 240 px sidebar)

```
  Schedule                                              9h 00m deep a week
  The week each evening's draft Day Plan starts from.

  Mon      Tue      Wed      Thu      Fri      Sat      Sun
  3h 00m   3h 00m   2h 00m   3h 00m   –        Rest Day Rest Day
 ┌───────┬────────┬────────┬────────┬────────┬────────┬────────┐
 │09 ████│  ████  │  ████  │  ████  │        │░░░░░░░░│░░░░░░░░│
 │   ████│  ████  │  ████  │  ████  │        │░░░░░░░░│░░░░░░░░│
 │12 ▭▭▭▭│  ▭▭▭▭  │        │  ▭▭▭▭  │        │░░░░░░░░│░░░░░░░░│
 │   ... │        │        │        │        │░░░░░░░░│░░░░░░░░│
 │17     │        │        │        │        │░░░░░░░░│░░░░░░░░│
 └───────┴────────┴────────┴────────┴────────┴────────┴────────┘
  Add      Add      Add      Add      Add

 ┌ the selected Slot ───────────────────┐   When this applies
 │ Tuesday 09:00 – 12:00                │   Tuesdays change from tomorrow.
 │ Deep work______________________      │   Mondays change from Mon 12 Jan.
 │ ■ Deep  Becomes a Deep Session…      │     Today keeps the plan it has.
 │ Earlier Later Shorter Longer         │
 │ Copy Tuesday to every Workday        │   [ Save Schedule ]
 │ Take off the Schedule                │
 └──────────────────────────────────────┘
```

- Heading: "Schedule", `Type::Display` at 48/52 like Settings; under it one `Type::Body` line in
  `ink_2`. Right of the heading, the week's Planned Deep Minutes as `Type::Figure(20)` with
  "deep a week" in `Type::Label` `ink_2` (from `ScheduleForm::deep_minutes_a_week`).
- Column heads: the short day name (`Type::Label`, `ink`), and under it the day's deep time
  (`Type::Figure(13)`, `ink_2`), or "Rest Day" in `ink_3`. A changed day's head gets a 2 px
  `accent` rule under it (the same mark as a selected Settings tab): "this is what Save sends".
- Grid: columns share the width, 8 px apart, 0.8 px a minute. Hour lines 1 px `line`; hour
  figures (`Type::Figure(12)`, `ink_3`) only in the left gutter.
- Deep Slot: `depth(4)` fill, label in `on_deep`, times hidden unless the Slot is tall enough.
  Other Slot: `surface` with a 1 px `line`. Selected: 2 px `depth(3)` border (the focus ring).
  An unlabelled Slot reads "Unlabelled" in `ink_3`.
- Rest Day column: a `sunk` band with no hour lines and no "Add". Workdays and Rest Days are
  set in Settings ▸ Workday; the screen says so under the grid in one `Type::Label` line, as a
  link to that tab.
- "Add" under each Workday column: a quiet text button (`Type::Label`, underlined).
- Below the grid, two columns: the selected Slot's card (`ui::card`, step "01" not used: plain
  heading "Tuesday 09:00 – 12:00") on the left; on the right "When this applies"
  (`ui::eyebrow`), one `Type::Body` line per changed day from `ScheduleForm::change_lines`,
  then the primary button "Save Schedule" (`depth(4)`, like Save Day Plan). With nothing
  changed the right side says "Nothing changed." and the button is disabled.

## Components (CONTRIBUTING ▸ Coding standards)

Built from gpui-kit components, themed from `theme.rs`:

- Buttons are `component::button::Button`: "Save Schedule" is `primary` (gpui-kit's primary is
  themed to `depth(4)` with `on_deep` text, `depth(5)` on hover), the card's Earlier / Later /
  Shorter / Longer are `outline`, "Add a Slot" under each column is `ghost` `small`, and "Copy
  Tuesday to every Workday", "Take off the Schedule" and "Settings ▸ Workday" are `link`
  (themed to plain `ink`).
- Deep is a `component::checkbox::Checkbox` (checked in the themed primary).
- The label is the existing `component::input::Input`; the Slot's frame is `ui::card`, notices
  `ui::notice`, as on the other screens.
- **Hand-drawn: the week grid** (the day columns, hour lines and Slot bars). No gpui-kit
  component lays out positioned blocks on a time axis; it's the same kind of drawing as the
  Day Plan's timeline.

## States

- No Slot selected: the card says how to edit ("Select a Slot, or add one. Up and Down move
  it, Shift+Up and Shift+Down change its end.").
- A refusal (from `ScheduleForm::check`, checked after every edit): `ui::notice`, "what is so",
  above the save button. Saving is refused before anything is sent.
- Saved: brass "recorded" notice "Schedule saved."
- Signed out: the existing "isn't signed in" notice; the grid shows the default week read-only.
- Night: same structure, Night tokens.

## Interaction

- Click a Slot to select it. Up/Down move it 15 minutes, Shift+Up/Down change its end, Tab
  picks the next Slot of that day. The card's buttons do the same.
- No dragging in this first version (the Day Plan has it; the week is edited less often).

## Motion

- The screen fades in with the existing 240 ms `motion::FADE`. Nothing else moves.
