//! Silent local checks of both engines and of every hand-over.
use super::{prefer, Canvas, Engine, Player, CHIP};
use std::sync::atomic::Ordering::Relaxed;
use std::time::{Duration, Instant};

const PATIENCE: Duration = Duration::from_secs(12);

/// A forced player would run both sides of the comparison through the
/// same engine, including the synthetic channel test.
fn require_switchable() -> Result<(), String> {
    if super::imposed().is_some() {
        return Err("Retirez DOCK_ENGINE pour comparer les deux moteurs.".into());
    }
    Ok(())
}

/// Poll like the interface does, until `done` or the time limit.
fn wait<T>(what: &str, mut done: impl FnMut() -> Option<T>) -> Result<T, String> {
    let start = Instant::now();
    loop {
        if let Some(value) = done() {
            return Ok(value);
        }
        if start.elapsed() > PATIENCE {
            return Err(format!("{what} · délai dépassé"));
        }
        std::thread::sleep(Duration::from_millis(8));
    }
}

fn open(url: &str, engine: Engine, silent: bool) -> Result<Player, String> {
    prefer(engine);
    Player::open_file_or_url(url, 500, None, 0, silent)
}

/// First picture after `at`, with its position.
fn picture(player: &Player, at: u64) -> Result<(usize, usize, Vec<u8>), String> {
    wait("Image", || {
        let picture = player.picture()?;
        let mut pixels = Vec::new();
        picture.rgba(&mut pixels, false);
        let size = (picture.w, picture.h);
        player.recycle(picture);
        (player.position() >= at).then_some((size.0, size.1, pixels))
    })
}

fn engine_name(label: &str) -> &str {
    label.split_once(" (").map_or(label, |(name, _)| name)
}

#[test]
fn engine_names_keep_spaces_but_ignore_details() {
    assert_eq!(engine_name("Vibe Lib"), "Vibe Lib");
    assert_eq!(engine_name("Vibe Lib (puce vidéo)"), "Vibe Lib");
    assert_eq!(engine_name("VLC (format)"), "VLC");
    assert_ne!(engine_name("Relais VLC indisponible"), "VLC");
    assert_ne!(engine_name("Vibe Lib Lite"), "Vibe Lib");
}

fn expect(player: &Player, engine: &str) -> Result<(), String> {
    let name = player.engine();
    if engine_name(&name) == engine {
        Ok(())
    } else {
        Err(format!("Moteur {engine} attendu, {name} obtenu"))
    }
}

/// Largest luma difference and largest difference between mean colours. VLC
/// smooths chroma from line to line, Sillage repeats it. Luma does not depend
/// on that filter, except where a channel saturates.
fn differences(a: &[u8], b: &[u8]) -> (i32, i32) {
    let clipped = |p: &[u8]| p[..3].iter().any(|&v| v == 0 || v == 255);
    let luma =
        |p: &[u8]| (77 * i32::from(p[0]) + 150 * i32::from(p[1]) + 29 * i32::from(p[2])) >> 8;
    let (mut largest, mut compared) = (0, 0);
    let mut sums = [0i64; 3];
    for (a, b) in a.chunks_exact(4).zip(b.chunks_exact(4)) {
        for (sum, (a, b)) in sums.iter_mut().zip(a.iter().zip(b)) {
            *sum += i64::from(*a) - i64::from(*b);
        }
        if !clipped(a) && !clipped(b) {
            largest = largest.max((luma(a) - luma(b)).abs());
            compared += 1;
        }
    }
    let count = a.len() / 4;
    if compared < count / 10 {
        return (i32::MAX, i32::MAX);
    }
    let mean = sums.map(|sum| (sum / count as i64).unsigned_abs() as i32);
    (largest, mean.into_iter().max().unwrap_or(0))
}

/// Same picture, colours included. VLC may skip its very first ones.
fn same_pictures(url: &str, silent: bool) -> Result<(), String> {
    let vlc = open(url, Engine::Vlc, silent)?;
    let (w, h, target) = picture(&vlc, 0)?;
    drop(vlc);
    let own = open(url, Engine::Sillage, silent)?;
    let mut closest = (i32::MAX, i32::MAX);
    for _ in 0..12 {
        let (own_w, own_h, pixels) = picture(&own, 0)?;
        if (own_w, own_h) != (w, h) {
            return Err(format!("{own_w} × {own_h} au lieu de {w} × {h}"));
        }
        closest = closest.min(differences(&pixels, &target));
    }
    expect(&own, "Vibe Lib")?;
    let (luma, mean) = closest;
    if luma > 3 || mean > 3 {
        return Err(format!("Images différentes, écart {luma} et {mean}"));
    }
    println!("Images identiques · {w} × {h} · écart maximal de luminance {luma} sur 255");
    Ok(())
}

/// Same numbers, names and default choices in both engines.
fn same_tracks(url: &str, silent: bool) -> Result<(), String> {
    let list = |engine| {
        let player = open(url, engine, silent)?;
        picture(&player, 0)?;
        // VLC announces its tracks one after the other.
        let mut last = Vec::new();
        let mut since = Instant::now();
        let lists = wait("Pistes", || {
            let now = [player.tracks(false), player.tracks(true)];
            if now.as_slice() != last.as_slice() {
                last = now.to_vec();
                since = Instant::now();
            }
            (since.elapsed() > Duration::from_millis(600)).then(|| last.clone())
        })?;
        expect(
            &player,
            if engine == Engine::Vlc {
                "VLC"
            } else {
                "Vibe Lib"
            },
        )?;
        Ok::<_, String>(lists)
    };
    let (own, vlc) = (list(Engine::Sillage)?, list(Engine::Vlc)?);
    if own != vlc {
        return Err(format!("Pistes différentes\n{own:?}\n{vlc:?}"));
    }
    println!(
        "Pistes identiques · {} audio · {} sous-titres",
        own[0].len().saturating_sub(1),
        own[1].len().saturating_sub(1)
    );
    Ok(())
}

/// Run `change` in the middle of a Sillage playback and wait for VLC.
fn handover(
    name: &str,
    player: Player,
    change: impl FnOnce(&Player) -> bool,
) -> Result<Player, String> {
    picture(&player, 900)?;
    expect(&player, "Vibe Lib")?;
    let (at, before) = (player.position(), player.stats());
    let start = Instant::now();
    if !change(&player) {
        return Err(format!("{name} · commande refusée"));
    }
    if player.position() < at {
        return Err(format!("{name} · retour à {} ms", player.position()));
    }
    picture(&player, 0)?;
    expect(&player, "VLC")?;
    let (now, after) = (player.position(), player.stats());
    if now < at || now > at + 4000 {
        return Err(format!("{name} · {now} ms au lieu de {at} ms"));
    }
    if after.0 < before.0 || after.1 < before.1 || after.2 < before.2 {
        return Err(format!("{name} · compteurs en baisse"));
    }
    println!(
        "Relais · {name} · {at} ms puis {now} ms · image en {} ms",
        start.elapsed().as_millis()
    );
    // Also check the native clock itself after the first frame. The
    // displayed position alone cannot prove that the relay is advancing.
    if !player.0.borrow().paused {
        wait("Horloge VLC après le relais", || {
            let inner = player.0.borrow();
            let super::Running::Vlc(vlc) = &inner.running else {
                return None;
            };
            (inner.offset.saturating_add(vlc.position()) > at).then_some(())
        })?;
    }
    Ok(player)
}

/// Processor time used by this process, in seconds.
#[cfg(unix)]
fn processor() -> Result<f64, String> {
    extern "C" {
        fn clock() -> std::ffi::c_long;
    }
    // SAFETY: the C library only reads the counters of this process. POSIX
    // fixes the unit to one microsecond.
    let ticks = unsafe { clock() };
    if ticks == -1 {
        return Err("Temps processeur indisponible".into());
    }
    Ok(ticks as f64 / 1e6)
}

#[cfg(windows)]
fn processor() -> Result<f64, String> {
    use windows_sys::Win32::Foundation::FILETIME;
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};
    let mut times = [FILETIME {
        dwLowDateTime: 0,
        dwHighDateTime: 0,
    }; 4];
    let [created, exited, kernel, user] = &mut times;
    // SAFETY: this pseudo handle is never closed, and the four times outlive
    // the call.
    if unsafe { GetProcessTimes(GetCurrentProcess(), created, exited, kernel, user) } == 0 {
        return Err(format!(
            "Temps processeur indisponible · {}",
            std::io::Error::last_os_error()
        ));
    }
    Ok(times[2..]
        .iter()
        .map(|t| (u64::from(t.dwHighDateTime) << 32 | u64::from(t.dwLowDateTime)) as f64 / 1e7)
        .sum())
}

fn cpu_elapsed(from: f64, to: f64) -> Result<f64, String> {
    let spent = to - from;
    if !spent.is_finite() || spent <= 0. {
        return Err("Mesure du temps processeur invalide".into());
    }
    Ok(spent)
}

/// Processor time from the 10th to the 185th picture, conversion for the
/// interface included, and what the engine reports at the end.
fn cost(url: &str, engine: Engine) -> Result<(f64, u64), String> {
    let player = open(url, engine, false)?;
    let (mut shown, mut from) = (0, 0.);
    let mut canvas = Canvas::default();
    let mut last = Instant::now();
    while shown < 185 {
        if let Some(picture) = player.picture() {
            std::hint::black_box(canvas.paint(&picture));
            player.recycle(picture);
            last = Instant::now();
            shown += 1;
            if shown == 10 {
                from = processor()?;
            }
        }
        if last.elapsed() > PATIENCE {
            return Err(format!("Film arrêté après {shown} images sur 185"));
        }
        std::thread::sleep(Duration::from_millis(4));
    }
    let spent = cpu_elapsed(from, processor()?)?;
    expect(
        &player,
        if engine == Engine::Vlc {
            "VLC"
        } else {
            "Vibe Lib"
        },
    )?;
    if !CHIP.load(Relaxed) && player.engine().contains("puce vidéo") {
        return Err("Décodage matériel inattendu pendant le duel logiciel".into());
    }
    let lost = player.stats().2;
    println!(
        "{spent:.6} s de processeur pour 175 images · {} · {lost} images perdues",
        player.engine()
    );
    Ok((spent, lost))
}

/// Time to the first picture of a recorded channel, as received live.
fn zap(channel: &[u8]) -> Result<(), String> {
    let ctx = eframe::egui::Context::default();
    // The usual cushion, then the shortest one with a server that sends the
    // last seconds at once.
    for (cache, ahead) in [(1500, 0), (250, 4000)] {
        for engine in [Engine::Vlc, Engine::Sillage, Engine::Sillage] {
            prefer(engine);
            let start = Instant::now();
            let feed = crate::live::replay(channel.to_vec(), ahead, cache);
            let player = Player::buffered(&ctx, 0, feed.reader(None))?;
            picture(&player, 0)?;
            let first = start.elapsed().as_millis();
            // Pictures must keep coming.
            let until = Instant::now() + Duration::from_secs(3);
            let mut shown = 1;
            while Instant::now() < until {
                if let Some(picture) = player.picture() {
                    player.recycle(picture);
                    shown += 1;
                }
                std::thread::sleep(Duration::from_millis(4));
            }
            println!(
                "Réserve {cache} ms · avance {ahead} ms · première image en {first} ms · {shown} images en 3 s · {}",
                player.engine()
            );
        }
        // The next pair starts without the memory of a refusal.
        super::REFUSED.lock().unwrap().clear();
    }
    Ok(())
}

/// Each comparison uses its own four measurements, including a fresh pair of VLC runs.
fn duel(mut measure: impl FnMut(Engine) -> Result<(f64, u64), String>) -> Result<f64, String> {
    let (a, la) = measure(Engine::Sillage)?;
    let (b, lb) = measure(Engine::Vlc)?;
    let (c, lc) = measure(Engine::Vlc)?;
    let (d, ld) = measure(Engine::Sillage)?;
    if [la, lb, lc, ld].iter().any(|&lost| lost > 0) {
        return Err("Comparaison invalide · images perdues".into());
    }
    Ok(((a + d) / (b + c) - 1.) * 100.)
}

#[test]
fn each_duel_measures_both_engines_twice_in_reverse_order() {
    use Engine::{Sillage, Vlc};
    let mut samples = [(Sillage, 1.), (Vlc, 2.), (Vlc, 6.), (Sillage, 3.)].into_iter();
    let delta = duel(|engine| {
        let (expected, seconds) = samples.next().unwrap();
        assert_eq!(engine, expected);
        Ok((seconds, 0))
    });
    assert_eq!(delta.unwrap(), -50.);
    assert!(samples.next().is_none());
    assert_eq!(
        duel(|e| Ok((if e == Vlc { 1. } else { 2. }, 0))).unwrap(),
        100.
    );
}

#[test]
fn any_loss_or_incomplete_run_invalidates_the_comparison() {
    for index in 0..4 {
        let mut i = 0;
        assert!(duel(|_| {
            let lost = u64::from(i == index);
            i += 1;
            Ok((1., lost))
        })
        .is_err());
    }
    assert!(duel(|_| Err("interrompu".into())).is_err());
}

/// Same checks on a film of the user, then what each engine costs here.
/// A transport stream is played as a live channel instead.
pub fn compare(film: &std::path::Path, mixed: bool) -> Result<(), String> {
    require_switchable()?;
    let cpu_only = crate::vlc::cpu_duel();
    if film
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("ts"))
    {
        if cpu_only || mixed {
            return Err("Pour une chaîne .ts, utilisez --verify-engines.".into());
        }
        return zap(&std::fs::read(film).map_err(|e| e.to_string())?);
    }
    let film = film.canonicalize().map_err(|e| e.to_string())?;
    let url = url::Url::from_file_path(film).map_err(|_| "Chemin invalide")?;
    let (title, label) = if cpu_only {
        (
            "Décodage logiciel · Vibe Lib et VLC (avcodec, sans accélération)",
            "Vibe Lib",
        )
    } else if mixed {
        (
            "Diagnostic mixte · Vibe Lib en logiciel et VLC en automatique",
            "Vibe Lib logiciel",
        )
    } else {
        ("Décodage automatique · Vibe Lib et VLC", "Vibe Lib")
    };
    println!("{title}");
    let previous = CHIP.swap(!(cpu_only || mixed), Relaxed);
    let result = same_pictures(url.as_str(), false)
        .and_then(|_| same_tracks(url.as_str(), false))
        .and_then(|_| duel(|engine| cost(url.as_str(), engine)));
    CHIP.store(previous, Relaxed);
    let delta = result?;
    let reference = if mixed {
        "VLC automatique (modes différents)"
    } else {
        "VLC"
    };
    println!("{label} {delta:+.1} % face à {reference}");
    Ok(())
}

pub fn verify(movie: &str, room: &str, silent: bool) -> Result<(), String> {
    require_switchable()?;
    if silent {
        println!("Contrôle fonctionnel · horloge système Vibe Lib · sortie audio non testée");
    }
    // Check an actual automatic opening, independently of the forced A/B tests.
    {
        let player = open(movie, Engine::Auto, silent)?;
        picture(&player, 0)?;
        expect(&player, "Vibe Lib")?;
        println!("Automatique · première image avec {}", player.engine());
    }
    same_pictures(movie, silent)?;
    same_pictures(room, silent)?;
    same_tracks(movie, silent)?;
    same_tracks(room, silent)?;

    let selected = |player: &Player, sub, id: i32| {
        wait("Piste", || {
            player
                .tracks(sub)
                .iter()
                .any(|t| t.0 == id && t.2)
                .then_some(())
        })
    };
    let own = open(room, Engine::Sillage, silent)?;
    picture(&own, 0)?;
    // The second sound track stays selected across the hand-over.
    if !own.select(false, 2) {
        return Err("Piste audio refusée".into());
    }
    selected(&own, false, 2)?;
    expect(&own, "Vibe Lib")?;
    let player = handover("sous-titres", own, |p| p.select(true, 5))?;
    selected(&player, true, 5)?;
    selected(&player, false, 2)?;
    drop(player);

    let own = open(room, Engine::Sillage, silent)?;
    let player = handover("son désactivé", own, |p| {
        p.select(false, -1) && p.select(true, 4)
    })?;
    selected(&player, false, -1)?;
    if !player.select(false, 2) {
        return Err("Réactivation du son refusée après le relais".into());
    }
    selected(&player, false, 2)?;
    drop(player);

    let own = open(room, Engine::Sillage, silent)?;
    let player = handover("vitesse", own, |p| p.rate(1.5))?;
    let (at, start) = (player.position(), Instant::now());
    picture(&player, at + 1500)?;
    if start.elapsed() > Duration::from_millis(1450) {
        return Err("Vitesse perdue au relais".into());
    }
    drop(player);

    let own = open(room, Engine::Sillage, silent)?;
    let player = handover("pause", own, |p| {
        p.pause(true);
        p.select(true, 4)
    })?;
    wait("Pause", || (player.state() == 4).then_some(()))?;
    drop(player);

    // Sillage reads a transport stream live, not from a file. Never
    // truncate a recording or another verification's fixture.
    let path = super::local_path(movie)
        .ok_or("Mire absente")?
        .with_file_name(format!("engines-{}.ts", std::process::id()));
    let other = Fixture::create(path)?;
    let url = url::Url::from_file_path(&other.0).map_err(|_| "Chemin")?;
    let mut names = vec![];
    for _ in 0..2 {
        let player = open(url.as_str(), Engine::Sillage, silent)?;
        picture(&player, 0)?;
        names.push(player.engine());
    }
    drop(other);
    if !names[0].starts_with("VLC (") || names[1] != "VLC" {
        return Err(format!("Refus inattendus, {names:?}"));
    }
    println!("Refus · {} · seconde ouverture directe", names[0]);

    let ctx = eframe::egui::Context::default();
    let feed = crate::live::demonstration();
    prefer(Engine::Sillage);
    for start in [0, 2000] {
        let reader = feed.reader(Some(start));
        let player = Player::open_channel(&ctx, 0, reader, silent)?;
        handover("direct", player, |p| p.rate(1.25))?;
    }
    println!("PASS deux moteurs · images, pistes et relais identiques");
    Ok(())
}

struct Fixture(std::path::PathBuf);

impl Fixture {
    fn create(path: std::path::PathBuf) -> Result<Self, String> {
        use std::io::Write;
        let file = std::fs::File::create_new(&path).map_err(|e| e.to_string())?;
        let fixture = Self(path);
        let mut file = file;
        file.write_all(include_bytes!("../../tests/data/direct-0.mpegts"))
            .map_err(|e| e.to_string())?;
        Ok(fixture)
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failed_clock_cannot_win_a_duel() {
        assert_eq!(cpu_elapsed(0.5, 1.75).unwrap(), 1.25);
        for end in [0., 0.5, f64::NAN, f64::INFINITY] {
            assert!(cpu_elapsed(0.5, end).is_err());
        }
    }

    #[test]
    fn a_verification_never_replaces_an_existing_recording() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("engines.ts");
        std::fs::write(&path, b"recording").unwrap();
        assert!(Fixture::create(path.clone()).is_err());
        assert_eq!(std::fs::read(path).unwrap(), b"recording");
        let fresh = folder.path().join("fresh.ts");
        let fixture = Fixture::create(fresh.clone()).unwrap();
        assert!(fresh.is_file());
        drop(fixture);
        assert!(!fresh.exists());
    }
}
