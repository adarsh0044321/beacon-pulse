//! macOS remote input injection via CoreGraphics.
//!
//! Posts mouse and keyboard `CGEvent`s to the current session event tap,
//! mirroring the Win32 `SendInput` path on Windows.

use anyhow::Result;
use core_graphics::{
    display::display::{CGDisplayBounds, CGMainDisplayID},
    event::{CGEvent, CGEventType},
    event_source::{CGEventSource, CGEventSourceStateID},
    geometry::CGPoint,
};

/// Build a fresh combined-session event source for each injection.
fn event_source() -> Result<CGEventSource> {
    CGEventSource::new(CGEventSourceStateID::combined_session_state())
        .map_err(|_| anyhow::anyhow!("CoreGraphics: failed to create event source"))
}

/// Map normalized viewport coordinates (0..viewport_w/h) to absolute
/// display coordinates using the main display bounds.
fn screen_coords(norm_x: f32, norm_y: f32, viewport_w: u32, viewport_h: u32) -> (i32, i32) {
    let display_id = CGMainDisplayID();
    let bounds = unsafe { CGDisplayBounds(display_id) };
    let origin_x = bounds.origin.x as f32;
    let origin_y = bounds.origin.y as f32;
    let width = bounds.size.width as f32;
    let height = bounds.size.height as f32;
    if viewport_w == 0 || viewport_h == 0 || width == 0.0 || height == 0.0 {
        return (origin_x as i32, origin_y as i32);
    }
    let phys_x = origin_x + (norm_x / viewport_w as f32) * width;
    let phys_y = origin_y + (norm_y / viewport_h as f32) * height;
    (phys_x as i32, phys_y as i32)
}

fn post_event(event: CGEvent) {
    event.post(core_graphics::event::CGEventTapLocation::cg_session_event_tap());
}

pub fn inject_mouse_move(
    x: f32,
    y: f32,
    viewport_w: u32,
    viewport_h: u32,
    _display_id: Option<u8>,
    _target: Option<crate::CaptureTarget>,
) -> Result<()> {
    let (sx, sy) = screen_coords(x, y, viewport_w, viewport_h);
    let source = event_source()?;
    let position = CGPoint::new(sx as f64, sy as f64);
    let Some(event) = CGEvent::new_mouse_event(
        &source,
        CGEventType::mouseMoved,
        position,
        core_graphics::event::CGMouseButton::left,
    ) else {
        return Ok(());
    };
    post_event(event);
    Ok(())
}

pub fn inject_mouse_button(
    button: u8,
    pressed: bool,
    x: f32,
    y: f32,
    viewport_w: u32,
    viewport_h: u32,
    _display_id: Option<u8>,
    _target: Option<crate::CaptureTarget>,
) -> Result<()> {
    let (sx, sy) = screen_coords(x, y, viewport_w, viewport_h);
    let source = event_source()?;
    let position = CGPoint::new(sx as f64, sy as f64);
    let button = match button {
        0 => core_graphics::event::CGMouseButton::left,
        1 => core_graphics::event::CGMouseButton::right,
        2 => core_graphics::event::CGMouseButton::center,
        _ => return Ok(()),
    };
    let event_type = if pressed {
        match button {
            core_graphics::event::CGMouseButton::left => CGEventType::leftMouseDown,
            core_graphics::event::CGMouseButton::right => CGEventType::rightMouseDown,
            core_graphics::event::CGMouseButton::center => CGEventType::otherMouseDown,
        }
    } else {
        match button {
            core_graphics::event::CGMouseButton::left => CGEventType::leftMouseUp,
            core_graphics::event::CGMouseButton::right => CGEventType::rightMouseUp,
            core_graphics::event::CGMouseButton::center => CGEventType::otherMouseUp,
        }
    };
    let Some(event) = CGEvent::new_mouse_event(&source, event_type, position, button) else {
        return Ok(());
    };
    post_event(event);
    Ok(())
}

pub fn inject_mouse_scroll(delta: f32) -> Result<()> {
    let source = event_source()?;
    let wheel_delta = (delta * 120.0) as i32;
    let Some(event) = CGEvent::new_scroll_event(
        &source,
        core_graphics::event::CGScrollEventUnit::line,
        wheel_delta,
        0,
    ) else {
        return Ok(());
    };
    post_event(event);
    Ok(())
}

pub fn inject_key(vk: u16, scan: u16, pressed: bool, _is_extended: bool) -> Result<()> {
    let source = event_source()?;
    // CoreGraphics uses hardware keycodes (CGKeyCode). Prefer the scan code
    // when available, otherwise fall back to the virtual key code.
    let keycode = if scan != 0 { scan } else { vk };
    let Some(event) = CGEvent::new_keyboard_event(&source, keycode, pressed) else {
        return Ok(());
    };
    post_event(event);
    Ok(())
}

pub fn inject_key_release(vk: u16, scan: u16, _is_extended: bool) -> Result<()> {
    inject_key(vk, scan, false, false)
}

pub fn release_all_modifiers() -> Result<()> {
    let keycodes: [u16; 8] = [
        0x36, 0x3A, // left/right control
        0x38, 0x36, // left/right option (approx)
        0x38, 0x3A, // left/right shift (approx)
        0x37, 0x37, // left/right command (approx)
    ];
    let source = event_source()?;
    for &keycode in &keycodes {
        if let Some(event) = CGEvent::new_keyboard_event(&source, keycode, false) {
            post_event(event);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_screen_coords_clamp() {
        let (x, y) = screen_coords(0.0, 0.0, 1920, 1080);
        assert!(x >= 0 && y >= 0);
        let (x2, y2) = screen_coords(1920.0, 1080.0, 1920, 1080);
        assert!(x2 >= x && y2 >= y);
    }
}
