//! Motion: how the app's own parts open, close and take each other's place, on the look's timings. With motion reduced in
//! Windows they change at once.

// ── Imports ───────────────────────────────
use iro_ui::paint::{Looks, anim, transition};
use iro_ui::rune::{Anim, El, Transition, col};
use iro_ui::style::Look;

use crate::theme::part;

fn timed(look: &Look, token: &str) -> Looks {
    let timing = format!("opacity var({token}) var(--iro-ease)");
    part(look, "div", &[("transition", &timing)])
}

/// The look's own curve, as long as `token` says (`--iro-dur`).
pub fn curve(look: &Look, token: &str) -> Anim {
    anim(transition(&timed(look, token).rest, "opacity"))
}

/// How long that takes; nothing with motion reduced.
pub fn seconds(look: &Look, token: &str) -> f32 {
    transition(&timed(look, token).rest, "opacity").map_or(0.0, |(seconds, _)| seconds)
}

/// `inside` unfolding to its height while it fades in, and folding away once it's gone. Draw it with nothing inside too:
/// Rune only animates what a click changes, and a fold that comes with its content is open from its first frame.
pub fn fold(look: &Look, key: impl Into<String>, inside: Option<El>) -> El {
    let motion = curve(look, "--iro-dur");
    let open = inside.is_some();
    let inside = inside.map(|inside| {
        let fade = Transition::opacity();
        col().w_full().transition(fade).transition_motion(motion, motion).child(inside).key("inside")
    });
    col().w_full().clip_y().animated_height_auto(open, motion).children(inside).key(key.into())
}

/// A page that takes another's place: the old one is gone at once, and the new one rises a little as it fades in. Each
/// needs a `key` of its own, or its parts turn into the other's.
pub fn page(look: &Look, key: impl Into<String>, content: El) -> El {
    let rise = Transition::offset(0.0, 8.0).combined(Transition::opacity());
    let change = Transition::asymmetric(rise, Transition::none());
    content.transition(change).transition_motion(curve(look, "--iro-dur"), Anim::INSTANT).key(key.into())
}
