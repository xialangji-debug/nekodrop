// SPDX-License-Identifier: GPL-2.0-only
//! Never feed a GDI display name or unchecked settings value to GPUI.
//! Its Windows backend unwraps a failed .SystemUIFont lookup (also when
//! falling back from another missing family).
use std::{cell::Cell, sync::OnceLock};

struct Catalog {
    families: Vec<String>,
    icons: &'static str,
}

fn system_family<'a>(name: &'a str, available: impl Fn(&str) -> bool) -> Option<&'a str> {
    let mut family = name.trim();
    while !family.is_empty() && !family.starts_with(['.', '@']) && !family.contains('\0') {
        // A genuine family ending in "Light" takes priority over its base.
        if available(family) {
            return Some(family);
        }
        let (base, word) = family.rsplit_once(' ')?;
        if !matches!(
            word.to_ascii_lowercase().as_str(),
            "regular"
                | "medium"
                | "thin"
                | "light"
                | "bold"
                | "black"
                | "heavy"
                | "demibold"
                | "semibold"
                | "semilight"
                | "extralight"
                | "extrabold"
                | "ultralight"
                | "ultrabold"
                | "italic"
                | "normal"
                | "semi"
                | "extra"
                | "ultra"
                | "中等"
                | "常规"
                | "粗体"
                | "细体"
        ) {
            return None;
        }
        family = base.trim_end();
    }
    None
}

impl Catalog {
    fn build(system: &str, available: impl Fn(&str) -> bool) -> Self {
        let mut families = Vec::new();
        if let Some(family) = system_family(system, &available) {
            families.push(family.to_owned());
        }
        for family in [
            "Segoe UI Variable Text",
            "Segoe UI",
            "Microsoft YaHei UI",
            "Microsoft JhengHei UI",
            "Yu Gothic UI",
            "Malgun Gothic",
            "Leelawadee UI",
            "HarmonyOS Sans",
            "MiSans",
            "PingFang SC",
            "Noto Sans CJK SC",
            "Source Han Sans SC",
            "Arial",
            "Tahoma",
        ] {
            if !families.iter().any(|v| v.eq_ignore_ascii_case(family)) && available(family) {
                families.push(family.to_owned());
            }
        }
        if families.is_empty() {
            // DirectWrite enumeration itself failed: use the Windows baseline,
            // not the unverified system alias or a stale saved override.
            families.push("Segoe UI".into());
        }
        let icons = if available("Segoe Fluent Icons") {
            "Segoe Fluent Icons"
        } else if available("Segoe MDL2 Assets") {
            "Segoe MDL2 Assets"
        } else {
            ""
        };
        Self { families, icons }
    }

    fn index(&self, saved: &str) -> Option<usize> {
        self.families
            .iter()
            .position(|name| name.eq_ignore_ascii_case(saved))
    }
}

#[cfg(windows)]
fn load() -> Catalog {
    use windows::{
        Win32::{
            Graphics::{DirectWrite::*, Gdi::LOGFONTW},
            UI::WindowsAndMessaging::*,
        },
        core::HSTRING,
    };
    // Match the same local-only DirectWrite font set and query as GPUI.
    // No fonts are installed and no Windows preferences are changed.
    unsafe {
        let mut info = LOGFONTW::default();
        let _ = SystemParametersInfoW(
            SPI_GETICONTITLELOGFONT,
            std::mem::size_of::<LOGFONTW>() as u32,
            Some(std::ptr::addr_of_mut!(info).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        );
        let len = info
            .lfFaceName
            .iter()
            .position(|&c| c == 0)
            .unwrap_or(info.lfFaceName.len());
        let system = String::from_utf16_lossy(&info.lfFaceName[..len]);
        let fonts = (|| {
            let factory: IDWriteFactory3 = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED).ok()?;
            let mut collection = None;
            factory
                .GetSystemFontCollection(false, &mut collection, false)
                .ok()?;
            collection?.GetFontSet().ok()
        })();
        Catalog::build(&system, |name| {
            let Some(fonts) = &fonts else { return false };
            let Ok(faces) = fonts.GetMatchingFonts(
                &HSTRING::from(name),
                DWRITE_FONT_WEIGHT_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                DWRITE_FONT_STYLE_NORMAL,
            ) else {
                return false;
            };
            (0..faces.GetFontCount()).any(|i| {
                faces
                    .GetFontFaceReference(i)
                    .and_then(|f| f.CreateFontFace())
                    .is_ok()
            })
        })
    }
}

#[cfg(not(windows))]
fn load() -> Catalog {
    Catalog::build("", |_| false)
}

fn catalog() -> &'static Catalog {
    static FONTS: OnceLock<Catalog> = OnceLock::new();
    FONTS.get_or_init(load)
}

/// No saved choice: the face follows the language.
const AUTO: usize = usize::MAX;
thread_local! { static SELECTED: Cell<usize> = const { Cell::new(AUTO) }; }

// GPUI 0.2.2 drops DirectWrite's vertical glyph offsets. The fallback for
// Thai, Leelawadee UI, needs them to lift a tone mark above a vowel; Tahoma's
// marks sit within a pixel of their place without.
fn auto_face(c: &Catalog) -> &str {
    let thai = super::L::code() == "th";
    &c.families[c.index("Tahoma").filter(|_| thai).unwrap_or(0)]
}

pub fn activate(saved: &str) -> bool {
    let index = catalog().index(saved).unwrap_or(AUTO);
    SELECTED.replace(index) != index
}
pub fn ui_face() -> &'static str {
    let c = catalog();
    match c.families.get(SELECTED.get()) {
        Some(family) => family,
        None => auto_face(c),
    }
}
pub fn icon_face() -> &'static str {
    let icons = catalog().icons;
    if icons.is_empty() { ui_face() } else { icons }
}
pub fn label(saved: &str) -> String {
    let c = catalog();
    match c.index(saved) {
        Some(i) => c.families[i].clone(),
        None => format!("{} · {}", super::L::t("lang.auto"), auto_face(c)),
    }
}
pub fn choices() -> Vec<(String, String)> {
    std::iter::once((String::new(), label("")))
        .chain(catalog().families.iter().map(|f| (f.clone(), f.clone())))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gdi_weight_aliases_do_not_reach_gpui() {
        for family in ["HarmonyOS Sans", "MiSans", "PingFang SC"] {
            let name = format!("{family} Medium");
            let c = Catalog::build(&name, |n| n == family || n == "Segoe UI");
            assert_eq!(c.families[0], family);
            assert_eq!(c.index(&name), None);
            assert_eq!(c.index("segoe ui"), Some(1));
        }
        assert_eq!(
            system_family("Example Semi Bold", |n| n == "Example"),
            Some("Example")
        );
        assert_eq!(
            system_family("Example Light", |_| true),
            Some("Example Light")
        );
        assert_eq!(system_family(".SystemUIFont", |_| true), None);
        assert_eq!(system_family("Example Unknown", |n| n == "Example"), None);
    }
    #[test]
    fn missing_override_and_failed_enumeration_are_safe() {
        let c = Catalog::build("Missing Medium", |n| n == "Segoe UI");
        assert_eq!(c.families, ["Segoe UI"]);
        assert_eq!(c.index("Gone"), None);
        assert_eq!(Catalog::build("bogus", |_| false).families, ["Segoe UI"]);
    }
    #[cfg(windows)]
    #[test]
    fn installed_faces_are_explicit() {
        let c = catalog();
        println!("Windows resolved: {:?}; icons: {}", c.families, icon_face());
        assert!(!ui_face().starts_with('.'));
        assert!(!icon_face().starts_with('.'));
    }
}
