# Desktop layout and motion: UI interview

This pass covers where the main window's page column sits, the motion on a screen or tab change, and how buttons respond when pressed. Blocking rules, copy and screen content stay as they are. Status: complete (confirmed 2026-12-01), built.

## Users and job

- A person on their desktop plans a workday (Today, Schedule, Day Plan), starts Blocks, and adjusts Settings. They visit often and want things quick and calm. A desktop window is typically 1280×800 and at least 900×640.
- What success looks like: the page reads as deliberate and well placed at any window width, and every click is visibly acknowledged without slowing the task.

## Constraints

- Use gpui-kit components first, from CONTRIBUTING.md's coding standards and CLAUDE.md.
- Square controls (2 px radius), tone and lines rather than shadows. See [47](47-sidebar-and-settings-tabs.md).
- Motion today: a screen or tab change fades in (`motion::FADE`, 240 ms, ease-out) and the tab rule glides. "Nothing else moves; the sidebar never animates." See [47](47-sidebar-and-settings-tabs.md) § Motion, [48](48-today.md) and [50](50-schedule.md). **This pass reopens that rule at the user's request.**
- The Cat is the one living thing in the interface. See [51](51-cat-motion-and-reactions.md).
- Celebrations are loud; refusals are not. See ADR 0006.

## Current design evidence

- `sidebar::with_sidebar` (`screens/sidebar.rs:31-50`) gives a `flex_1` scroll area. Every page sets `max_w` (760 for Today, 960 for Settings, Garden, Weekly Review and Cloister, 1120 for Schedule, 560 for Day Plan) but none sets `mx_auto`, so pages sit top-left on wide windows.
- The running-Block view and Onboarding are already centered (`session.rs:80-93`, `onboarding.rs:821+`).
- Button presses only change colour (gpui-kit `Button::active`). gpui-kit has no press-scale hook; gpui-base `motion` (`transition`, `spring`) is available.
- Reduce motion: `cat::reduce_motion()` exists, but `ui::fade_in` ignores it and the app never calls `cx.set_reduce_motion`, so gpui-kit springs don't follow the app's setting.

## Decision table

| Branch | Decision | Detail |
| ------ | -------- | ------ |
| Topology | Q1: the page column is centred both horizontally and vertically in the content area | The user overrode the recommendation (top-aligned). Vertical behaviour for tall or tabbed screens is still open (round 2). |
| Topology | Q2: each screen keeps its own `max_w`, centred | Today 760; Settings, Garden, Weekly Review, Cloister and Friend Garden 960; Schedule 1120; Day Plan 560, with "‹ Back to Today" inside its column. |
| Motion | Q3: a screen or tab change fades in and rises 6 px, about 220 ms, ease-out quint | The same for sidebar screens and Settings tabs. No direction. Replaces 47's fade-only rule. |
| Interaction | Q4: a button press scales to 0.96 over about 70 ms, ease-out, and darkens one step; on release it springs back over about 180 ms | Built as one `ui::` wrapper over gpui-kit `Button`; the square shape stays. |
| Topology | R2 Q1: centre vertically while the page fits; once it's taller than the window it starts at the top and scrolls. Settings and Schedule always start at the top. | Keeps the Settings tab row still across tabs. Centred vertically: Today, Garden, Weekly Review, Cloister, Friend Garden, Day Plan. |
| Interaction | R2 Q5: a button's hover colour eases in over about 120 ms, ease-out | Applies to the same controls as the press response. |
| Accessibility | R2 Q2: under reduce-motion, every motion is instant; colour changes stay | `ui::fade_in` and `ui::press` check `cat::reduce_motion()`. `CLOISTER_REDUCE_MOTION` also overrides gpui-kit's own flag (`cat::apply_reduce_motion_override`). |
| Interaction | R2 Q3: the press response applies to every gpui-kit `Button` and to sidebar entries, but not to tabs, checkboxes, switches, ButtonGroup segments or link-styled buttons | Tabs, checkboxes and switches already animate. Links are text, not keys. |
| Motion | R2 Q4: the rise replaces `ui::fade_in` everywhere | Main window, onboarding, the running-Block view, and the onboarding mirrors and scenes. |
| Interaction | Q5: sidebar entries get the same press response; the selection jumps (no glide) | The sidebar otherwise stays still. |

## Open questions

None.

## Round 1: Q1–Q6

Prototype: `round-1.html` (outside the repo, in the session scratchpad).

### Q1: Where the page sits (changed)

Recommended: centred horizontally, top-aligned. **The user chose B: centred both ways.**

### Q2: Column width per screen (accepted)

### Q3: Screen and tab change (accepted): fade plus a 6 px rise

### Q4: Button press (accepted): press-in plus a spring back

### Q5: Sidebar entries (accepted): press response; the selection jumps

### Q6: Reduce motion: no answer yet

## Round 2: Q1–Q5

Prototype: `round-2.html` (session scratchpad).

### Q1: Tall and tabbed screens (accepted)

Centre while the page fits; Settings and Schedule start at the top.

### Q5: Hover colour (accepted): eases in over about 120 ms

### Q2: Reduce motion (accepted). Q3: Press on Buttons and sidebar entries (accepted). Q4: Rise everywhere (accepted).

The user said: "go be creative i agree with u all".

## Final design

```
┌──────────┬──────────────────────────────────────────────────────┐
│ Cloister │                                                      │
│ ▓Today▓▓ │           Today                                      │
│ Schedule │           Tuesday 1 December                         │
│ Day Plan │           ┌──────────────────────────────────┐       │
│ …        │           │ Deep work · Thesis ch. 3  09:00  │       │
│          │           └──────────────────────────────────┘       │
│          │           [ Begin a Deep Session ]  ← sinks on press │
│  (Cat)   │                                                      │
└──────────┴──────────────────────────────────────────────────────┘
   still        column centred across, and top to bottom while it fits
```

## As built: where it differs from the decisions

- **The press is a sink, not a scale.** GPUI 0.3 can transform SVGs but not boxes, so a 0.96 scale isn't possible without forking gpui-kit. Instead, `ui::press` moves the button down 1.5 px with a stiff spring (`motion::PRESS_DOWN`), then springs it back with a little overshoot (`motion::PRESS_UP`, damping 0.45), on top of the variant's press colour.
- **Sidebar entries don't press yet.** gpui-kit's `SidebarMenuItem` exposes no mouse-down hook, so they keep the colour-only press. Adding the press needs a change upstream in gpui-kit.
- **Hover colour still snaps.** gpui-kit's `Button` registers its hover colour as an instant style refinement, so easing it would mean forking `Button`. R2 Q5 is deferred for the same upstream reason.
- **Day Plan** has no 560 column. It is a full-width editor, so it is capped at 1120, centred and top-aligned like the Schedule, with "Back to Today" inside its column.

## Later additions (2026-12-03)

A survey for spots where content still appeared or changed instantly added four motions. All of them reuse the tokens above and follow reduce-motion.

- **Notices that something the person did raised** (saved, refused, recorded) arrive like a screen: they fade in and rise 6 px over 220 ms (`ui::notice_arriving`, keyed on the text). Notices that are part of a page from the start still use `ui::notice` and are simply there.
- **Check boxes** (`ui::check_square`, drawn by hand): when one changes, the fill fades and the inner square grows from 4 to 8 px over 140 ms (`motion::CHECK`), ease-out. The first time it's drawn it's simply there.
- **A Slot just added** to the Day Plan or the Schedule arrives on its timeline (`ui::arrive_at`). Removal stays instant, because GPUI has no exit animation.
- **Android matches desktop.** Screens fade and rise (the tab row stays still and only the tab's content arrives). `CommitButton` and `QuietButton` sink 1.5 dp and spring back instead of rippling, and darken while pressed. Notices and `SquareCheck` follow the desktop rules above. The tokens are in `Motion` (`Theme.kt`).

Considered and left out: a glide on the sidebar selection (core navigation; see Q5), rolling countdown digits (numbers people read), a stagger on Today (seen many times a day), and a scale on the Begin dialog (built around holding a key).
