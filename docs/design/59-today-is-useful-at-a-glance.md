# 59 · Today is useful at a glance: interview

Revisits [48](48-today.md). Today felt empty and not premium: a date, the day line, two
figures, the Slots and a button. This pass makes it useful before any Deep Session starts,
brings the Dachshund onto it, and gives it motion. Status: complete (confirmed 2026-12-03).
Prototype: [59-today-prototype.html](59-today-prototype.html), a throwaway HTML mock-up of the layout,
wording and motion (not GPUI code).

## Decision table

| Branch | Decision | Detail |
| ------ | -------- | ------ |
| Scope | R1 Q1: desktop first; Android follows the same design principles | Desktop is the harder motion constraint (doc 55), so the design is settled there. |
| Target | R1 Q2: the calm Workday, before any Deep Session | Today must be useful from the moment it opens, not only once a session runs. |
| Companion | R1 Q3: the Dachshund comes onto Today as its focal point | Reverses 48's "Today draws no Cat of its own". Never inside warnings or enforcement copy (ADR 0007). |
| Content | R1 Q4: Today gains Up next, a week strip with the Streak, Loose Ends, the Dachshund's growth, and a cloister glance | Each of these opens further questions (round 2). |
| Motion | R1 Q5: undecided | To be decided with a prototype. |
| Layout | R3: bento layout A | A top strip (date, Shutdown countdown, day line), then a 4×2 grid: Up next (dark, two tiles wide), Today's plan, Loose Ends (two tiles tall, with the cloister glance at its foot), the Dachshund, Deep Hours, the week. |
| Wording | R4: the term stays **Loose Ends**; its tile title carries an ⓘ that explains it on hover | The user found the term unclear, considered renaming it, and chose to explain it instead. Built from gpui-base `Tooltip` and the Phosphor `info` icon. |
| Wording | R5 Q1: Loose Ends tooltip copy | "**Loose Ends** are anything still on your mind: an email you owe, a call to make. Write them down and they stop nagging you. They come back in tonight's Shutdown Ritual, where you can plan them into tomorrow." |
| Wording | R5 Q2: every tile titled with a glossary term gets an ⓘ | Deep Hours, Streak, the week marks (Locked In / Fell Off), the Shutdown Time countdown, Loose Ends. Each is a plain short version of its glossary entry. Up next, Today's plan and the Dachshund get none. |
| Interaction | R5 Q3: ⓘ in `ink_3`, darkens on hover; tooltip after about 300 ms, then no delay between ⓘs | gpui-base `TooltipDefaults` show delay and grace period; quick fade, instant under reduce-motion. |
| Wording | R6 Q1: tooltip copy | Deep Hours: "Time spent in Deep Sessions. Every one counts, however deep it felt. Your weekly target is set in the Weekly Review." Streak: "Workdays in a row you kept your own plan. Rest Days never break it." Week marks: "Filled: Locked In, you kept your plan. Dashed: Fell Off, the day got away. That's about the day, not you." Shutdown Time: "When the workday ends. Work tools are blocked until tomorrow's Workday Start, after the Shutdown Ritual." |
| Look | R6 Q2: soft lift, one big figure per tile, a 7-day sparkline on Deep Hours, a dark Up next tile; no percentages, no check circles | The lift is recorded in ADR 0009. |
| Layout | R6 Q3: one screen at the minimum window; the lists scroll inside their tiles | Below 900 px wide: two columns, and only then does the page scroll. |
| Motion | R6 Q4: Arrive & change | Tiles rise in staggered, the day line and week marks draw in, figures count up with a brass flash, a let-go item folds away, the now tick glides. Only the Dachshund loops (breathing). Everything is instant under reduce-motion. Replaces 48's "nothing else moves". |
| Domain | R6 Q5–Q6: a Loose End can be captured any time and let go from Today | Letting one go removes it; the Ritual shows only what's open. GLOSSARY.md updated. The backend already supports both. |
| Content | R6 Q7: the cloister glance hides when you're in no cloister, and shows Friends' closed days only | |
| Companion | R6 Q8: the dog's tile shows its day states now; length growth is a separate backend issue | Idle, perk on Begin hover, missing-you after a Fell Off day, curled-up after the Ritual, rest-day. |
| Layout | R6: Today's plan is bigger than Loose Ends | The plan takes the tall column; Loose Ends becomes one tile. |
| Companion | R7: Biscuit's main job is body double, with mirror and record as support | It keeps you company at work. One line in its voice on Today, rewritten only at state changes (never in refusals, ADR 0007). Clicking it gets a wiggle and no reward; repeated clicks get calmer. Length stays the reward (ADR 0007). |
| Content | R8: the week strip becomes a GitHub-style graph of days | Open: span, shading, the Streak (round 9). |
| Layout | R9 (distill): the header is one line: "Thursday 3 December" beside the day line | Removed the "Thursday · Workday" eyebrow (weekday merged into the title; "Workday" is the default and only Rest Day and Evening Lockdown are named). "Shutdown Time … at 17:00" moved under the day line's end, so 17:00 appears once, with its ⓘ. |
| Content | R9: the graph tile switches Week · Month · Year, with the period's total Deep Hours on top | Replaces "Last 13 weeks". Week: seven days. Month: a calendar of the month. Year: twelve months, each shaded by its total. Open: the default period. |
| Format | R9: times show as 12-hour ("1:00 PM") | Today currently hardcodes 24-hour (`format.rs`). Open: app-wide or Today only, and whether to follow the system setting. |
| Content | R10 Q1: the graph opens on This week, then remembers the last period chosen | |
| Content | R10 Q2: the Deep Hours tile shows today only | The week total lives in the graph tile, so each fact appears once. |
| Format | R10 Q3: 12-hour time by default, with a Settings option to switch to 24-hour | App-wide, on both apps, replacing the hardcoded 24-hour in `format.rs`. |
| Layout | R10 Q4: a Rest Day or Evening Lockdown adds a tag after the date; a Workday has none | "Thursday 3 December · Rest Day". |
| Content | R11 Q1: the graph is shaded by Deep Hours on fixed steps | None / under 1h / 1–2h / 2–3h / 3h+ on the depth ramp (a month in Year view by its total). Locked In / Fell Off appear only in the hover tooltip ("Tue 1 Dec · 2.5 Deep Hours · Locked In"). |
| States | R11 Q2: with no deep Slot left, Up next shows the next Slot of any kind; with nothing left, "Shutdown Time at 5:00 PM" and a quieter Begin | The tile never goes empty. |
| States | R11 Q3: a running Deep Session still takes over Today | The bento shows only when no session runs. |
| States | R11 Q4: nothing planned: the plan tile says "Nothing is planned today." with Plan today; Up next says "Plan today, or begin a Deep Session" | Since: the plan tile shows the Dachshund's `curious` clip, "What matters today?" and "Plan a deep Slot, and <name> will keep you company." Its own Plan today button went, since Up next already offers it (doc 48 ▸ States). |
| States | R11 Q5: Evening Lockdown and Rest Days keep the bento's shape, with tiles swapped in place | Up next: "Tomorrow at 9:00 AM" or "Begin the Shutdown Ritual" while due. Plan: tomorrow's, read-only. Biscuit curled up or sunbathing. Night theme. |
| Deferred | R8: extra animation and flourishes for the Deep Hours tile | A later pass. |
| Layout | R2: a bento of tiles that shows everything without scrolling | The user rejected the scrolling 760 px column from 48. Reference: a fitness-app bento with one large figure per tile, 7-day sparklines, a week drawn as check circles, and a dark featured tile. |

## Facts found

- Loose Ends can already be captured and closed (removed) at any time: the rules engine has `CaptureLooseEnd` and `CloseLooseEnd`, used today only by the Shutdown Ritual. "Let go" is `CloseLooseEnd`.
- The Dachshund's length isn't computed anywhere yet; ADR 0004/0007 put it on the server.
- The Dachshund is drawn at one fixed length, and only the old Cat poses play (`cat_rig.rs`).
  `missing-you`, `curled-up`, `rest-day` and the live stretch are designed (doc 56) but not built.
- gpui-base 0.10 has a `Tooltip`; the app's Phosphor icon set includes `info`.
- The code still says "Cat" (`cat_watches`, `sidebar.rs`); the glossary says Dachshund.

## Hand-drawn

CLAUDE.md: gpui-kit components first; hand-draw only what no component covers. Every other piece of
Today is a gpui-kit component (buttons, the Week · Month · Year `ButtonGroup`, the ⓘ `Button` with its
tooltip, square `Tooltip`s, the Loose Ends `Input` and `Checkbox`). These are drawn by hand, in
`desktop/crates/cloister-app/src/screens/today/`, with their sizes in `theme::today`:

| Piece | Where | Why no gpui-kit component covers it |
| --- | --- | --- |
| The day line and the now tick | `header.rs` (`band`) | `Progress` is one value filling from the left. The day line is many Slots at their own spans (deep ones in depth, others in the line colour, done ones quieter) on one band, each drawing in on arrival, with a tick standing over the band at now. `Slider` is a control; this is read-only. |
| The graph's squares | `graph.rs` (`square`, `squares`) | gpui-component's charts (area, bar, line, pie, radar, sankey, candlestick) have no calendar heatmap, and `Calendar` is a date picker. The squares are shaded on the depth ramp by fixed steps, Rest Days outlined, today ringed in brass, each with its own hover text and fill-in order. |
| Friends' initials | `graph.rs` (the cloister glance) | `Avatar` is always a circle (ADR 0009: no circles) and colours each initial by a hash of the name, outside the palette. The initial here is a `radius::SMALL` square in the sunk tone. |
| Tags ("Deep", "Rest Day", "Evening Lockdown") | `plan.rs` (`deep_tag`), `up_next.rs` (`eyebrow`), `ui::tag` | `Tag` comes nearest, but sets its own text size (rem-based), line height, padding and corner from its `Size`, all of which would be overridden to sit on the type scale (`Type::Tag`, `Type::Label`) at the row's 20 px height. Candidate to move onto `Tag` with those overrides once a screen can be checked side by side. |
| Biscuit | `biscuit.rs`, `cat_rig.rs` | An illustrated surface (ADR 0006): the Dachshund's layered SVG parts placed and moved by the app's own rig (poses, idle loops, click reactions). No component draws a character. |

## Open questions

None.

## Work (R11 Q6)

1. The Today bento on desktop: layout, header, tiles, ⓘ tooltips, motion, states.
2. Loose Ends: capture any time and let go (backend and both apps).
3. The Week · Month · Year graph.
4. Biscuit's tile: day states, voice line, click reaction.
5. Biscuit's length on the server (ADR 0007).
6. A 12-hour / 24-hour setting (both apps).
7. Today on Android, following this doc's principles.

Issue 1 does not wait on the others: tiles whose data isn't ready show what exists today.
