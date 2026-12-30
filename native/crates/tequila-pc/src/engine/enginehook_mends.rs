//! Two mends of the title's own code, taken from EngineHook (`LARP_EH_MENDS`).
//!
//! EngineHook by shrddr (`git.gtahub.st/shrddr/EngineHook`, `9c87bf7`, GPL-3.0-or-later) has both as `fix_slow_frames` and
//! `fix_underwater_glass` in `crates/enginehook-adapter/sites/title-fixes.toml`, and names who found them in its `NOTICE`: Darner the
//! first, Coroq and Victory Fidelity (by way of Visix) the second. The places and the bytes are EngineHook's; both were read again in
//! this build before they were taken.
//!
//! - `slow_frames`: the title's frame-stall watchdog (`0x0227_9a30`). Darner describes it (`crates/darner-loader/src/crash.rs`): when
//!   three or more frames in a row were slow and none of the jobs it lists explains it, it stops at an `int3` (`0x0227_9daa`) and
//!   has, behind that, the jump to its normal return. That is a stop for a debugger; without one it ends the game, and cards short
//!   of memory ended there. The classic version steps over this stop always (`ALWAYS_STEPPED_OVER` in `crates/larp-loader/src/crash.rs`);
//!   this one did only with "Step over game checks" on (`skip_title_asserts`, off unless asked for). The `int3` becomes a `nop`, so
//!   the title takes its jump by itself.
//! - `underwater_glass`: the function that draws one of the title's lists (`0x0020_4cb0`) is told in its fourth argument whether the
//!   list comes after the water. The glass list (`0x0b`) is drawn both ways, from two callers. At `0x0020_5046` the lists `0x0b` and
//!   `0x2b` leave out the call the other lists make there (`0x050d_3910`), whatever that argument says, although the title has code
//!   behind the call for list `0x0b` after the water (`0x0020_5094`) that this keeps it from. As EngineHook reads it, the call
//!   gives the list the scene behind it, and glass drawn after the water was black without it. Now the lists leave the call out only
//!   before the water.
//!
//! Each replaces whole instructions of this build and is left out where the bytes are not the title's (another mend may have been
//! there first). `LARP_EH_MENDS=0`: none of them; a list of their names (`LARP_EH_MENDS=underwater_glass`): only those.

use super::image;

struct Mend {
    name: &'static str,
    what: &'static str,
    at: usize,
    stock: &'static [u8],
    to: &'static [u8],
}

const MENDS: [Mend; 2] = [
    // `test bl, 1; je; int3; jmp` with a `nop` for the `int3`.
    Mend {
        name: "slow_frames",
        what: "three slow frames in a row that no job explains do not end the game",
        at: 0x0227_9da5,
        stock: &[0xf6, 0xc3, 0x01, 0x74, 0x97, 0xcc, 0xeb, 0x94],
        to: &[0xf6, 0xc3, 0x01, 0x74, 0x97, 0x90, 0xeb, 0x94],
    },
    // `mov eax, esi; or eax, 0x20; cmp eax, 0x2b` (list 0x0b or 0x2b) becomes `lea eax, [rsi - 0x0b]; and al, 0xdf; or al, dil`: the
    // same two lists, and only when the fourth argument is 0. The `je` behind it stays.
    Mend {
        name: "underwater_glass",
        what: "glass drawn after the water shows what is behind it",
        at: 0x0020_5046,
        stock: &[0x89, 0xf0, 0x83, 0xc8, 0x20, 0x83, 0xf8, 0x2b],
        to: &[0x8d, 0x46, 0xf5, 0x24, 0xdf, 0x40, 0x08, 0xf8],
    },
];

/// Whether the mend `name` is asked for by `LARP_EH_MENDS` (`raw`): all of them without it.
fn asked(raw: Option<&str>, name: &str) -> bool {
    let Some(raw) = raw else { return true };
    let raw = raw.trim().to_ascii_lowercase();
    match raw.as_str() {
        "" | "1" | "on" | "true" | "yes" | "all" => true,
        "0" | "off" | "false" | "no" | "none" => false,
        list => list.split(',').any(|n| n.trim() == name),
    }
}

/// How many of them went in.
///
/// # Safety
/// The program of the build `hash` is mapped at `base` and nothing of it runs yet.
pub(super) unsafe fn install(hash: &str, base: usize) -> usize {
    if hash != image::BUILD {
        return 0;
    }
    let raw = std::env::var("LARP_EH_MENDS").ok();
    let mut done = 0;
    for m in &MENDS {
        if !asked(raw.as_deref(), m.name) {
            tracing::info!("title mends: {} is left out (LARP_EH_MENDS)", m.name);
            continue;
        }
        if !image::matches(base, m.at, m.stock) {
            tracing::warn!("title mends: {} is left out, other code at title+{:#x}", m.name, m.at);
            continue;
        }
        // SAFETY: by contract; whole instructions, compared just now.
        match unsafe { larp_loader::patch(base + m.at, m.stock, m.to) } {
            Ok(()) => {
                tracing::info!("title mends: {}: {} (found by EngineHook; LARP_EH_MENDS=0: as the title has it)", m.name, m.what);
                done += 1;
            }
            Err(why) => tracing::warn!("title mends: {} is left out: {why}", m.name),
        }
    }
    done
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_are_asked_for_unless_told() {
        assert!(asked(None, "slow_frames") && asked(Some("on"), "slow_frames") && asked(Some(" ALL "), "underwater_glass"));
        assert!(!asked(Some("0"), "slow_frames") && !asked(Some("off"), "underwater_glass"));
        assert!(asked(Some("slow_frames, underwater_glass"), "underwater_glass") && !asked(Some("underwater_glass"), "slow_frames"));
    }

    #[test]
    fn a_mend_is_as_long_as_what_it_replaces() {
        for m in &MENDS {
            assert_eq!(m.stock.len(), m.to.len(), "{}", m.name);
            assert_ne!(m.stock, m.to, "{}", m.name);
        }
    }

    /// In the game's program: both places are as expected, the changes are made once and not for another build.
    #[test]
    #[ignore = "needs the game's program (TEQUILA_TEST_PROGRAM)"]
    fn the_programs_places_are_replaced() {
        let base = super::super::program_tests::lay_out().base;
        for m in &MENDS {
            assert!(image::matches(base, m.at, m.stock), "{}", m.name);
        }
        // SAFETY: nothing of the image runs.
        assert_eq!(unsafe { install("another build", base) }, 0);
        // SAFETY: the same.
        assert_eq!(unsafe { install(image::BUILD, base) }, MENDS.len());
        for m in &MENDS {
            assert!(image::matches(base, m.at, m.to), "{}", m.name);
        }
        // SAFETY: the same.
        assert_eq!(unsafe { install(image::BUILD, base) }, 0);
    }
}
