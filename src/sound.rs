//! Bruit du laser de SuperCam, enregistré sur Mars par son microphone le
//! 2 mars 2021 (sol 12) : NASA/JPL-Caltech/LANL/CNES/CNRS/ISAE-Supaero.
//!
//! Le son est joué par le système, sans bibliothèque audio.

use std::sync::OnceLock;

/// Six impacts sur la roche Máaz, trois par seconde (WAV, 16 bits, mono).
const LASER: &[u8] = include_bytes!("../sounds/supercam.wav");
const SHOTS: usize = 6;
/// Taille de l'en-tête WAV.
const HEADER: usize = 44;

/// Bruit des `shots` premiers tirs (six au plus), au format WAV.
fn cut(shots: usize) -> Vec<u8> {
    let samples = &LASER[HEADER..];
    let len = samples.len() / 2 * shots.min(SHOTS) / SHOTS * 2;
    let mut wav = LASER[..HEADER].to_vec();
    wav[4..8].copy_from_slice(&((len + HEADER - 8) as u32).to_le_bytes());
    wav[40..44].copy_from_slice(&(len as u32).to_le_bytes());
    wav.extend_from_slice(&samples[..len]);
    wav
}

/// Un son par nombre de tirs, gardé pour toute la durée de l'application.
fn clip(shots: usize) -> &'static [u8] {
    static CLIPS: [OnceLock<Vec<u8>>; SHOTS + 1] = [const { OnceLock::new() }; SHOTS + 1];
    CLIPS[shots].get_or_init(|| cut(shots))
}

/// Joue le bruit de `shots` tirs, sans attendre la fin. À appeler, comme
/// `prepare`, sur le fil principal.
pub fn laser(shots: usize) {
    let shots = shots.min(SHOTS);
    #[cfg(target_os = "macos")]
    play(shots, 1.0);
    #[cfg(not(target_os = "macos"))]
    play(shots, clip(shots));
}

/// Réveille la sortie audio un peu avant `laser`. macOS met environ 0,2 s à la
/// démarrer : le son, déjà lancé en silence, n'aura plus qu'à être rembobiné.
pub fn prepare(_shots: usize) {
    #[cfg(target_os = "macos")]
    play(_shots.min(SHOTS), 0.0);
}

#[cfg(target_os = "macos")]
fn play(shots: usize, volume: f32) {
    use objc2::{class, msg_send, runtime::AnyObject};
    static SOUNDS: [OnceLock<usize>; SHOTS + 1] = [const { OnceLock::new() }; SHOTS + 1];
    let sound = *SOUNDS[shots].get_or_init(|| {
        let wav = clip(shots);
        // SAFETY : NSData copie `wav` ; l'objet NSSound, jamais libéré, reste valide.
        unsafe {
            let data: *mut AnyObject =
                msg_send![class!(NSData), dataWithBytes: wav.as_ptr().cast::<std::ffi::c_void>(), length: wav.len()];
            let sound: *mut AnyObject = msg_send![class!(NSSound), alloc];
            let sound: *mut AnyObject = msg_send![sound, initWithData: data];
            sound as usize
        }
    }) as *mut AnyObject;
    if !sound.is_null() {
        // SAFETY : NSSound valide, créé ci-dessus.
        unsafe {
            let _: () = msg_send![sound, setCurrentTime: 0.0f64];
            let _: () = msg_send![sound, setVolume: volume];
            // Sans effet si le son est déjà lancé.
            let _: bool = msg_send![sound, play];
        }
    }
}

#[cfg(windows)]
fn play(_shots: usize, wav: &'static [u8]) {
    #[link(name = "winmm")]
    extern "system" {
        fn PlaySoundW(sound: *const u8, module: isize, flags: u32) -> i32;
    }
    const SND_ASYNC: u32 = 0x1;
    const SND_NODEFAULT: u32 = 0x2;
    const SND_MEMORY: u32 = 0x4;
    // SAFETY : `wav` existe toujours, comme l'exige la lecture en arrière-plan.
    unsafe { PlaySoundW(wav.as_ptr(), 0, SND_ASYNC | SND_NODEFAULT | SND_MEMORY) };
}

/// Confie le son au lecteur de PipeWire, PulseAudio ou ALSA, selon ce qui est
/// installé ; sans lecteur, l'animation reste muette.
#[cfg(target_os = "linux")]
fn play(shots: usize, wav: &'static [u8]) {
    use std::process::{Command, Stdio};
    std::thread::spawn(move || {
        // Dossiers privés de l'utilisateur, où personne d'autre ne peut écrire.
        let var = |name| std::env::var_os(name).filter(|v| !v.is_empty()).map(std::path::PathBuf::from);
        let Some(dir) = var("XDG_RUNTIME_DIR").or_else(|| var("HOME").map(|h| h.join(".cache"))) else { return };
        let file = dir.join(format!("mars-clock-laser-{shots}.wav"));
        if std::fs::read(&file).map_or(true, |old| old != wav) && std::fs::write(&file, wav).is_err() {
            return;
        }
        for player in ["pw-play", "paplay", "aplay"] {
            let mut command = Command::new(player);
            command.arg(&file).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
            if command.status().is_ok_and(|s| s.success()) {
                return;
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn int(wav: &[u8], at: usize) -> usize {
        u32::from_le_bytes(wav[at..at + 4].try_into().unwrap()) as usize
    }

    #[test]
    fn clips_are_valid_wav() {
        for shots in [3, 6, 9] {
            let wav = cut(shots);
            assert_eq!((&wav[..4], &wav[8..16], &wav[36..40]), (&b"RIFF"[..], &b"WAVEfmt "[..], &b"data"[..]));
            assert_eq!(int(&wav, 4), wav.len() - 8);
            assert_eq!(int(&wav, 40), wav.len() - HEADER);
            // Un tiers de seconde par tir.
            let secs = (wav.len() - HEADER) as f64 / int(&wav, 28) as f64;
            assert!((secs - shots.min(SHOTS) as f64 / 3.0).abs() < 0.001, "{secs}");
        }
    }

    /// Chaque impact tombe au début de son tiers de seconde, avec l'éclat dessiné.
    #[test]
    fn impacts_match_the_drawn_shots() {
        let samples: Vec<i32> =
            LASER[HEADER..].chunks_exact(2).map(|b| i32::from(i16::from_le_bytes([b[0], b[1]])).abs()).collect();
        for shot in samples.chunks(samples.len() / SHOTS).take(SHOTS) {
            let loudest = (0..shot.len()).max_by_key(|&i| shot[i]).unwrap();
            assert!(shot[loudest] > 8000, "{}", shot[loudest]);
            assert!(loudest < shot.len() / 15, "{loudest}"); // 22 ms
        }
    }
}
