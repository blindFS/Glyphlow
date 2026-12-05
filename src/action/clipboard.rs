//! Reading and writing the general pasteboard.

use objc2::rc::autoreleasepool;
use objc2::runtime::ProtocolObject;
use objc2_app_kit::{NSPasteboard, NSPasteboardTypeString};
use objc2_foundation::{NSArray, NSString};

pub fn text_to_clipboard(text: &str) {
    autoreleasepool(|_| {
        let pb = NSPasteboard::generalPasteboard();
        pb.clearContents();
        let ns_string = NSString::from_str(text);
        let proto_string = ProtocolObject::from_retained(ns_string);
        let objects = NSArray::from_retained_slice(&[proto_string]);
        pb.writeObjects(&objects);
    })
}

pub(crate) fn text_from_clipboard() -> Option<String> {
    autoreleasepool(|_| {
        let pb = NSPasteboard::generalPasteboard();
        pb.stringForType(unsafe { NSPasteboardTypeString })
            .map(|rnss| rnss.to_string())
    })
}
