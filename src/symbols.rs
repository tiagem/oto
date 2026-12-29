//! SF Symbols, drawn by AppKit into images Rune can tint.

use std::cell::RefCell;
use std::collections::HashMap;

use objc2::AllocAnyThread;
use objc2_app_kit::{NSBitmapImageRep, NSDeviceRGBColorSpace, NSGraphicsContext, NSImage, NSImageSymbolConfiguration};
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};
use rune::{Color, El, Pixels, el};

/// Pixels per point: enough for every Mac display.
const SCALE: f64 = 2.0;

type Drawn = Option<(Pixels, [f32; 2])>;

thread_local! {
    static DRAWN: RefCell<HashMap<(&'static str, u32), Drawn>> = RefCell::default();
}

/// The symbol `name` at `size` points in `color`. An unknown name leaves an empty box.
pub fn symbol(name: &'static str, size: f32, color: Color) -> El {
    let drawn = DRAWN.with(|cache| cache.borrow_mut().entry((name, size.to_bits())).or_insert_with(|| draw(name, size)).clone());
    match drawn {
        Some((pixels, [w, h])) => el().size(w, h).pixels(&pixels).pixels_tint(color),
        None => el().size(size, size),
    }
}

/// The symbol as straight RGBA, for the menu bar.
pub fn bitmap(name: &str, size: f32) -> Option<(u32, u32, Vec<u8>)> {
    let image = NSImage::imageWithSystemSymbolName_accessibilityDescription(&NSString::from_str(name), None)?;
    // Regular weight, at the size in pixels.
    let style = NSImageSymbolConfiguration::configurationWithPointSize_weight(f64::from(size) * SCALE, 0.0);
    let image = image.imageWithSymbolConfiguration(&style)?;
    let NSSize { width, height } = image.size();
    let (w, h) = (width.ceil() as isize, height.ceil() as isize);
    // SAFETY: with no planes given the representation allocates its own; the layout asked for is
    // 8-bit RGBA, which every Mac has.
    let canvas = unsafe {
        NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bytesPerRow_bitsPerPixel(
            NSBitmapImageRep::alloc(),
            std::ptr::null_mut(),
            w,
            h,
            8,
            4,
            true,
            false,
            NSDeviceRGBColorSpace,
            w * 4,
            32,
        )
    }?;
    let context = NSGraphicsContext::graphicsContextWithBitmapImageRep(&canvas)?;
    NSGraphicsContext::saveGraphicsState_class();
    NSGraphicsContext::setCurrentContext(Some(&context));
    image.drawInRect(NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(w as f64, h as f64)));
    context.flushGraphics();
    NSGraphicsContext::restoreGraphicsState_class();
    // SAFETY: the representation owns `w * 4 * h` bytes and outlives this copy.
    let bytes = unsafe { std::slice::from_raw_parts(canvas.bitmapData(), (w * 4 * h) as usize) };
    Some((w as u32, h as u32, bytes.to_vec()))
}

fn draw(name: &str, size: f32) -> Drawn {
    let (w, h, rgba) = bitmap(name, size)?;
    Some((Pixels::from_rgba(w, h, rgba), [w, h].map(|side| side as f32 / SCALE as f32)))
}
