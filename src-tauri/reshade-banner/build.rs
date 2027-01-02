//! Gives the add-on its file properties: `ReShade` shows them in its list of add-ons.

include!("../vfs/version_info.rs");

fn main() {
    version_info("Hides ReShade's banner at the start", "StromaReShadeBanner.asi");
}
