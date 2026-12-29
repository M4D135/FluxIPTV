//! Keep the VLC callback free to hand over the next picture while a single
//! serial consumer feeds AVFoundation. Producers cannot run more than two
//! queued pictures ahead. Flush and untimed samples fence the same FIFO.
use super::*;
use std::sync::mpsc::{sync_channel, SyncSender};
use std::thread::{self, ThreadId};
use std::time::Duration;

// Use the same monotonic time domain as Core Animation. An ordinary
// relative sleep may be coalesced by several ms at the 50 Hz handoff.
#[repr(C)]
#[derive(Default)]
struct Timebase {
    numer: u32,
    denom: u32,
}
extern "C" {
    fn mach_timebase_info(info: *mut Timebase) -> i32;
    fn mach_absolute_time() -> u64;
    fn mach_wait_until(deadline: u64) -> i32;
    fn pthread_set_qos_class_self_np(class: u32, relative_priority: i32) -> i32;
}

impl Timebase {
    fn for_worker() -> Self {
        const QOS_CLASS_USER_INITIATED: u32 = 0x19;
        let mut timebase = Self::default();
        unsafe {
            // Best effort, scoped to this one worker. Never busy-wait.
            pthread_set_qos_class_self_np(QOS_CLASS_USER_INITIATED, 0);
            if mach_timebase_info(&mut timebase) != 0 {
                return Self::default();
            }
        }
        timebase
    }

    fn wait(&self, us: u64) {
        if self.numer == 0 || self.denom == 0 {
            thread::sleep(Duration::from_micros(us));
            return;
        }
        // The helpers cap waits at 48 ms. Convert ns to host ticks.
        let ticks = us * 1000 * u64::from(self.denom) / u64::from(self.numer);
        unsafe {
            mach_wait_until(mach_absolute_time().saturating_add(ticks));
        }
    }
}

pub(super) enum Timing {
    Immediate,
    Movie,
    Avc,
    Avc4k,
    Hevc,
}

struct Picture {
    layer: Obj,
    cmd: Obj,
    sample: Obj,
    timing: Timing,
}

// Only the retained display layer, selector and immutable timing copy cross
// the thread boundary. The receiver never reads application or UIKit state.
unsafe impl Send for Picture {}

impl Drop for Picture {
    fn drop(&mut self) {
        if !self.sample.is_null() {
            unsafe { super::super::CFRelease(self.sample) };
        }
        v!(self.layer, "release");
    }
}

enum Task {
    Enqueue(Picture),
    Drain(SyncSender<()>),
}

struct Feeder {
    sender: SyncSender<Task>,
    thread: ThreadId,
}

static FEEDER: OnceLock<Option<Feeder>> = OnceLock::new();

fn start() -> Option<Feeder> {
    let (sender, jobs) = sync_channel(2);
    let worker = thread::Builder::new()
        .name("Dock video".into())
        .spawn(move || {
            let timebase = Timebase::for_worker();
            while let Ok(job) = jobs.recv() {
                match job {
                    Task::Enqueue(picture) => unsafe {
                        let pts = CMSampleBufferGetPresentationTimeStamp(picture.sample).seconds();
                        let now = CACurrentMediaTime();
                        let wait = match picture.timing {
                            Timing::Immediate => 0,
                            Timing::Movie => dock_tv::quality::movie_submit_wait_us(pts, now),
                            Timing::Avc4k => dock_tv::quality::avc_4k_submit_wait_us(pts, now),
                            Timing::Avc => dock_tv::quality::avc_submit_wait_us(pts, now),
                            Timing::Hevc => dock_tv::quality::hevc_submit_wait_us(pts, now),
                        };
                        if wait > 0 {
                            timebase.wait(wait);
                        }
                        let pool = objc_autoreleasePoolPush();
                        let mut info = Super {
                            object: picture.layer,
                            parent: base_layer(),
                        };
                        objc_msgSendSuper(&mut info, picture.cmd, picture.sample);
                        drop(picture);
                        objc_autoreleasePoolPop(pool);
                    },
                    Task::Drain(reply) => {
                        let _ = reply.send(());
                    }
                }
            }
        })
        .ok()?;
    Some(Feeder {
        sender,
        thread: worker.thread().id(),
    })
}

/// Transfers ownership of the timing copy only when the send succeeds.
pub(super) fn submit(layer: Obj, cmd: Obj, sample: Obj, timing: Timing) -> bool {
    let Some(feeder) = FEEDER.get_or_init(start) else {
        return false;
    };
    if feeder.thread == thread::current().id() {
        return false;
    }
    let picture = Picture {
        layer: o!(layer, "retain"),
        cmd,
        sample,
        timing,
    };
    if let Err(std::sync::mpsc::SendError(Task::Enqueue(mut failed))) =
        feeder.sender.send(Task::Enqueue(picture))
    {
        failed.sample = NIL;
        return false;
    }
    true
}

pub(super) fn drain() {
    let Some(Some(feeder)) = FEEDER.get() else {
        return;
    };
    if feeder.thread != thread::current().id() {
        let (reply, done) = sync_channel(1);
        if feeder.sender.send(Task::Drain(reply)).is_ok() {
            let _ = done.recv();
        }
    }
}
