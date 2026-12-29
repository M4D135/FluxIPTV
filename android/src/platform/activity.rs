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
        if (*(*a).instance.cast::<App>()).inactive {
            AInputQueue_finishEvent(queue, event, 0);
            continue;
        }
        let mut handled = false;
        if AInputEvent_getType(event) == AINPUT_EVENT_TYPE_KEY as i32 {
            let code = AKeyEvent_getKeyCode(event);
            let typing = (*(*a).instance.cast::<App>()).entry.is_some() && remote::printable(code);
            handled = remote::handles(code) || typing;
            let down = AKeyEvent_getAction(event) == AKEY_EVENT_ACTION_DOWN as i32;
            let repeat = AKeyEvent_getRepeatCount(event);
            if typing && down {
                dispatch(a, |app, env| {
                    let mapped = (|| -> Result<i32> {
                        let map = env
                            .call_static_method(
                                "android/view/KeyCharacterMap",
                                "load",
                                "(I)Landroid/view/KeyCharacterMap;",
                                &[AInputEvent_getDeviceId(event).into()],
                            )?
                            .l()?;
                        env.call_method(
                            &map,
                            "get",
                            "(II)I",
                            &[code.into(), AKeyEvent_getMetaState(event).into()],
                        )?
                        .i()
                    })();
                    match mapped {
                        Ok(value)
                            if app.entry.as_mut().is_some_and(|e| e.type_character(value)) =>
                        {
                            app.note.clear();
                            return app.draw(env);
                        }
                        Err(_) => env.exception_clear()?,
                        _ => {}
                    }
                    app.button(env, code, repeat == 0)
                });
            } else if handled && matches!(code, 23 | 66) {
                dispatch(a, |app, env| {
                    if let Some(key) = center_key(
                        &mut app.held,
                        code,
                        down,
                        repeat,
                        AKeyEvent_getFlags(event) & 0x20 != 0,
                    ) {
                        return app.button(env, key, true);
                    }
                    Ok(())
                });
            } else if handled
                && down
                && (repeat == 0 || matches!(code, 19..=22 | 67 | 89 | 90 | 92 | 93))
            {
                dispatch(a, |app, env| app.button(env, code, repeat == 0));
            }
        } else if AInputEvent_getType(event) == AINPUT_EVENT_TYPE_MOTION as i32
            && AInputEvent_getSource(event) & 2 != 0
            && AMotionEvent_getPointerCount(event) > 0
        {
            let action = AMotionEvent_getAction(event) & 255;
            handled = matches!(action, 0..=3 | 5 | 6);
            if action == 8 {
                if let Some(key) = remote::wheel(
                    AMotionEvent_getAxisValue(event, 10, 0),
                    AMotionEvent_getAxisValue(event, 9, 0),
                ) {
                    handled = true;
                    dispatch(a, |app, env| {
                        if app.bind_key.is_some() {
                            return Ok(());
                        }
                        let key = if let Some(grid) = app.grid.as_mut() {
                            let Some(key) = grid.wheel(key, Instant::now()) else {
                                return Ok(());
                            };
                            key
                        } else {
                            key
                        };
                        app.key(env, key, true)
                    });
                }
            } else if handled {
                dispatch(a, |app, env| {
                    let root = &app.view.surfaces.root;
                    let width = env.call_method(root, "getWidth", "()I", &[])?.i()?.max(1) as f32;
                    let height = env.call_method(root, "getHeight", "()I", &[])?.i()?.max(1) as f32;
                    let x = AMotionEvent_getX(event, 0) / width;
                    let y = AMotionEvent_getY(event, 0) / height;
                    let Some(gesture) =
                        app.touch
                            .input(action, x, y, AMotionEvent_getEventTime(event))
                    else {
                        return Ok(());
                    };
                    if app.bind_key.is_some() {
                        return Ok(());
                    }
                    let key = match gesture {
                        remote::Gesture::Swipe(k) => k,
                        remote::Gesture::Tap(x, y, long) => {
                            if let Some(grid) = app.grid.as_mut() {
                                let Some(key) = grid.touch(
                                    &app.browser,
                                    &app.guide,
                                    epoch() as i64,
                                    x,
                                    y,
                                    (
                                        width / app.view.density,
                                        crate::locale::english(app.house.current.settings.language),
                                    ),
                                ) else {
                                    return Ok(());
                                };
                                let details = long
                                    && matches!(grid.focus, crate::epg::grid::Focus::Row(_))
                                    && key == 23;
                                return app.grid_key(env, if details { 186 } else { key });
                            }
                            if app.waiting.is_none()
                                && app.entry.is_none()
                                && app.view.web.as_ref().is_some_and(|w| !w.broken.get())
                            {
                                if let Some(menu) = app.menu.last_mut() {
                                    if let Some(layout) = menu.page.library() {
                                        if let Some(index) = layout.touch(
                                            x,
                                            y,
                                            width,
                                            height,
                                            menu.selected,
                                            menu.rows.len(),
                                            &app.bar,
                                        ) {
                                            menu.selected = index;
                                            return app.key(env, 23, true);
                                        }
                                        return Ok(());
                                    }
                                }
                            }
                            if let Some(menu) = app.menu.last_mut().filter(|m| {
                                matches!(m.page, Page::Versions | Page::RecoverVersion)
                                    && app.view.web.as_ref().is_some_and(|web| !web.broken.get())
                            }) {
                                if let Some(index) = crate::versions::touch(
                                    menu.rows.len(),
                                    menu.selected,
                                    x,
                                    y,
                                    (width / app.view.density, height / app.view.density),
                                ) {
                                    menu.selected = index;
                                    return app.key(env, 23, true);
                                }
                                if !(0.15..=0.85).contains(&x) || x < 0.45 && y < 0.5 {
                                    return app.key(env, 4, true);
                                }
                                return Ok(());
                            }
                            let content =
                                app.menu.is_empty() && app.waiting.is_none() && app.entry.is_none();
                            if content && app.play.is_some() {
                                if long {
                                    186
                                } else if x < 0.24 {
                                    21
                                } else if x > 0.76 {
                                    22
                                } else {
                                    23
                                }
                            } else if content
                                && matches!(app.browser.filter, 1..=3)
                                && app.browser.query.is_empty()
                                && (!app.house.current.settings.dock_visible
                                    || crate::browse_grid::Grid::for_settings(
                                        &app.browser,
                                        &app.house.current.settings,
                                    )
                                    .columns()
                                        == 6)
                            {
                                let grid = crate::browse_grid::Grid::for_settings(
                                    &app.browser,
                                    &app.house.current.settings,
                                );
                                if y > 0.97 {
                                    remote::DOCK
                                } else if let Some(i) = if app.browser.filter == 1 {
                                    remote::live_cell(x, y, 0, 20)
                                } else if grid.columns() == 6 {
                                    remote::library_poster_cell(x, y)
                                } else {
                                    remote::poster_cell(x, y)
                                } {
                                    let index = grid.index(i, app.browser.selected);
                                    if index >= app.browser.matches.len() {
                                        return Ok(());
                                    }
                                    app.browser.toolbar = None;
                                    app.browser.selected = index;
                                    if long {
                                        186
                                    } else {
                                        23
                                    }
                                } else if x < 0.17 || (grid.columns() == 6 && x < 0.223) {
                                    remote::ZONES
                                } else {
                                    return Ok(());
                                }
                            } else if long {
                                186
                            } else if app
                                .menu
                                .last()
                                .is_some_and(|m| matches!(m.page, Page::Confirm(_)))
                            {
                                return Ok(());
                            } else if (0.32..0.68).contains(&x) && (0.25..0.75).contains(&y) {
                                23
                            } else {
                                return Ok(());
                            }
                        }
                    };
                    app.key(env, key, true)
                })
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
        app.inactive = true;
        app.set_timer(false);
        app.held = false;
        app.touch = Default::default();
        app.bind_key = None;
        app.images.cancel();
        if app.preview.take(None) == Take::Release {
            app.release(env)?;
        }
        // Save the last highlighted tile on suspension, without writing the
        // profile file on every arrow repeat.
        app.save();
        if app.play.is_some() {
            app.release(env)?;
            app.suspended = true;
            app.grid = None;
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
        app.inactive = false;
        app.poll_loaded(env)?;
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
        if app.play.is_some() || app.player.is_some() {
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
    let device = env.with_local_frame(8, |env| -> Result<String> {
        let locale = env
            .call_static_method(
                "java/util/Locale",
                "getDefault",
                "()Ljava/util/Locale;",
                &[],
            )?
            .l()?;
        let name = JString::from(
            env.call_method(&locale, "getLanguage", "()Ljava/lang/String;", &[])?
                .l()?,
        );
        let value = env.get_string(&name)?.into();
        Ok(value)
    });
    if let Ok(value) = device {
        crate::locale::system(&value);
    } else {
        let _ = env.exception_clear();
    }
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
            if let Ok(marker) = cache::RestoreMarker::automatic(&app.dir, slot) {
                app.restoring = Some(marker);
                app.restore(env, slot, false)?;
            } else {
                app.note =
                    "Reprise interrompue. Ouvrez la liste depuis Réglages, puis Sources.".into();
            }
        }
        app.draw(env)
    });
}
