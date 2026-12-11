// macOS: the menu bar line with team logos drawn inside the text ("[logo] 104 - 98 [logo] · 4Q 2:31").
// A status item has one image and one title; an attributed title with image attachments puts
// each logo next to its own score.

use objc2::runtime::AnyObject;
use objc2::{AllocAnyThread, MainThreadMarker};
use objc2_app_kit::{
    NSAttributedStringAttachmentConveniences, NSColor, NSFont, NSFontAttributeName, NSForegroundColorAttributeName, NSImage,
    NSTextAttachment,
};
use objc2_foundation::{NSAttributedString, NSData, NSDictionary, NSMutableAttributedString, NSPoint, NSRect, NSSize, NSString};

pub enum Piece {
    Text(String),
    /// PNG bytes
    Image(Vec<u8>),
}

/// Logo size in points.
const LOGO: f64 = 16.0;

/// Runs on the main thread (inside `with_inner_tray_icon`).
pub fn apply(inner: &tray_icon::TrayIcon, pieces: &[Piece]) {
    let Some(mtm) = MainThreadMarker::new() else { return };
    let Some(item) = inner.ns_status_item() else { return };
    let Some(button) = item.button(mtm) else { return };

    let font = NSFont::menuBarFontOfSize(0.0);
    // a dynamic color, so the text follows the menu bar's light or dark look
    let color = NSColor::labelColor();
    let keys = unsafe { [NSFontAttributeName, NSForegroundColorAttributeName] };
    let objs: [&AnyObject; 2] = [&font, &color];
    let attrs = NSDictionary::from_slices(&keys, &objs);

    let line = NSMutableAttributedString::new();
    for piece in pieces {
        match piece {
            Piece::Text(t) => {
                let s = unsafe {
                    NSAttributedString::initWithString_attributes(NSAttributedString::alloc(), &NSString::from_str(t), Some(&attrs))
                };
                line.appendAttributedString(&s);
            }
            Piece::Image(png) => {
                let Some(img) = NSImage::initWithData(NSImage::alloc(), &NSData::with_bytes(png)) else { continue };
                img.setSize(NSSize::new(LOGO, LOGO));
                let att = NSTextAttachment::new();
                att.setImage(Some(&img));
                // centered on the capital letters
                let y = (font.capHeight() - LOGO) / 2.0;
                att.setBounds(NSRect::new(NSPoint::new(0.0, y), NSSize::new(LOGO, LOGO)));
                line.appendAttributedString(&NSAttributedString::attributedStringWithAttachment(&att));
            }
        }
    }
    button.setAttributedTitle(&line);

    // tray-icon lays a click-catching view over the button; keep it as wide as the new title
    let frame = button.frame();
    for v in button.subviews().iter() {
        v.setFrame(frame);
    }
}
