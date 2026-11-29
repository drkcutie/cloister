//! The app's asset source: the vendored Phosphor icons (`assets/icons/phosphor`, MIT), each
//! embedded in both weights. Draw one with [`icon`].
//!
//! A new [`Icon`] variant fails to compile here until its two SVGs are vendored.

use std::borrow::Cow;

use cloister_app_model::{Icon, IconWeight};
use gpui_kit::*;

macro_rules! phosphor {
    ($name:literal) => {
        (
            include_bytes!(concat!("../assets/icons/phosphor/regular/", $name, ".svg")).as_slice(),
            include_bytes!(concat!(
                "../assets/icons/phosphor/fill/",
                $name,
                "-fill.svg"
            ))
            .as_slice(),
        )
    };
}

/// The SVG bytes of `icon` in each weight.
fn svg_bytes(icon: Icon, weight: IconWeight) -> &'static [u8] {
    let (regular, fill) = match icon {
        Icon::Sun => phosphor!("sun"),
        Icon::CalendarDots => phosphor!("calendar-dots"),
        Icon::CalendarCheck => phosphor!("calendar-check"),
        Icon::ChartBar => phosphor!("chart-bar"),
        Icon::Plant => phosphor!("plant"),
        Icon::UsersThree => phosphor!("users-three"),
        Icon::GearSix => phosphor!("gear-six"),
    };
    match weight {
        IconWeight::Regular => regular,
        IconWeight::Fill => fill,
    }
}

const WEIGHTS: [IconWeight; 2] = [IconWeight::Regular, IconWeight::Fill];

/// Serves `icons/phosphor/...` from the binary; nothing else (as before it was registered).
pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        Ok(Icon::ALL.iter().find_map(|&icon| {
            WEIGHTS
                .iter()
                .find(|&&w| icon.path(w) == path)
                .map(|&w| Cow::Borrowed(svg_bytes(icon, w)))
        }))
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        Ok(Icon::ALL
            .iter()
            .flat_map(|&icon| WEIGHTS.map(|w| icon.path(w)))
            .filter(|p| p.starts_with(path))
            .map(SharedString::from)
            .collect())
    }
}

/// `icon` in `weight`, `size` square, tinted `color`.
pub fn icon(icon: Icon, weight: IconWeight, size: Pixels, color: Hsla) -> Svg {
    svg()
        .path(icon.path(weight))
        .size(size)
        .flex_none()
        .text_color(color)
}
