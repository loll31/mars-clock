//! Bruit du laser de SuperCam, enregistré sur Mars par son microphone le
//! 2 mars 2021 (sol 12) : NASA/JPL-Caltech/LANL/CNES/CNRS/ISAE-Supaero.
//!
//! Le son est joué par le système, sans bibliothèque audio.

/// Six impacts sur la roche Máaz, trois par seconde (WAV, 16 bits, mono).
const LASER: &[u8] = include_bytes!("../sounds/supercam.wav");
const SHOTS: usize = 6;
/// Taille de l'en-tête WAV.
const HEADER: usize = 44;

/// Bruit de `shots` tirs au niveau `volume` (0 à 100), au format WAV.
/// L'enregistrement est répété si besoin.
fn clip(shots: usize, volume: u32) -> Vec<u8> {
    let samples = &LASER[HEADER..];
    let len = samples.len() / 2 * shots / SHOTS * 2;
    let mut wav = LASER[..HEADER].to_vec();
    wav[4..8].copy_from_slice(&((len + HEADER - 8) as u32).to_le_bytes());
    wav[40..44].copy_from_slice(&(len as u32).to_le_bytes());
    let gain = gain(volume);
    for sample in samples.chunks_exact(2).cycle().take(len / 2) {
        let sample = f32::from(i16::from_le_bytes([sample[0], sample[1]])) * gain;
        wav.extend_from_slice(&(sample as i16).to_le_bytes());
    }
    wav
}

/// L'oreille perçoit mal les écarts en haut de l'échelle : on élève au carré.
fn gain(volume: u32) -> f32 {
    (volume.min(100) as f32 / 100.0).powi(2)
}

/// Joue le bruit de `shots` tirs, sans attendre la fin, à la place du précédent.
pub fn laser(shots: usize, volume: u32) {
    system::play(shots, volume);
}

/// Réveille la sortie audio quelques secondes avant `laser`. macOS met de 0,1 à 2 s
/// à la démarrer : le son, déjà lancé en silence et en boucle, n'aura plus qu'à être
/// rembobiné.
pub fn prepare(_shots: usize) {
    #[cfg(target_os = "macos")]
    system::play(_shots, 0);
}

/// Coupe le bruit en cours.
pub fn stop() {
    system::stop();
}

/// Le son a son propre fil : au premier démarrage de la sortie audio, macOS peut
/// bloquer l'appelant plus d'une seconde.
#[cfg(target_os = "macos")]
mod system {
    use objc2::rc::{autoreleasepool, Retained};
    use objc2::{class, msg_send, runtime::AnyObject};
    use std::sync::{mpsc, OnceLock};
    use std::time::Instant;

    enum Order {
        Play { shots: usize, volume: u32, since: Instant },
        Stop,
    }

    /// NSSound en cours et son nombre de tirs.
    type Current = Option<(usize, Retained<AnyObject>)>;

    fn send(order: Order) {
        static ORDERS: OnceLock<mpsc::Sender<Order>> = OnceLock::new();
        let orders = ORDERS.get_or_init(|| {
            let (tx, rx) = mpsc::channel();
            std::thread::spawn(move || {
                let mut current: Current = None;
                for order in rx {
                    autoreleasepool(|_| obey(order, &mut current));
                }
            });
            tx
        });
        let _ = orders.send(order);
    }

    pub fn play(shots: usize, volume: u32) {
        send(Order::Play { shots, volume, since: Instant::now() });
    }

    pub fn stop() {
        send(Order::Stop);
    }

    fn obey(order: Order, current: &mut Current) {
        let Order::Play { shots, volume, since } = order else { return halt(current) };
        if current.as_ref().is_none_or(|(n, _)| *n != shots) {
            halt(current);
            *current = create(shots).map(|sound| (shots, sound));
        }
        let Some((_, sound)) = current else { return };
        // SAFETY : NSSound valide, utilisé par ce seul fil.
        unsafe {
            // Demande restée en attente : reprend là où le son devrait en être.
            let late = since.elapsed().as_secs_f64();
            let _: () = msg_send![&**sound, setCurrentTime: if late > 0.05 { late } else { 0.0 }];
            let _: () = msg_send![&**sound, setLoops: volume == 0];
            let _: () = msg_send![&**sound, setVolume: super::gain(volume)];
            // Sans effet si le son est déjà lancé.
            let _: bool = msg_send![&**sound, play];
        }
    }

    fn halt(current: &mut Current) {
        if let Some((_, sound)) = current {
            // SAFETY : NSSound valide, utilisé par ce seul fil.
            let _: bool = unsafe { msg_send![&**sound, stop] };
        }
    }

    fn create(shots: usize) -> Option<Retained<AnyObject>> {
        let wav = super::clip(shots, 100);
        // SAFETY : NSData copie `wav` ; `initWithData:` rend un objet qui nous appartient.
        unsafe {
            let data: *mut AnyObject =
                msg_send![class!(NSData), dataWithBytes: wav.as_ptr().cast::<std::ffi::c_void>(), length: wav.len()];
            let sound: *mut AnyObject = msg_send![class!(NSSound), alloc];
            let sound: *mut AnyObject = msg_send![sound, initWithData: data];
            Retained::from_raw(sound)
        }
    }
}

#[cfg(windows)]
mod system {
    use std::sync::Mutex;

    #[link(name = "winmm")]
    extern "system" {
        fn PlaySoundW(sound: *const u8, module: isize, flags: u32) -> i32;
    }

    /// Son en cours, lu par Windows en arrière-plan : à garder jusqu'à l'arrêt.
    static SOUND: Mutex<Vec<u8>> = Mutex::new(Vec::new());

    pub fn play(shots: usize, volume: u32) {
        const SND_ASYNC: u32 = 0x1;
        const SND_NODEFAULT: u32 = 0x2;
        const SND_MEMORY: u32 = 0x4;
        let wav = super::clip(shots, volume);
        let mut sound = SOUND.lock().unwrap();
        // SAFETY : l'ancien son est arrêté avant d'être libéré.
        unsafe {
            PlaySoundW(std::ptr::null(), 0, 0);
            *sound = wav;
            PlaySoundW(sound.as_ptr(), 0, SND_ASYNC | SND_NODEFAULT | SND_MEMORY);
        }
    }

    pub fn stop() {
        let _sound = SOUND.lock().unwrap();
        // SAFETY : sans son, arrête celui en cours.
        unsafe { PlaySoundW(std::ptr::null(), 0, 0) };
    }
}

/// Le son est confié au lecteur de PipeWire, PulseAudio ou ALSA, selon ce qui est
/// installé ; sans lecteur, l'animation reste muette.
#[cfg(target_os = "linux")]
mod system {
    use std::path::PathBuf;
    use std::process::{Child, Command, Stdio};
    use std::sync::Mutex;
    use std::time::Duration;

    /// Numéro du dernier son demandé, et lecteur en cours.
    static PLAYER: Mutex<(u64, Option<Child>)> = Mutex::new((0, None));

    /// Arrête le lecteur ; rend le numéro du prochain son.
    fn next() -> u64 {
        let mut player = PLAYER.lock().unwrap();
        player.0 += 1;
        if let Some(mut child) = player.1.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        player.0
    }

    pub fn stop() {
        next();
    }

    pub fn play(shots: usize, volume: u32) {
        let id = next();
        std::thread::spawn(move || {
            // Dossiers privés de l'utilisateur, où personne d'autre ne peut écrire.
            let var = |name| std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from);
            let Some(dir) = var("XDG_RUNTIME_DIR").or_else(|| var("HOME").map(|h| h.join(".cache"))) else { return };
            let file = dir.join("mars-clock-laser.wav");
            if std::fs::write(&file, super::clip(shots, volume)).is_err() {
                return;
            }
            for name in ["pw-play", "paplay", "aplay"] {
                let mut command = Command::new(name);
                command.arg(&file).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
                {
                    let mut player = PLAYER.lock().unwrap();
                    if player.0 != id {
                        return;
                    }
                    let Ok(child) = command.spawn() else { continue };
                    player.1 = Some(child);
                }
                if finished(id) {
                    return;
                }
            }
        });
    }

    /// Attend la fin du lecteur ; `false` s'il a échoué et qu'il faut essayer le suivant.
    fn finished(id: u64) -> bool {
        loop {
            std::thread::sleep(Duration::from_millis(50));
            let mut player = PLAYER.lock().unwrap();
            if player.0 != id {
                return true; // arrêté ou remplacé
            }
            let Some(child) = &mut player.1 else { return true };
            match child.try_wait() {
                Ok(None) => {}
                Ok(Some(status)) => {
                    player.1 = None;
                    return status.success();
                }
                Err(_) => return true,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn int(wav: &[u8], at: usize) -> usize {
        u32::from_le_bytes(wav[at..at + 4].try_into().unwrap()) as usize
    }

    #[test]
    fn clips_are_valid_wav() {
        for shots in [3, 6, 9, 45] {
            let wav = clip(shots, 100);
            assert_eq!((&wav[..4], &wav[8..16], &wav[36..40]), (&b"RIFF"[..], &b"WAVEfmt "[..], &b"data"[..]));
            assert_eq!(int(&wav, 4), wav.len() - 8);
            assert_eq!(int(&wav, 40), wav.len() - HEADER);
            // Un tiers de seconde par tir.
            let secs = (wav.len() - HEADER) as f64 / int(&wav, 28) as f64;
            assert!((secs - shots as f64 / 3.0).abs() < 0.001, "{secs}");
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

    #[test]
    fn volume_scales_the_sound() {
        let peak = |volume| {
            let wav = clip(3, volume);
            wav[HEADER..].chunks_exact(2).map(|b| i32::from(i16::from_le_bytes([b[0], b[1]])).abs()).max().unwrap()
        };
        assert_eq!(peak(0), 0);
        assert!((peak(50) * 4 - peak(100)).abs() < 8);
        assert!(peak(100) > 20_000);
    }
}
