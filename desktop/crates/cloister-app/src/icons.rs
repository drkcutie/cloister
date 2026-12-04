//! The app's asset source: the vendored Phosphor icons (`assets/icons/phosphor`, MIT), each
//! embedded in both weights, and behind them gpui-kit's own bundled icons (the Checkbox tick,
//! the Spinner, a Dialog's close button...), which its components ask for by their own paths.
//! Draw a Phosphor icon through gpui-kit's `Icon` with [`Phosphor`]:
//! `Icon::new(Phosphor(icon, weight))`.
//!
//! A new [`Icon`] variant fails to compile here until its two SVGs are vendored.

use std::borrow::Cow;

use cloister_app_model::{Icon, IconWeight};
use gpui_kit::component::IconNamed;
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
        Icon::ChartBar => phosphor!("chart-bar"),
        Icon::Plant => phosphor!("plant"),
        Icon::UsersThree => phosphor!("users-three"),
        Icon::GearSix => phosphor!("gear-six"),
        Icon::Info => phosphor!("info"),
        Icon::Plus => phosphor!("plus"),
        Icon::ArrowElbowDownLeft => phosphor!("arrow-elbow-down-left"),
        Icon::X => phosphor!("x"),
    };
    match weight {
        IconWeight::Regular => regular,
        IconWeight::Fill => fill,
    }
}

const WEIGHTS: [IconWeight; 2] = [IconWeight::Regular, IconWeight::Fill];

/// Serves `icons/phosphor/...` from the binary, and everything else from gpui-kit's bundle.
pub struct Assets;

impl Assets {
    fn phosphor(path: &str) -> Option<&'static [u8]> {
        Icon::ALL.iter().find_map(|&icon| {
            WEIGHTS
                .iter()
                .find(|&&w| icon.path(w) == path)
                .map(|&w| svg_bytes(icon, w))
        })
    }
}

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        match Self::phosphor(path).or_else(|| crate::sausage::asset(path)) {
            Some(bytes) => Ok(Some(Cow::Borrowed(bytes))),
            None => gpui_kit::assets::Assets.load(path),
        }
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut paths: Vec<SharedString> = Icon::ALL
            .iter()
            .flat_map(|&icon| WEIGHTS.map(|w| icon.path(w)))
            .filter(|p| p.starts_with(path))
            .map(SharedString::from)
            .collect();
        paths.extend(gpui_kit::assets::Assets.list(path)?);
        Ok(paths)
    }
}

/// A Phosphor icon in one weight, for gpui-kit's `Icon` (and anything that takes one, like a
/// sidebar item or a tab): `component::Icon::new(Phosphor(icon, weight))`.
#[derive(Clone, Copy)]
pub struct Phosphor(pub Icon, pub IconWeight);

impl IconNamed for Phosphor {
    fn path(self) -> SharedString {
        self.0.path(self.1).into()
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::component::{IconName, IconNamed};
    use gpui_kit::AssetSource;

    use super::{Assets, Phosphor, WEIGHTS};
    use cloister_app_model::Icon;

    #[test]
    fn serves_every_phosphor_icon_in_both_weights() {
        for icon in Icon::ALL {
            for weight in WEIGHTS {
                let path = Phosphor(icon, weight).path();
                let bytes = Assets.load(&path).unwrap().expect("a Phosphor icon");
                assert!(bytes.starts_with(b"<svg"), "{path} is an SVG");
            }
        }
    }

    #[test]
    fn falls_back_to_gpui_kits_own_icons() {
        // What the Checkbox tick, the Spinner and a Dialog's close button ask for.
        for name in [IconName::Check, IconName::Loader, IconName::Close] {
            let path = name.path();
            let bytes = Assets.load(&path).unwrap().expect("a gpui-kit icon");
            assert!(bytes.starts_with(b"<svg"), "{path} is an SVG");
        }
    }

    #[test]
    fn lists_both_sets() {
        let all = Assets.list("icons/").unwrap();
        assert!(all.iter().any(|p| p.starts_with("icons/phosphor/")));
        assert!(all.iter().any(|p| p.as_ref() == "icons/check.svg"));
    }
}
