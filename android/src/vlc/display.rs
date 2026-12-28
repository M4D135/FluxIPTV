use super::*;
use crate::cadence::{frame_rate, Cadence};

pub(super) fn cadence(env: &mut JNIEnv, views: &Surfaces) -> Option<Cadence> {
    // A promoted TextureView shares the UI compositor. Do not vote on behalf
    // of the whole application window, or replace its already running decoder.
    if views.texture {
        return None;
    }
    match env
        .get_static_field("android/os/Build$VERSION", "SDK_INT", "I")
        .and_then(|v| v.i())
    {
        Ok(30..) => Some(Cadence::default()),
        Ok(_) => None,
        Err(_) => {
            let _ = env.exception_clear();
            None
        }
    }
}

fn track_rate(env: &mut JNIEnv, player: &JObject) -> Result<Option<f32>> {
    let track = env
        .call_method(
            player,
            "getCurrentVideoTrack",
            "()Lorg/videolan/libvlc/interfaces/IMedia$VideoTrack;",
            &[],
        )?
        .l()?;
    if track.is_null() {
        return Ok(None);
    }
    Ok(frame_rate(
        env.get_field(&track, "frameRateNum", "I")?.i()?,
        env.get_field(&track, "frameRateDen", "I")?.i()?,
        env.call_method(player, "getRate", "()F", &[])?.f()?,
    ))
}

impl Player {
    pub fn display_rate(&mut self, env: &mut JNIEnv, views: &Surfaces, clock: u64, playing: bool) {
        let Some(cadence) = self.cadence.as_mut() else {
            return;
        };
        if !cadence.due(clock, playing) {
            return;
        }
        let mut update = || -> Result<()> {
            let fps = if playing {
                track_rate(env, &self.player)?
            } else {
                None
            };
            let Some(target) = cadence.request(clock, playing, fps) else {
                return Ok(());
            };
            let holder = env
                .call_method(
                    &views.video,
                    "getHolder",
                    "()Landroid/view/SurfaceHolder;",
                    &[],
                )?
                .l()?;
            let surface = env
                .call_method(holder, "getSurface", "()Landroid/view/Surface;", &[])?
                .l()?;
            if surface.is_null() || !env.call_method(&surface, "isValid", "()Z", &[])?.z()? {
                cadence.refresh();
                return Ok(());
            }
            // Two-argument API only requests seamless switches. 1 = fixed source.
            env.call_method(surface, "setFrameRate", "(FI)V", &[target.into(), 1.into()])?;
            cadence.applied(target);
            Ok(())
        };
        if update().is_err() {
            // A vendor rejecting the optional hint must never restart the stream.
            let _ = env.exception_clear();
            self.cadence = None;
        }
    }
}
