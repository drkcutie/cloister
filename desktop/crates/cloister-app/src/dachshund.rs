//! The dachshund's one-shot clips (ADR 0011): an animated WebP that plays once when it comes
//! on screen and again when the pointer comes to rest on the dog, then holds its still. Under
//! the system's reduce-motion setting only the still is shown.
//!
//! GPUI's `img()` loops an animated WebP for ever and ignores its loop count, so a clip swaps
//! the animation for the still once its frames have played through once (their delays, read
//! from the decoded file, so a re-export can't leave a stale length here).

use std::sync::{Arc, LazyLock};
use std::time::{Duration, Instant};

use gpui_kit::*;

/// A clip's two images and its canvas: the exporter crops each clip to what moves and writes
/// it at 2x, so the canvas is the file's size halved.
pub struct Clip {
    anim: &'static LazyLock<Arc<Image>>,
    still: &'static LazyLock<Arc<Image>>,
    canvas: Size<Pixels>,
}

static CURIOUS_ANIM: LazyLock<Arc<Image>> = LazyLock::new(|| {
    Arc::new(Image::from_bytes(
        ImageFormat::Webp,
        include_bytes!("../assets/dachshund/curious.webp").to_vec(),
    ))
});
static CURIOUS_STILL: LazyLock<Arc<Image>> = LazyLock::new(|| {
    Arc::new(Image::from_bytes(
        ImageFormat::Png,
        include_bytes!("../assets/dachshund/curious-still.png").to_vec(),
    ))
});

/// `curious`: sitting in the cloak, the dog tilts their head one way, blinks, and tilts it
/// back (72 frames, 3 s). For an empty page. 246 × 271 at 2x, the height rounded up to a
/// whole pixel.
pub const CURIOUS: Clip = Clip {
    anim: &CURIOUS_ANIM,
    still: &CURIOUS_STILL,
    canvas: Size {
        width: px(123.),
        height: px(136.),
    },
};

static GOAL_MET_ANIM: LazyLock<Arc<Image>> = LazyLock::new(|| {
    Arc::new(Image::from_bytes(
        ImageFormat::Webp,
        include_bytes!("../assets/dachshund/goal-met.webp").to_vec(),
    ))
});
static GOAL_MET_STILL: LazyLock<Arc<Image>> = LazyLock::new(|| {
    Arc::new(Image::from_bytes(
        ImageFormat::Png,
        include_bytes!("../assets/dachshund/goal-met-still.png").to_vec(),
    ))
});

/// `goal-met`: sitting in the cloak with the hood down, the dog crouches, hops with a happy
/// squint while the clasp glints and two stars pop, lands, and holds a proud pose (60 frames,
/// 2.5 s). For the Daily Target met (#69). 212 × 212 at 2x.
pub const GOAL_MET: Clip = Clip {
    anim: &GOAL_MET_ANIM,
    still: &GOAL_MET_STILL,
    canvas: Size {
        width: px(106.),
        height: px(106.),
    },
};

/// How long `goal-met` plays before it holds its still.
pub const GOAL_MET_LENGTH: Duration = Duration::from_millis(2500);

/// `clip`, filling its parent, driven by someone else's clock: its animation while `playing` says how far along a
/// play is (`started` tells one play from the next, so each begins at frame 0), else its still.
/// Under reduce motion, only the still.
pub fn played(
    clip: &'static Clip,
    playing: Option<(u64, Duration)>,
    length: Duration,
) -> AnyElement {
    // It fills the room it is given; the files are square at 2x.
    let frame = div().size_full();
    match playing.filter(|(_, at)| *at < length && !crate::cat::reduce_motion()) {
        Some((play, _)) => frame
            .child(
                img((*clip.anim).clone())
                    .id(ElementId::NamedInteger("clip-play".into(), play))
                    .size_full(),
            )
            .into_any_element(),
        None => frame
            .child(img((*clip.still).clone()).size_full())
            .into_any_element(),
    }
}

/// When the clip last started (none until its frames are decoded), and how many times it
/// has, so each play starts from its first frame.
struct Play {
    started: Option<Instant>,
    count: u64,
}

/// A clip on screen under `id`.
#[derive(IntoElement)]
pub struct ClipView {
    id: SharedString,
    clip: &'static Clip,
}

pub fn clip(id: impl Into<SharedString>, clip: &'static Clip) -> ClipView {
    ClipView {
        id: id.into(),
        clip,
    }
}

impl RenderOnce for ClipView {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let ClipView { id, clip } = self;
        let still = || img((*clip.still).clone()).size_full();
        let frame = div()
            .id(id.clone())
            .flex_none()
            .w(clip.canvas.width)
            .h(clip.canvas.height);
        if crate::cat::reduce_motion() {
            return frame.child(still());
        }
        let play = window.use_keyed_state(id.clone(), cx, |_, _| Play {
            started: None,
            count: 0,
        });
        // Decoding the frames takes a moment: until they're ready the dog sits still, and the
        // clip's clock only starts once they are (the asset cache redraws the view then).
        let Some(frames) = (*clip.anim).clone().use_render_image(window, cx) else {
            return frame.child(still());
        };
        let length: Duration = (0..frames.frame_count())
            .map(|i| Duration::from(frames.delay(i)))
            .sum();
        // GPUI holds an animation still while its window is in the background, so a play only
        // runs while the window is in front: it waits for it, and one cut short by the window
        // going to the back starts again from its first frame when it comes forward (GPUI
        // redraws the window then).
        let active = window.is_window_active();
        play.update(cx, |p, _| match p.started {
            None if active => p.started = Some(Instant::now()),
            Some(at) if !active && at.elapsed() < length => {
                p.started = None;
                p.count += 1;
            }
            _ => {}
        });
        let (playing, count) = {
            let p = play.read(cx);
            (p.started.is_some_and(|at| at.elapsed() < length), p.count)
        };
        let image = if playing {
            // Its own id per play: the frame GPUI is on lives under the id, and a fresh one
            // starts at frame 0. While it plays it asks for frames, so the view redraws and
            // swaps in the still once the clip is over.
            img((*clip.anim).clone())
                .id(ElementId::NamedInteger(format!("{id}-play").into(), count))
                .size_full()
                .into_any_element()
        } else {
            still().into_any_element()
        };
        frame
            .on_hover(move |hovered, window, cx| {
                if *hovered && window.is_window_active() {
                    play.update(cx, |p, cx| {
                        if p.started.is_some_and(|at| at.elapsed() >= length) {
                            p.started = Some(Instant::now());
                            p.count += 1;
                            cx.notify();
                        }
                    })
                }
            })
            .child(image)
    }
}
