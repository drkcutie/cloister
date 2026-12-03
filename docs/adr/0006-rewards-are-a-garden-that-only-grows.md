# Rewards are a Garden that only grows

> Partly superseded by [ADR 0007](0007-the-dachshund-misses-you.md): the companion is now a dachshund whose length is the reward, and it may miss you. Nothing earned is ever taken away.

Spec #1 said nothing in Cloister bounces or celebrates. We are reversing that, because the app felt cheap and stagnant and left the moments after a commitment with no payoff. Cloister now rewards you, but only in one shape: your **Garden**, a garden that grows from your **Deep Hours** and is home to your **Cat**.

- **Growth comes from Deep Hours alone**, never from the **Depth Rating**. If the Depth Rating earned rewards, people would rate generously and the **Weekly Review** would stop being honest.
- **Nothing is ever taken out.** A **Fell Off** day or a **Breach** pauses growth without removing anything. A **Milestone** piece stays even after its **Streak** ends (ADR-0005).
- **The Cat never reacts negatively.** It responds to what you did, never to what you didn't. Disappointment would be the "pressured evaluation" the research warns erodes intrinsic motivation (`docs/research/deep-work-accountability.md`). During a **Deep Session** it sleeps and doesn't react.
- **Celebrations are loud; refusals are not.** Ending a Deep Session, completing the Shutdown Ritual, the Weekly Review and Milestones each get motion, sound and warm words. Enforcement copy keeps the firm voice ("Ends at 11:00. Can't be cancelled."), because a playful refusal reads as negotiable.
- **Illustrations may be round.** Illustrated surfaces (the Cat, the Garden, the celebration layer) may use round shapes; controls stay cut-cornered. *(Superseded by [ADR 0009](0009-soft-containers-no-pills.md): controls and containers now have soft corners, though still never pills.)*
- **The server works out the Garden** from recorded Deep Sessions (ADR-0004), so it can only grow, looks the same on every **Device** and can't be inflated by a modified client.
- **Sharing is opt-in and off by default.** When it's on, **Friends** can open your Garden from your name to view it. **Receipts** don't change, and nothing ranks or compares Gardens.

## Considered options

- **Keep spec #1's restraint and only polish it.** Rejected: restraint alone left the app feeling empty, with no payoff.
- **Points, badges or unlockable themes.** Rejected: expected rewards that depend on performance are what the research says undermines motivation, and badges invite comparison.
- **A mascot that shows disappointment (Duolingo-style).** Rejected: it motivates through guilt.
- **Growth weighted by Depth Rating.** Rejected: self-reported ratings would inflate.
