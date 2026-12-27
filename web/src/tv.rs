//! Match tv-keyboard.mjs: touching a text field while moving through the
//! catalogue must not summon the soft keyboard on a TV.
use super::*;
fn text_field(el: &Element) -> bool {
    el.matches("textarea,input:not([type]),input[type=text],input[type=url],input[type=search],input[type=password],input[type=email],input[type=tel],input[type=number]").unwrap_or(false)
}
pub fn hold(el: &Element) {
    if !text_field(el) || el.get_attribute("inputmode").as_deref() == Some("none") {
        return;
    }
    if let Some(value) = el.get_attribute("inputmode") {
        attr(el, "data-keyboard", &value)
    }
    attr(el, "inputmode", "none")
}
pub fn enter(el: &Element) {
    if !text_field(el) || el.get_attribute("inputmode").as_deref() != Some("none") {
        return;
    }
    let Some(node) = el.dyn_ref::<HtmlElement>() else {
        return;
    };
    let _ = node.blur();
    if let Some(mode) = el.get_attribute("data-keyboard") {
        attr(el, "inputmode", &mode)
    } else {
        let _ = el.remove_attribute("inputmode");
    }
    let _ = node.focus();
}
fn leave(el: &Element) {
    let el = el.clone().unchecked_into::<HtmlElement>();
    hold(&el);
    let _ = el.blur();
    events::defer(
        move || {
            if el.is_connected()
                && doc()
                    .active_element()
                    .is_none_or(|a| a.node_name() == "BODY")
            {
                let _ = el.focus();
            }
        },
        80,
    )
}
fn editing(length: u32, start: Option<u32>, end: Option<u32>, back: bool) -> bool {
    if length == 0 {
        return false;
    }
    match (start, end) {
        (Some(a), Some(b)) => a != b || if back { a > 0 } else { b < length },
        _ => true,
    }
}
pub fn control(el: &Element, key: &str) -> bool {
    if key == "Enter"
        && el
            .matches("input[type=checkbox],input[type=radio]")
            .unwrap_or(false)
    {
        let e = el.clone().unchecked_into::<HtmlElement>();
        events::defer(
            move || {
                if e.is_connected() {
                    e.click()
                }
            },
            0,
        );
        return true;
    }
    let text = text_field(el);
    if text && key == "Enter" {
        if el.get_attribute("inputmode").as_deref() == Some("none") {
            enter(el);
            return true;
        }
        if shown("source-dialog")
            || matches!(
                el.id().as_str(),
                "channel-find" | "region-search" | "dock-folder"
            )
        {
            return false;
        }
        leave(el);
        return true;
    }
    let horizontal = matches!(key, "ArrowLeft" | "ArrowRight");
    if !horizontal && !matches!(key, "ArrowUp" | "ArrowDown") {
        return false;
    }
    if text {
        if horizontal {
            let get = |name: &str| js_sys::Reflect::get(el, &name.into()).ok();
            let position = |name: &str| get(name).and_then(|n| n.as_f64()).map(|n| n as u32);
            let len = get("value")
                .and_then(|s| s.as_string())
                .map_or(0, |s| s.encode_utf16().count() as u32);
            let rtl = window()
                .get_computed_style(el)
                .ok()
                .flatten()
                .is_some_and(|s| s.get_property_value("direction").as_deref() == Ok("rtl"));
            if editing(
                len,
                position("selectionStart"),
                position("selectionEnd"),
                (key == "ArrowLeft") ^ rtl,
            ) {
                return false;
            }
        } else if el.node_name() == "TEXTAREA"
            || matches!(el.id().as_str(), "channel-find" | "region-search")
        {
            return false;
        }
    }
    if el.node_name() == "SELECT" && !horizontal
        || horizontal && el.get_attribute("type").as_deref() == Some("range")
    {
        return false;
    }
    events::move_focus(key);
    true
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cursor_and_selection_keep_horizontal_arrows() {
        assert!(!editing(0, None, None, false));
        assert!(editing(6, None, None, true));
        assert!(!editing(6, Some(0), Some(0), true));
        assert!(editing(6, Some(0), Some(4), true));
        assert!(editing(6, Some(3), Some(3), false));
        assert!(!editing(6, Some(6), Some(6), false));
        assert!(editing(6, Some(6), Some(6), true));
    }
}
