# Soft containers, no pills

> Supersedes the "controls stay cut-cornered" clause of [ADR 0006](0006-rewards-are-a-garden-that-only-grows.md).

Cloister's chrome was cut-cornered: 2px controls and 4px cards. Next to the round, warm illustrations that ADR 0006 brought in, it read as harsh and cramped. We are moving to soft containers with generous spacing, the same on desktop and Android:

- **Four radii, from tokens only.** `NONE` (0) for bands and the Depth Rating. `SMALL` (4) for check boxes, tags and other square controls of 24px or less, so they stay squares. `CONTROL` (8) for buttons, fields and notices. `CARD` (16) for cards, panels and list containers.
- **Inner corners are half the outer.** Anything nested inside a card takes `CONTROL`. A list standing on the page ground is a container itself and takes `CARD`.
- **Still no pills or circles** outside illustrated surfaces. Corners soften, but shapes stay rectangular, so a control never reads as a toggle or a badge.
- **Lists are grouped.** Rows sit in one rounded container with a hairline between them, inset 16px. They are not separate bordered rows or a stack of cards.
- **Cards breathe.** Cards get an even 24px of padding, with 24px between sibling containers and 16px between stacked cards.
- **Tiles lift softly.** *(Added with [doc 59](../design/59-today-is-useful-at-a-glance.md).)* Cards and tiles may stand on a faint, wide shadow instead of a hairline, which reverses doc 47's "tone and a line instead of shadows". No hard or coloured shadows, and controls never get one.

## Considered options

- **Keep cut corners and only loosen the spacing.** Rejected: the hard corners were the main thing that clashed with the illustrations.
- **Pills for buttons and tags.** Rejected: a pill reads as a toggle or a status badge, and enforcement controls must not look playful or negotiable.
- **Separate radii for panels (20) and cards (16).** Rejected: the 4px difference isn't worth a second token.
