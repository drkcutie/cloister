//! The ⓘ beside a term on Today: a plain, short version of its glossary entry, shown on hover
//! (doc 59, R5 and R6). Each tile titled with a glossary term carries one; Up next, Today's
//! plan and the Dachshund get none.

/// A term Today explains on hover.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Info {
    ShutdownTime,
    DeepHours,
    /// The graph tile's squares.
    Graph,
    Streak,
    LooseEnds,
}

impl Info {
    /// What the ⓘ says.
    pub fn text(self) -> &'static str {
        match self {
            Info::ShutdownTime => {
                "When the workday ends. Work tools are blocked until tomorrow's Workday Start, \
                 after the Shutdown Ritual."
            }
            Info::DeepHours => {
                "Time spent in Deep Sessions. Every one counts, however deep it felt. \
                 Your weekly target is set in the Weekly Review."
            }
            Info::Graph => {
                "Today measures your Deep Hours against your Daily Target, set in Settings. \
                 Week, Month and Year count them in tally marks, one for each hour; a brass dot \
                 marks a day that met your target."
            }
            Info::Streak => "Workdays in a row you kept your own plan. Rest Days never break it.",
            Info::LooseEnds => {
                "Loose Ends are unfinished tasks, unanswered messages, and unmade decisions \
                 that linger in the back of your mind and drain your cognitive capacity.\n\n\
                 Write them down and they stop nagging you. They come back in tonight's \
                 Shutdown Ritual, where you can plan them into tomorrow."
            }
        }
    }
}
