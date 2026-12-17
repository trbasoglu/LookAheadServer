//! Fonts for the languages the window's built-in ones have no letters for. They come from the
//! system: bundling them would add tens of megabytes to the program.

use crate::i18n::{self, Lang};
use eframe::egui::{Context, FontData, FontDefinitions, FontFamily};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

/// The fonts of every language are loaded, for the names in the language list.
static ALL_LOADED: AtomicBool = AtomicBool::new(false);

/// Loads only what the current language needs.
pub fn use_current(ctx: &Context) {
    ALL_LOADED.store(false, Ordering::Relaxed);
    ctx.set_fonts(definitions(&[i18n::current()]));
}

/// The language list shows each name in its own script. Call while it is open.
pub fn load_for_picker(ctx: &Context) {
    if !ALL_LOADED.swap(true, Ordering::Relaxed) {
        // The current language first: Japanese and Chinese draw the same characters differently.
        let mut langs = vec![i18n::current()];
        langs.extend(Lang::ALL);
        ctx.set_fonts(definitions(&langs));
    }
}

/// Frees what [load_for_picker] loaded. Call while the list is closed.
pub fn unload_after_picker(ctx: &Context) {
    if ALL_LOADED.load(Ordering::Relaxed) {
        use_current(ctx);
    }
}

/// The built-in fonts plus a system font for each of `langs` that needs one.
fn definitions(langs: &[Lang]) -> FontDefinitions {
    let mut defs = FontDefinitions::default();
    for (i, &lang) in langs.iter().enumerate() {
        for (path, index) in candidates(lang) {
            let name = path.display().to_string();
            if defs.font_data.contains_key(&name) {
                break;
            }
            let Ok(bytes) = std::fs::read(&path) else { continue };
            // egui panics on a font it cannot read.
            if ab_glyph::FontRef::try_from_slice_and_index(&bytes, index).is_err() {
                tracing::warn!("Yazı tipi okunamadı: {name}");
                continue;
            }
            let mut data = FontData::from_owned(bytes);
            data.index = index;
            defs.font_data.insert(name.clone(), data.into());
            defs.families.entry(FontFamily::Monospace).or_default().push(name.clone());
            let proportional = defs.families.entry(FontFamily::Proportional).or_default();
            // The built-in font has some Vietnamese letters; mixing two fonts in a word looks broken.
            if i == 0 && lang == Lang::Vi {
                proportional.insert(0, name);
            } else {
                proportional.push(name);
            }
            break;
        }
    }
    defs
}

/// System fonts for `lang`, best first, with the face's index in the file. Empty when the built-in
/// fonts are enough.
fn candidates(lang: Lang) -> Vec<(PathBuf, u32)> {
    if !matches!(lang, Lang::Vi | Lang::Ja | Lang::ZhHans | Lang::Ko) {
        return Vec::new();
    }
    if cfg!(windows) {
        let dir = PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into())).join("Fonts");
        let files: &[&str] = match lang {
            Lang::Vi => &["segoeui.ttf", "arial.ttf"],
            Lang::Ja => &["YuGothM.ttc", "meiryo.ttc", "msgothic.ttc"],
            Lang::ZhHans => &["msyh.ttc", "simsun.ttc"],
            _ => &["malgun.ttf", "gulim.ttc"],
        };
        return files.iter().map(|file| (dir.join(file), 0)).collect();
    }
    if cfg!(target_os = "macos") {
        return vec![("/System/Library/Fonts/Supplemental/Arial Unicode.ttf".into(), 0)];
    }
    let cjk = "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc";
    match lang {
        Lang::Vi => vec![("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf".into(), 0)],
        Lang::Ja => vec![(cjk.into(), 0)],
        Lang::Ko => vec![(cjk.into(), 1)],
        _ => vec![(cjk.into(), 2)],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::all_strings;
    use eframe::egui::{epaint::text::Fonts, Color32, FontId};

    /// None where the system lacks the font the language needs.
    fn fonts_for(lang: Lang) -> Option<Fonts> {
        let defs = definitions(&[lang]);
        let complete = candidates(lang).is_empty() || defs.font_data.len() > FontDefinitions::default().font_data.len();
        if !complete {
            eprintln!("no system font for {lang:?}, skipped");
        }
        complete.then(|| Fonts::new(1.0, 2048, defs))
    }

    #[test]
    fn every_language_can_be_drawn() {
        for lang in Lang::ALL {
            let Some(fonts) = fonts_for(lang) else { continue };
            for (key, text) in all_strings(lang) {
                for font in [FontId::proportional(14.0), FontId::monospace(12.0)] {
                    let missing: String = text.chars().filter(|c| !fonts.has_glyphs(&font, &c.to_string())).collect();
                    assert!(missing.is_empty(), "{lang:?} {key}: no glyph for {missing:?}");
                }
            }
        }
    }

    #[test]
    fn narrow_rows_fit_in_every_language() {
        let mut too_wide = Vec::new();
        for lang in Lang::ALL {
            let Some(fonts) = fonts_for(lang) else { continue };
            let strings = all_strings(lang);
            let width = |key: &str, font: FontId| {
                let text = strings[key].replace("{}", "120");
                fonts.layout_no_wrap(text, font, Color32::WHITE).size().x
            };
            // The smallest window (900) less the pose panel (340) and margins (44), then the three
            // buttons' padding (32 each) and the gaps between them.
            let buttons: f32 =
                ["pair_phone", "why_not_working", "hide_to_tray"].map(|key| width(key, FontId::proportional(14.0))).iter().sum();
            if buttons > 516.0 - 3.0 * 32.0 - 20.0 {
                too_wide.push(format!("{lang:?} buttons {buttons:.0} > 400"));
            }
            // The pose panel (340) less margins (40), the gaps and the dot before the jitter.
            let flow = width("flow", FontId::proportional(12.0))
                + width("per_second", FontId::monospace(12.0))
                + width("jitter", FontId::monospace(12.0));
            if flow > 300.0 - 20.0 - 15.0 {
                too_wide.push(format!("{lang:?} flow {flow:.0} > 265"));
            }
        }
        assert!(too_wide.is_empty(), "{too_wide:#?}");
    }

    #[test]
    fn the_language_list_can_be_drawn() {
        if Lang::ALL.into_iter().any(|lang| fonts_for(lang).is_none()) {
            return;
        }
        let fonts = Fonts::new(1.0, 2048, definitions(&Lang::ALL));
        for lang in Lang::ALL {
            assert!(fonts.has_glyphs(&FontId::proportional(14.0), lang.native_name()), "{lang:?}");
        }
    }
}
