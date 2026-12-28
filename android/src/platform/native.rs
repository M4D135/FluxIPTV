//! Native Android fallback for the guide. It shares the live decoder's
//! existing FrameLayout and never owns, releases or rebinds a video surface.
use super::*;
use crate::epg::native::{GuideView, Tile};
use std::cell::RefCell;

#[derive(Default)]
pub(super) struct Panel(RefCell<Option<Layer>>);
struct Layer {
    frame: GlobalRef,
    controls: Vec<(GlobalRef, Tile)>,
    size: (i32, i32),
}

impl Panel {
    pub fn hide(&self, env: &mut JNIEnv, root: &JObject) -> Result<()> {
        if let Some(layer) = self.0.borrow_mut().take() {
            env.call_method(
                root,
                "removeView",
                "(Landroid/view/View;)V",
                &[(&layer.frame).into()],
            )?;
        }
        Ok(())
    }
    pub fn render(&self, env: &mut JNIEnv, v: &View, guide: GuideView) -> Result<()> {
        let root = &v.surfaces.root;
        let width = env.call_method(root, "getWidth", "()I", &[])?.i()?.max(1);
        let height = env.call_method(root, "getHeight", "()I", &[])?.i()?.max(1);
        let mut active = self.0.borrow_mut();
        if active.is_none() {
            let panel = component(env, &v.activity, "android/widget/FrameLayout")?;
            int(
                env,
                &panel,
                "setBackgroundColor",
                crate::epg::native::PANEL as i32,
            )?;
            let params = frame(env, MATCH, MATCH, 17)?;
            add(env, root, &panel, &params)?;
            *active = Some(Layer {
                frame: panel,
                controls: Vec::new(),
                size: (width, height),
            });
        }
        let Some(layer) = active.as_mut() else {
            return Ok(());
        };
        let resized = layer.size != (width, height);
        layer.size = (width, height);
        let tiles = guide.layout(width as f32 / v.density);
        let count = tiles.len();
        for (i, tile) in tiles.into_iter().enumerate() {
            if !resized && layer.controls.get(i).is_some_and(|(_, old)| *old == tile) {
                continue;
            }
            env.with_local_frame(32, |env| -> Result<()> {
                let [x, y, w, h] = tile.pixels(width, height);
                let params = frame(env, w, h, 51)?;
                env.call_method(
                    &params,
                    "setMargins",
                    "(IIII)V",
                    &[x.into(), y.into(), 0.into(), 0.into()],
                )?;
                let row = if let Some((existing, _)) = layer.controls.get(i) {
                    env.call_method(
                        existing,
                        "setLayoutParams",
                        "(Landroid/view/ViewGroup$LayoutParams;)V",
                        &[(&params).into()],
                    )?;
                    existing.clone()
                } else {
                    let row = component(env, &v.activity, "android/widget/TextView")?;
                    let end = env
                        .get_static_field(
                            "android/text/TextUtils$TruncateAt",
                            "END",
                            "Landroid/text/TextUtils$TruncateAt;",
                        )?
                        .l()?;
                    env.call_method(
                        &row,
                        "setEllipsize",
                        "(Landroid/text/TextUtils$TruncateAt;)V",
                        &[(&end).into()],
                    )?;
                    env.call_method(&row, "setIncludeFontPadding", "(Z)V", &[false.into()])?;
                    add(env, &layer.frame, &row, &params)?;
                    row
                };
                int(env, &row, "setGravity", if tile.center { 17 } else { 19 })?;
                int(env, &row, "setMaxLines", tile.lines)?;
                int(env, &row, "setTextColor", tile.foreground as i32)?;
                let px = (width as f32 * tile.size).min(h as f32 / (tile.lines as f32 * 1.35));
                let pad = if tile.center {
                    0
                } else {
                    (width / 175).min(w / 5)
                };
                env.call_method(
                    &row,
                    "setPadding",
                    "(IIII)V",
                    &[pad.into(), 0.into(), pad.into(), 0.into()],
                )?;
                env.call_method(&row, "setTextSize", "(IF)V", &[0.into(), px.into()])?;
                let shape =
                    env.new_object("android/graphics/drawable/GradientDrawable", "()V", &[])?;
                int(env, &shape, "setColor", tile.bg as i32)?;
                env.call_method(
                    &shape,
                    "setCornerRadius",
                    "(F)V",
                    &[(h.min(width / 36) as f32 * 0.32).into()],
                )?;
                if tile.focused {
                    let stroke = if guide.member.settings.contrast {
                        0xffffff00u32
                    } else {
                        0xffff3338u32
                    };
                    env.call_method(
                        &shape,
                        "setStroke",
                        "(II)V",
                        &[(width / 530).max(2).into(), (stroke as i32).into()],
                    )?;
                }
                env.call_method(
                    &row,
                    "setBackground",
                    "(Landroid/graphics/drawable/Drawable;)V",
                    &[(&shape).into()],
                )?;
                text(env, &row, &tile.label)?;
                if i == layer.controls.len() {
                    layer.controls.push((row, tile));
                } else {
                    layer.controls[i] = (row, tile);
                }
                Ok(())
            })?;
        }
        if layer.controls.len() > count {
            let removed = layer.controls.len() - count;
            env.call_method(
                &layer.frame,
                "removeViews",
                "(II)V",
                &[(count as i32).into(), (removed as i32).into()],
            )?;
            layer.controls.truncate(count);
        }
        int(env, &v.list, "setVisibility", 8)
    }
}
