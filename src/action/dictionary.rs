use crate::{
    config::{GlyphlowTheme, cgcolor_to_rgba},
    util::apply_line_spacing,
};
use core_foundation::{
    array::{CFArray, CFArrayGetCount, CFArrayGetValueAtIndex, CFArrayRef},
    base::{CFTypeRef, TCFType},
    set::{CFSet, CFSetGetCount, CFSetGetValues, CFSetRef},
    string::{CFString, CFStringRef},
};
use objc2::{
    rc::{Retained, autoreleasepool},
    runtime::AnyObject,
};
use objc2_app_kit::{
    NSDocumentTypeDocumentAttribute, NSHTMLTextDocumentType,
    NSMutableAttributedStringDocumentFormats,
};
use objc2_core_foundation::CFRetained;
use objc2_core_graphics::CGColor;
use objc2_foundation::{
    NSDictionary, NSMutableAttributedString, NSRange, NSString, NSUTF8StringEncoding,
};
use std::{collections::HashMap, ffi::c_void};

#[repr(C)]
struct __DCSDictionary(c_void);
type DCSDictionaryRef = *const __DCSDictionary;

#[link(name = "CoreServices", kind = "framework")]
unsafe extern "C" {
    fn DCSCopyAvailableDictionaries() -> CFSetRef;
    fn DCSCopyRecordsForSearchString(
        dictionary: DCSDictionaryRef,
        string: CFStringRef,
        u1: *mut c_void, // Usually NULL
        u2: *mut c_void, // Usually NULL
    ) -> CFArrayRef;
    fn DCSDictionaryGetName(dict: DCSDictionaryRef) -> CFStringRef;
    fn DCSRecordCopyData(record: CFTypeRef, version: u8) -> CFStringRef;
}

/// Look `word` up in the first configured dictionary that has it, as rich text.
pub(crate) fn get_dictionary_attributed_string(
    word: &str,
    dict_names: &[String],
    theme: &GlyphlowTheme,
) -> Option<Retained<NSMutableAttributedString>> {
    autoreleasepool(|_| {
        unsafe {
            let dicts_set_ref = DCSCopyAvailableDictionaries();
            if dicts_set_ref.is_null() {
                return None;
            }
            let dicts: CFSet<DCSDictionaryRef> = CFSet::wrap_under_create_rule(dicts_set_ref);

            let count = CFSetGetCount(dicts.as_concrete_TypeRef());
            let mut values: Vec<*const c_void> = vec![std::ptr::null(); count as usize];
            CFSetGetValues(dicts.as_concrete_TypeRef(), values.as_mut_ptr());

            let mut dictionaries = HashMap::new();
            let cfstring = CFString::new(word);

            for dict_ptr in values {
                if dict_ptr.is_null() {
                    continue;
                }
                let dict_ptr = dict_ptr as DCSDictionaryRef;

                let name_ref = DCSDictionaryGetName(dict_ptr);
                if name_ref.is_null() {
                    continue;
                }
                let name_cfstr = CFString::wrap_under_get_rule(name_ref);
                dictionaries.insert(name_cfstr.to_string(), dict_ptr);
            }

            // Respect the dict order preference
            for dict_name in dict_names {
                let Some(dict_ptr) = dictionaries.get(dict_name) else {
                    continue;
                };
                if dict_ptr.is_null() {
                    continue;
                }
                let records_ptr = DCSCopyRecordsForSearchString(
                    *dict_ptr,
                    cfstring.as_concrete_TypeRef(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                );

                if records_ptr.is_null() {
                    continue;
                }

                let record: CFArray<AnyObject> = CFArray::wrap_under_create_rule(records_ptr);
                let count = CFArrayGetCount(record.as_concrete_TypeRef());
                if count == 0 {
                    continue;
                }
                let first = CFArrayGetValueAtIndex(record.as_concrete_TypeRef(), 0);
                if first.is_null() {
                    continue;
                }
                let first_record = CFTypeRef::from(first);

                // NOTE: version = 2 means HTML + CSS
                let html_ptr = DCSRecordCopyData(first_record, 2);
                if !html_ptr.is_null() {
                    let html = CFString::wrap_under_create_rule(html_ptr);
                    let css = entry_css(theme);
                    if let Some(attr_string) =
                        html_to_attributed_string(&html.to_string(), Some(&css))
                    {
                        return Some(attr_string);
                    }
                }
            }
        }
        None
    })
}

/// Reserve the noncharacter U+FDD0 for injected indents. A numeric reference
/// survives import even when the record does not declare UTF-8.
const INDENT_ENTITY: &str = "&#xFDD0;";
const INDENT_UNIT: u16 = 0xfdd0;

/// The block state of one open element, as far as indentation is concerned.
#[derive(Clone, Copy, Default)]
struct LevelBlock {
    /// Starts a line, like `display: block` does.
    block: bool,
    /// Is a sense number, which hangs one level to the left.
    sn: bool,
    /// Is the `x_xd0` block, whose header hangs one level out.
    x_xd0: bool,
    /// Levels of left margin this element adds to everything inside it.
    margin: usize,
}

/// The line the next text node would open, if it opens one.
#[derive(Clone, Copy)]
struct Pending {
    /// A candidate has been seen and no text has followed it yet.
    open: bool,
    /// That line hangs one level to the left, like a sense number does.
    hangs: bool,
}

/// Insert one marker per indent level. All original bytes are copied verbatim.
fn indent_html(html: &str) -> String {
    let mut out = String::with_capacity(html.len() + 512);
    let mut stack: Vec<LevelBlock> = Vec::new();
    let mut pending = Pending {
        open: true,
        hangs: false,
    };
    let mut rest = html;

    loop {
        let Some(lt) = rest.find('<') else {
            emit_text(&mut out, rest, &stack, &mut pending);
            return out;
        };
        emit_text(&mut out, &rest[..lt], &stack, &mut pending);

        let tail = &rest[lt..];
        let Some(gt) = tail.find('>') else {
            out.push_str(tail);
            return out;
        };
        let tag = &tail[..=gt];
        rest = &tail[gt + 1..];
        out.push_str(tag);

        let name = tag_name(tag);
        let closing = tag.starts_with("</");
        if !closing && (is_tag(name, "style") || is_tag(name, "script")) {
            // Copied verbatim: a stylesheet is full of `>` selectors, and its
            // text must not be indented.
            let Some((end, _)) = rest
                .match_indices("</")
                .find(|&(i, _)| is_tag(tag_name(&rest[i..]), name))
            else {
                return html.to_owned();
            };
            out.push_str(&rest[..end]);
            rest = &rest[end..];
            continue;
        }

        if closing {
            if is_container(name) {
                stack.pop();
            }
            continue;
        }

        if is_tag(name, "br") {
            // A `<br>` opens a plain line: it takes the enclosing margin but
            // does not hang, so `pending` must not inherit the one before it.
            pending = Pending {
                open: true,
                hangs: false,
            };
            continue;
        }
        if !is_container(name) {
            continue;
        }
        if tag.ends_with("/>") {
            // Self-closing: there is nothing inside to indent, and pushing it
            // would leave the stack waiting for a close tag that never comes.
            continue;
        }

        let levels = tag_class(tag).map_or(LevelBlock::default(), class_levels);
        // Every element that could start a line is a candidate. Whether it
        // really does is the importer's decision, so `strip_stray_indents`
        // removes the ones that did not.
        if levels.block || levels.margin > 0 || !is_tag(name, "span") {
            pending = Pending {
                open: true,
                hangs: levels.x_xd0,
            };
        }
        stack.push(levels);
    }
}

/// Copy `text` through, opening a line with its indentation if it starts one.
fn emit_text(out: &mut String, text: &str, stack: &[LevelBlock], pending: &mut Pending) {
    if pending.open && !text.trim().is_empty() {
        let mut level: usize = stack.iter().map(|open| open.margin).sum();
        if pending.hangs || stack.last().is_some_and(|open| open.sn) {
            level = level.saturating_sub(1);
        }
        out.extend(std::iter::repeat_n(INDENT_ENTITY, level));
        pending.open = false;
    }
    out.push_str(text);
}

/// Drop the indentations that did not end up at the start of a line.
fn strip_stray_indents(text: &NSMutableAttributedString) {
    // UTF-16, because that is what `NSRange` counts in.
    let units: Vec<u16> = text.string().to_string().encode_utf16().collect();
    let mut stray: Vec<(usize, usize)> = Vec::new();
    let mut leading = true;
    let mut i = 0;

    while i < units.len() {
        match units[i] {
            INDENT_UNIT => {
                let start = i;
                while i < units.len() && units[i] == INDENT_UNIT {
                    i += 1;
                }
                // Keeping a run ends the leading position, so a second run on
                // the same line is stray even when only spaces separate them.
                if leading {
                    leading = false;
                } else {
                    stray.push((start, i - start));
                }
            }
            // A paragraph break: the next run may be a line's indentation.
            0x000A => {
                leading = true;
                i += 1;
            }
            // Space and tab, which do not end the leading position.
            0x0020 | 0x0009 => i += 1,
            _ => {
                leading = false;
                i += 1;
            }
        }
    }

    // Back to front, so that deleting one range cannot move the next.
    for (start, len) in stray.into_iter().rev() {
        text.deleteCharactersInRange(NSRange::new(start, len));
    }
    text.mutableString()
        .replaceOccurrencesOfString_withString_options_range(
            objc2_foundation::ns_string!("\u{fdd0}"),
            objc2_foundation::ns_string!("\u{2003}"),
            objc2_foundation::NSStringCompareOptions::LiteralSearch,
            NSRange::new(0, text.length()),
        );
}

/// The element name of `tag`, without the closing slash or any attributes.
fn tag_name(tag: &str) -> &str {
    tag.trim_start_matches(['<', '/'])
        .split(|c: char| c.is_whitespace() || c == '>' || c == '/')
        .next()
        .unwrap_or_default()
}

/// Whether `name` is `want`, ignoring case the way HTML does.
fn is_tag(name: &str, want: &str) -> bool {
    name.eq_ignore_ascii_case(want)
}

/// Whether `name` is an element whose margin and block-ness we track.
fn is_container(name: &str) -> bool {
    ["span", "p", "div"].iter().any(|want| is_tag(name, want))
}

/// The value of `tag`'s `class` attribute, if it has one.
fn tag_class(tag: &str) -> Option<&str> {
    let (head, rest) = tag.split_once("class=")?;
    // Attributes are whitespace-separated, so this cannot match the tail of
    // e.g. `data-class=`.
    if !head.ends_with(|c: char| c.is_whitespace()) {
        return None;
    }
    let quote = rest.chars().next().filter(|c| *c == '"' || *c == '\'')?;
    let value = &rest[1..];
    Some(&value[..value.find(quote)?])
}

/// What one element contributes to the indentation of the text inside it.
fn class_levels(class: &str) -> LevelBlock {
    let mut levels = LevelBlock::default();
    let mut has_sn = false;
    for token in class.split_whitespace() {
        levels.sn |= token == "sn";
        levels.x_xd0 |= token == "x_xd0";
        levels.block |= is_block_token(token);
        if matches!(token, "x_xd0" | "x_xo1" | "x_xo2") {
            levels.margin = levels.margin.max(1);
        }
        has_sn |= token == "hasSn";
    }
    // `x_xd0.hasSn`'s `2em` rule is commented out, so only the other `hasSn`
    // blocks add their second level.
    if has_sn && !levels.x_xd0 {
        levels.margin += 1;
    }
    levels
}

/// Whether `token` names one of the `display: block` level blocks.
fn is_block_token(token: &str) -> bool {
    let Some(rest) = token
        .strip_prefix("x_xd")
        .or_else(|| token.strip_prefix("x_xo"))
    else {
        return false;
    };
    rest.starts_with(|c: char| c.is_ascii_digit())
}

/// The stylesheet that colours the entry, on top of the record's own.
fn entry_css(theme: &GlyphlowTheme) -> String {
    format!(
        "<style>\nbody, body * {{ color: {} !important; }}\n{}{}{}{}</style>",
        hex(&theme.menu_fg_color),
        color_rule(&["span.hw"], &theme.menu_header_hl_color),
        color_rule(&["span.df", "span.trans"], &theme.menu_text_hl_color),
        color_rule(&["span.pos", "span.ps"], &theme.menu_error_hl_color),
        // An example's own translation is a `trans` too, and is not what the
        // entry is saying. Naming both ancestors outranks the rule above on
        // specificity, rather than on document order.
        color_rule(
            &[
                "span.exg span.trans",
                "span.eg span.trans",
                "span.ex span.trans"
            ],
            &theme.menu_fg_color
        ),
    )
}

/// One rule painting `selectors` and everything inside them, in `color`.
///
/// The descendants are the point: the text sits in a leaf (`posg > pos >
/// gp.tg_pos`) that the base rule would otherwise match directly.
fn color_rule(selectors: &[&str], color: &CFRetained<CGColor>) -> String {
    let color = hex(color);
    let mut all = Vec::with_capacity(selectors.len() * 2);
    for selector in selectors {
        all.push(format!("body {selector}"));
        all.push(format!("body {selector} *"));
    }
    format!("{} {{ color: {color} !important; }}\n", all.join(", "))
}

/// `color` as CSS `#rrggbbaa`.
fn hex(color: &CFRetained<CGColor>) -> String {
    let (r, g, b, a) = cgcolor_to_rgba(color).unwrap_or((255, 255, 255, 255));
    format!("#{r:02x}{g:02x}{b:02x}{a:02x}")
}

/// Converts an HTML string into an NSMutableAttributedString.
///
/// `css` goes in ahead of the document, which still applies its own rules on
/// top, so a caller that has to win has to say `!important`.
pub(crate) fn html_to_attributed_string(
    html: &str,
    css: Option<&str>,
) -> Option<Retained<NSMutableAttributedString>> {
    let indented = indent_html(html);
    let has_indents = indented.len() > html.len();
    let processed_html = match css {
        Some(css) => format!(
            "<html><meta charset=\"utf-8\" /><body>{}{}</body></html>",
            css, indented
        ),
        None => indented,
    };

    let ns_html = NSString::from_str(&processed_html);
    let data = ns_html.dataUsingEncoding(NSUTF8StringEncoding)?;

    unsafe {
        let options = NSDictionary::<_, AnyObject>::from_slices(
            &[NSDocumentTypeDocumentAttribute],
            &[NSHTMLTextDocumentType],
        );

        let attr_str = NSMutableAttributedString::new();
        attr_str
            .readFromData_options_documentAttributes_error(&data, &options, None)
            .ok()?;

        if has_indents {
            strip_stray_indents(&attr_str);
        }
        apply_line_spacing(&attr_str, NSRange::new(0, attr_str.length()));

        Some(attr_str)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use objc2_app_kit::{NSColor, NSForegroundColorAttributeName};

    const INDENT: char = '\u{2003}';

    const DICTIONARY_HTML: &str = r#"
<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<!DOCTYPE html PUBLIC "-//W3C//DTD XHTML 1.0 Transitional//EN" "http://www.w3.org/TR/xhtml1/DTD/xhtml1-transitional.dtd">
<html xmlns:d="http://www.apple.com/DTDs/DictionaryService-1.0.rng">
<head><meta http-equiv="Content-Type" content="text/html; charset=UTF-8" /></head>
<body><d:entry id="e_b-en-zh_hans0054435" d:title="notebook" class="entry" lang="zh-cmn-Hans" xml:lang="zh-cmn-Hans">
<span class="hwg x_xh0"><span d:dhw="1" role="text" class="hw">notebook </span>
<span prxid="notebook_gb_5b16" prlexid="optra0083961.001" dialect="BrE" class="prx">
<span class="gp tg_prx"> | </span><span class="gp tg_prx">BrE </span><span d:prn="UK_IPA solitary" soundFile="notebook#_gb_1" dialect="BrE" class="ph">ˈnəʊtbʊk<d:prn></d:prn></span>
<span class="gp tg_prx">, </span></span><span prxid="notebook_us_5b1c" prlexid="optra0083961.002" dialect="AmE" class="prx"><span class="gp tg_prx">AmE </span>
<span d:prn="UK_IPA solitary" soundFile="notebook#_us_1" dialect="AmE" class="ph">ˈnoʊtˌbʊk<d:prn></d:prn></span>
<span class="gp tg_prx"> | </span></span><span class="gp tg_hwg"> </span></span><span lexid="b-en-zh_hans0054435.001" class="gramb x_xd0"><span class="x_xdh">
<span d:pos="1" class="ps">noun <d:pos></d:pos></span><span class="gp">  </span> </span>
<span lexid="b-en-zh_hans0054435.002" class="semb x_xd1 hasSn"><span class="gp x_xdh sn ty_label tg_semb">① </span>
<span class="trg x_xd2"><span class="ind"><span class="gp tg_ind">(</span>small book<span class="gp tg_ind">) </span></span>
<span d:def="1" class="trans">笔记本 <d:def></d:def></span>
<span class="trans ty_pinyin">bǐjìběn </span></span></span><span lexid="b-en-zh_hans0054435.003" class="semb x_xd1 hasSn">
<span class="gp x_xdh sn ty_label tg_semb">② </span><span class="trg x_xd2"><span class="ind">
<span class="gp tg_ind">(</span>computer<span class="gp tg_ind">) </span></span>
<span d:def="1" class="trans">笔记本电脑 <d:def></d:def></span>
<span class="trans ty_pinyin">bǐjìběn diànnǎo</span></span>
<span class="exg x_xd2 hasSn"><span class="x_xdh"><span class="sn">▸ </span><span class="ex">a notebook computer <span class="underline">or</span> PC </span></span>
<span class="trg x_xd3"><span class="trans">一台笔记本电脑 </span></span></span></span></span></d:entry></body></html>
    "#;

    /// A record shape with the stylesheet that makes the level blocks break.
    const INDENTED_HTML: &str = r#"
<html><head><meta http-equiv="Content-Type" content="text/html; charset=UTF-8" />
<style>
span.x_xd0 { display: block; margin-left: 1.0em; }
span.x_xd1 { display: block; margin-left: 0em; }
span.x_xd1.hasSn { display: block; margin-left: 1.0em; }
span.x_xd2 { display: block; margin-left: 0em; }
span.x_xd2.hasSn { display: block; margin-left: 1.0em; }
span.x_xd3 { display: block; margin-left: 0em; }
</style></head><body>
<span class="hwg x_xh0"><span class="hw">new </span></span><span class="se1 x_xd0"><span class="posg x_xdh"><span class="pos">adjective</span></span>
<span class="msDict x_xd1 hasSn"><span class="x_xdh"><span class="sn">① </span><span class="ex">recently made</span></span>
<span class="trg x_xd2"><span class="trans">新的</span></span>
<span class="eg x_xd2 hasSn"><span class="x_xdh"><span class="sn">▸ </span><span class="ex">a new car</span></span>
<span class="trg x_xd3"><span class="trans">一辆新车</span></span></span>
</span></span></body></html>
    "#;

    /// The sense number is the line's first block, as in the bilingual records.
    const HANGING_HTML: &str = r#"
<html><head><meta http-equiv="Content-Type" content="text/html; charset=UTF-8" />
<style>
span.x_xd0 { display: block; margin-left: 1.0em; }
span.x_xd1 { display: block; margin-left: 0em; }
span.x_xd1.hasSn { display: block; margin-left: 1.0em; }
span.x_xd2 { display: block; margin-left: 0em; }
span.x_xd1.hasSn span.x_xdh.sn + span.x_xd2 { display: inline; }
</style></head><body>
<span class="hwg x_xh0"><span class="hw">notebook </span></span><span class="gramb x_xd0"><span class="x_xdh"><span class="ps">noun </span></span>
<span class="semb x_xd1 hasSn"><span class="gp x_xdh sn">① </span><span class="trg x_xd2"><span class="trans">笔记本</span></span></span>
</span></body></html>
    "#;

    /// The phrasal-verb section, which hangs off `x_xo1`/`x_xo2`.
    const PHRASAL_HTML: &str = r#"
<html><head><meta http-equiv="Content-Type" content="text/html; charset=UTF-8" />
<style>
span.x_xd0 { display: block; margin-left: 1.0em; }
span.x_xo0 { display: block; margin-left: 0em; }
span.x_xo1 { display: block; margin-left: 1em; }
span.x_xo2 { display: block; margin-left: 1em; }
span.x_xo3 { display: block; margin-left: 0em; }
</style></head><body>
<span class="hwg x_xh0"><span class="hw">power </span></span><span class="sg">
<span class="gramb x_xd0"><span class="x_xdh"><span class="ps">verb </span></span></span>
<span class="pvb x_xo0"><span class="gp x_xoh x_xoLblBlk">PHRASAL VERBS </span>
<span class="pvsec x_xo1"><span class="pvg x_xoh"><span class="pv">power down </span></span>
<span class="gramb x_xo2"><span class="x_xdh"><span class="ps">transitive verb </span></span>
<span class="semb x_xo3"><span class="trg x_xdt"><span class="trans">关掉 </span></span></span>
</span></span>
<span class="pvsec x_xo1"><span class="pvg x_xoh"><span class="pv">power up </span></span></span>
</span></span></body></html>
    "#;

    /// A block whose text is broken by a `<br>`.
    const BROKEN_LINE_HTML: &str = r#"
<html><head><meta http-equiv="Content-Type" content="text/html; charset=UTF-8" />
<style>
span.x_xd0 { display: block; margin-left: 1.0em; }
</style></head><body>
<span class="gramb x_xd0"><span class="ps">noun </span>first line<br>second line
</span></body></html>
    "#;

    /// A record that never declares a charset.
    const NO_CHARSET_HTML: &str = r#"
<html><head><STYLE>
span.x_xd1 { display: block; margin-left: 0em; }
span.x_xd1.hasSn { display: block; margin-left: 1.0em; }
</style></head><body>
<span class="hw">head</span><span class="trg x_xd1 hasSn">indented</span>
</body></html>
    "#;

    /// An example group as the bilingual records mark it: `eg`, not `exg`.
    const EXAMPLE_HTML: &str = r#"
<html><head><meta http-equiv="Content-Type" content="text/html; charset=UTF-8" /></head><body>
<span class="hw">notebook </span><span class="trg x_xdt"><span class="trans">筆記本</span></span>
<span class="eg x_xd3 hasSn"><span class="x_xdh"><span class="sn">▸ </span><span class="ex">a new notebook</span></span>
<span class="trg x_xd4"><span class="trans">一本新筆記本</span></span></span>
</body></html>
    "#;

    /// The imported text of `html`.
    fn text_of(html: &str) -> String {
        html_to_attributed_string(html, None)
            .expect("the sample should import")
            .string()
            .to_string()
    }

    /// Each non-empty line of `html`, as its indent in levels and its content.
    fn lines_of(html: &str) -> Vec<(usize, String)> {
        text_of(html)
            .split('\n')
            .filter(|line| !line.trim().is_empty())
            .map(|line| {
                let lead = line.chars().take_while(|c| *c == INDENT).count();
                (lead, line.trim_start_matches(INDENT).to_string())
            })
            .collect()
    }

    /// The indent level of each line of `html`.
    fn levels_of(html: &str) -> Vec<usize> {
        lines_of(html).iter().map(|(lead, _)| *lead).collect()
    }

    /// `html` imported with `entry_css`, for the colour tests.
    fn coloured(html: &str, theme: &GlyphlowTheme) -> Retained<NSMutableAttributedString> {
        html_to_attributed_string(html, Some(&entry_css(theme))).expect("the sample should import")
    }

    /// Whether `needle` in `attr` is painted `want`.
    ///
    /// The comparison is in sRGB: the theme's own `CGColor` is generic RGB, and
    /// `NSColor` equality does not convert between spaces.
    fn painted(attr: &NSMutableAttributedString, needle: &str, want: &CFRetained<CGColor>) -> bool {
        let (r, g, b, a) = cgcolor_to_rgba(want).expect("a valid colour");
        let [r, g, b, a] = [r, g, b, a].map(|c| c as f64 / 255.0);
        let want: Retained<AnyObject> = Retained::into_super(Retained::into_super(
            NSColor::colorWithSRGBRed_green_blue_alpha(r, g, b, a),
        ));
        unsafe { objc2::msg_send![&*colour(attr, needle), isEqual: &*want] }
    }

    /// The colour of the first `needle` in `attr`'s text.
    fn colour(attr: &NSMutableAttributedString, needle: &str) -> Retained<AnyObject> {
        let text = attr.string().to_string();
        let byte = text.find(needle).expect("the sample should contain it");
        // `attribute_atIndex` counts UTF-16 units; an indent is three bytes wide.
        let at = text[..byte].encode_utf16().count();
        let mut range = NSRange::new(0, 0);
        unsafe {
            attr.attribute_atIndex_effectiveRange(NSForegroundColorAttributeName, at, &mut range)
        }
        .expect("every character should be coloured")
    }

    #[test]
    fn test_nested_senses_are_indented() {
        assert_eq!(
            levels_of(INDENTED_HTML),
            [0, 0, 1, 2, 2, 3],
            "the headword and part of speech at the margin, then one level per block"
        );
    }

    #[test]
    fn test_phrasal_verbs_are_indented() {
        assert_eq!(
            levels_of(PHRASAL_HTML),
            [0, 0, 0, 1, 2, 2, 1],
            "the section label at the margin, its entries one level in"
        );
    }

    #[test]
    fn test_break_keeps_the_enclosing_margin() {
        // A `<br>` starts a plain continuation line, so it must not inherit the
        // hang the enclosing `x_xd0` gave the line before it.
        assert_eq!(
            levels_of(BROKEN_LINE_HTML),
            [0, 1],
            "the first line hangs to the margin, the wrapped one sits in it"
        );
    }

    #[test]
    fn test_only_generated_indents_are_removed_without_a_stylesheet() {
        // Nothing makes the level blocks break lines, so the entry is one
        // paragraph and every candidate indent is stray.
        let text = text_of(DICTIONARY_HTML);
        assert!(!text.contains(INDENT), "no indent should survive: {text:?}");
        let html = r#"left<span class="hasSn">&emsp;right</span>"#;
        assert_eq!(text_of(html), "left\u{2003}right");
    }

    #[test]
    fn test_self_closing_block_adds_no_level() {
        // If the empty block stayed on the stack, everything after it would be
        // one level too deep. Nothing here is imported, so no record is needed.
        let indented =
            indent_html(r#"<span class="semb x_xd1 hasSn"/><span class="trg x_xd1">flush</span>"#);
        assert_eq!(
            indented.matches(INDENT_ENTITY).count(),
            0,
            "no line of this entry is indented: {indented:?}"
        );
    }

    #[test]
    fn test_indent_survives_without_a_charset_declaration() {
        // The numeric marker survives import, even with mixed-case style tags.
        assert_eq!(
            levels_of(NO_CHARSET_HTML),
            [0, 1],
            "the second line should be one em space in"
        );
    }

    #[test]
    fn test_sense_number_hangs_left_of_its_translation() {
        let lines = lines_of(HANGING_HTML);
        let sense = lines
            .iter()
            .find(|(_, content)| content.contains('①'))
            .unwrap_or_else(|| panic!("no sense line in {lines:?}"));
        assert!(
            sense.1.contains("笔记本"),
            "the number and its translation share a line: {sense:?}"
        );
        assert_eq!(sense.0, 1, "the number hangs one level out: {lines:?}");
    }

    #[test]
    fn test_entry_css_paints_the_key_classes() {
        let theme = GlyphlowTheme::default();
        let attr = coloured(INDENTED_HTML, &theme);
        for (needle, want) in [
            ("new", &theme.menu_header_hl_color),
            ("新的", &theme.menu_text_hl_color),
            ("adjective", &theme.menu_error_hl_color),
        ] {
            assert!(
                painted(&attr, needle, want),
                "`{needle}` should take its theme colour"
            );
        }
    }

    #[test]
    fn test_example_translation_is_not_painted_as_the_meaning() {
        // Both translations are `span.trans`; only the sense's is the entry's
        // meaning, and the example's own stays in the base colour.
        let theme = GlyphlowTheme {
            menu_fg_color: CGColor::new_generic_rgb(0.5, 0.6, 0.7, 128.0 / 255.0),
            ..GlyphlowTheme::default()
        };
        for (html, sense, example) in [
            (DICTIONARY_HTML, "笔记本", "一台笔记本电脑"),
            (EXAMPLE_HTML, "筆記本", "一本新筆記本"),
        ] {
            let attr = coloured(html, &theme);
            assert!(
                painted(&attr, sense, &theme.menu_text_hl_color),
                "the sense's translation takes the meaning colour"
            );
            assert!(
                painted(&attr, example, &theme.menu_fg_color),
                "the example's translation stays at the base colour"
            );
        }
    }

    #[test]
    fn test_every_character_is_coloured() {
        // Nothing may be left to WebKit's own black, which the dark overlay
        // would swallow; the universal rule in `entry_css` is what prevents it.
        let attr = coloured(INDENTED_HTML, &GlyphlowTheme::default());
        let mut at = 0;
        while at < attr.length() {
            let mut range = NSRange::new(0, 0);
            let colour = unsafe {
                attr.attribute_atIndex_effectiveRange(
                    NSForegroundColorAttributeName,
                    at,
                    &mut range,
                )
            };
            assert!(colour.is_some(), "no colour at {at}");
            at += range.length.max(1);
        }
    }

    #[test]
    fn test_html_parsing_and_styling() {
        let text = text_of(DICTIONARY_HTML);
        for needle in ["notebook", "noun", "笔记本"] {
            assert!(
                text.contains(needle),
                "the text should contain {needle}: {text:?}"
            );
        }
        assert!(!text.contains('<'), "no markup should survive: {text:?}");
    }
}
