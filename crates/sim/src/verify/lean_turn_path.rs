//! #9463: machine turning kinematics classification for 3D leaning
//! stock-top re-reads ([`super::lean_stock_top::LeanSolid`]).
//!
//! Provenance: our own design; no vendor material consulted.

/// How the mounted machine turns a leaning move between two poses
/// (#9463).
///
/// [`Self::Unknown`] (the default) fails closed on every turning move in
/// [`super::acquit_kerf_by_stock_top`]'s 3D leaning re-read: when a post
/// interpolates on a great circle, picks another joint branch, or uses a
/// different rotary chain, canonical `Ry(B)·Rx(A)·Z` letter interpolation
/// does not match the machine's motion. Only a machine known to turn the
/// canonical letters as they are allows acquitting a turning move.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LeanTurnPath {
    /// Unknown or non-canonical kinematics (no mounted machine, tilt head,
    /// A/C or A/B-on-Z trunnion, unstated nest, or RTCP disabled).
    #[default]
    Unknown,
    /// A/B table where B rides on A (`TiltNest::Letters` with +X/+Y axes,
    /// RTCP active, and no other rotaries).
    AbTableLetters,
    /// Lone A rotary along X turning the work (no other rotaries; turning
    /// moves must rotate only about X with B fixed at 0 or +-180).
    LoneATable,
}
