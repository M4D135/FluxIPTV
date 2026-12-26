use super::*;
// ALooper dispatch and all NativeActivity callbacks run on the same thread. No worker
// owns an Android pointer, and no global mutable instance survives destruction.
unsafe fn dispatch(
    a: *mut ANativeActivity,
    action: impl FnOnce(&mut App, &mut JNIEnv) -> Result<()>,
) {
    if (*a).instance.is_null() {
        return;
    }
    let app = &mut *(*a).instance.cast::<App>();
    let Ok(mut env) = JNIEnv::from_raw((*a).env.cast()) else {
        return;
    };
    if env.with_local_frame(384, |env| action(app, env)).is_err() {
        let _ = env.exception_clear();
        app.note = "Android n’a pas pu effectuer cette action.".into();
        let fallback: Result<()> = env.with_local_frame(128, |env| {
            if app.play.is_some() {
                app.stop(env)
            } else {
                app.draw(env)
            }
        });
        if fallback.is_err() {
            let _ = env.exception_clear();
            ANativeActivity_finish(a);
        }
    }
}

unsafe extern "C" fn on_input(_: i32, _: i32, data: *mut c_void) -> i32 {
    let a = data.cast::<ANativeActivity>();
    if (*a).instance.is_null() {
        return 0;
    }
    let queue = (*(*a).instance.cast::<App>()).queue;
    if queue.is_null() {
        return 0;
    }
    let mut event = std::ptr::null_mut();
    while AInputQueue_getEvent(queue, &mut event) >= 0 {
        if AInputQueue_preDispatchEvent(queue, event) != 0 {
            continue;
        }
        let mut handled = false;
        if AInputEvent_getType(event) == AINPUT_EVENT_TYPE_KEY as i32 {
            let code = AKeyEvent_getKeyCode(event);
            handled = matches!(code,4|7..=16|19..=23|66|67|82|84..=90|92|93|126|127|165..=167|172|183..=186);
            let down = AKeyEvent_getAction(event) == AKEY_EVENT_ACTION_DOWN as i32;
            let repeat = AKeyEvent_getRepeatCount(event);
            if handled && matches!(code, 23 | 66) {
                dispatch(a, |app, env| {
                    if let Some(key) = center_key(
                        &mut app.held,
                        code,
                        down,
                        repeat,
                        AKeyEvent_getFlags(event) & 0x20 != 0,
                    ) {
                        return app.key(env, key, true);
                    }
                    Ok(())
                });
            } else if handled
                && down
                && (repeat == 0 || matches!(code, 19..=22 | 67 | 89 | 90 | 92 | 93))
            {
                dispatch(a, |app, env| app.key(env, code, repeat == 0));
            }
        }
        AInputQueue_finishEvent(queue, event, handled as i32);
    }
    1
}

unsafe extern "C" fn bind(a: *mut ANativeActivity, queue: *mut AInputQueue) {
    if (*a).instance.is_null() {
        return;
    }
    (*(*a).instance.cast::<App>()).queue = queue;
    AInputQueue_attachLooper(queue, ALooper_forThread(), -1, Some(on_input), a.cast());
}
unsafe extern "C" fn detach(a: *mut ANativeActivity, queue: *mut AInputQueue) {
    if (*a).instance.is_null() {
        return;
    }
    AInputQueue_detachLooper(queue);
    (*(*a).instance.cast::<App>()).queue = std::ptr::null_mut();
}
unsafe extern "C" fn tick(fd: i32, _: i32, data: *mut c_void) -> i32 {
    let mut count = 0u64;
    if libc::read(fd, (&mut count as *mut u64).cast(), 8) == 8 {
        dispatch(data.cast(), |app, env| app.tick(env));
    }
    1
}
unsafe extern "C" fn pause(a: *mut ANativeActivity) {
    dispatch(a, |app, env| {
        app.images.cancel();
        app.set_timer(false);
        // Save the last highlighted tile on suspension, without writing the
        // profile file on every arrow repeat.
        app.save();
        if app.play.is_some() {
            app.release(env)?;
            app.suspended = true;
            app.menu.clear();
            if let Some(p) = &mut app.play {
                p.paused = true;
                p.ready = false;
            }
        }
        Ok(())
    });
}
unsafe extern "C" fn resume(a: *mut ANativeActivity) {
    dispatch(a, |app, env| {
        app.timer_mode();
        app.draw(env)
    });
}
unsafe extern "C" fn destroy(a: *mut ANativeActivity) {
    if (*a).instance.is_null() {
        return;
    }
    dispatch(a, |app, env| {
        if app.picker {
            env.set_field(&app.view.activity, "dockHandle", "J", 0i64.into())?;
        }
        if let Some(web) = &app.view.web {
            env.call_method(
                &app.view.surfaces.root,
                "removeView",
                "(Landroid/view/View;)V",
                &[(&web.view).into()],
            )?;
            env.call_method(&web.view, "destroy", "()V", &[])?;
        }
        if app.play.is_some() {
            app.release(env)?;
        }
        if let Some(core) = app.core.take() {
            core.close(env);
        }
        Ok(())
    });
    let app = Box::from_raw((*a).instance.cast::<App>());
    (*a).instance = std::ptr::null_mut();
    if !app.queue.is_null() {
        AInputQueue_detachLooper(app.queue);
    }
    ALooper_removeFd(ALooper_forThread(), app.timer);
    libc::close(app.timer);
}

#[no_mangle]
pub unsafe extern "C" fn ANativeActivity_onCreate(
    a: *mut ANativeActivity,
    _saved: *mut c_void,
    _size: usize,
) {
    let Ok(mut env) = JNIEnv::from_raw((*a).env.cast()) else {
        return;
    };
    let setup: Result<View> = env.with_local_frame(128, |env| {
        let activity = env.new_global_ref(JObject::from_raw((*a).clazz.cast()))?;
        View::new(env, activity)
    });
    let Ok(view) = setup else {
        let _ = env.exception_clear();
        ANativeActivity_finish(a);
        return;
    };
    let file = PathBuf::from(
        CStr::from_ptr((*a).internalDataPath)
            .to_string_lossy()
            .into_owned(),
    );
    let _ = std::fs::create_dir_all(&file);
    let timer = libc::timerfd_create(
        libc::CLOCK_MONOTONIC,
        libc::TFD_CLOEXEC | libc::TFD_NONBLOCK,
    );
    if timer < 0
        || ALooper_addFd(
            ALooper_forThread(),
            timer,
            -1,
            ALOOPER_EVENT_INPUT as i32,
            Some(tick),
            a.cast(),
        ) < 0
    {
        if timer >= 0 {
            libc::close(timer);
        }
        ANativeActivity_finish(a);
        return;
    }
    let app = Box::new(App::new(view, timer, file));
    (*a).instance = Box::into_raw(app).cast();
    let callbacks = &mut *(*a).callbacks;
    callbacks.onInputQueueCreated = Some(bind);
    callbacks.onInputQueueDestroyed = Some(detach);
    callbacks.onDestroy = Some(destroy);
    callbacks.onPause = Some(pause);
    callbacks.onResume = Some(resume);
    dispatch(a, |app, env| {
        app.picker = picker::bind(env, &app.view.activity, a).is_ok();
        if !app.picker {
            env.exception_clear()?;
        }
        if let Some(slot) = app.house.slot {
            app.restore(env, slot, false)?;
        }
        app.draw(env)
    });
}
