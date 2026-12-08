//! A TrackIR game's real title, for the phone and the window, instead of its program name:
//! `ProjectWingman-Win64-Shipping` -> `Project Wingman`.
//!
//! In order: the Steam library's name for the game's install folder, the Epic Games launcher's
//! name for it, the title the program carries in its version resource (unless that names the
//! engine, as Farming Simulator's `GIANTS Engine` does), and last the program name made readable.

use std::path::Path;

/// The title of the game whose program is at `exe_path` (if known) and is named `exe_name`.
pub fn resolve(exe_name: &str, exe_path: Option<&Path>) -> String {
    exe_path
        .and_then(|path| steam_title(path).or_else(|| epic_title(path)).or_else(|| version_title(path)))
        .unwrap_or_else(|| tidy_exe_name(exe_name))
}

/// `...\steamapps\common\<folder>\...` -> the `name` of the `appmanifest_*.acf` whose
/// `installdir` is that folder.
fn steam_title(exe_path: &Path) -> Option<String> {
    let folder = exe_path.ancestors().find(|dir| {
        let parent = dir.parent();
        parent.and_then(Path::file_name).is_some_and(|n| n.eq_ignore_ascii_case("common"))
            && parent
                .and_then(Path::parent)
                .and_then(Path::file_name)
                .is_some_and(|n| n.eq_ignore_ascii_case("steamapps"))
    })?;
    let install_dir = folder.file_name()?.to_string_lossy();
    let steamapps = folder.parent()?.parent()?;
    std::fs::read_dir(steamapps).ok()?.flatten().find_map(|entry| {
        let file = entry.file_name().to_string_lossy().to_ascii_lowercase();
        if !(file.starts_with("appmanifest_") && file.ends_with(".acf")) {
            return None;
        }
        let text = std::fs::read_to_string(entry.path()).ok()?;
        let installdir = acf_value(&text, "installdir")?;
        installdir.eq_ignore_ascii_case(&install_dir).then(|| acf_value(&text, "name")).flatten()
    })
}

/// The Epic Games launcher's `DisplayName` for the install folder the program is in.
fn epic_title(exe_path: &Path) -> Option<String> {
    let program_data = std::env::var_os("ProgramData")?;
    let manifests = Path::new(&program_data).join(r"Epic\EpicGamesLauncher\Data\Manifests");
    epic_title_in(&manifests, exe_path)
}

/// Of the `.item` manifests in `manifests`, the one whose `InstallLocation` holds the program;
/// the deepest one if several do.
fn epic_title_in(manifests: &Path, exe_path: &Path) -> Option<String> {
    let exe = exe_path.to_string_lossy().replace('/', "\\").to_lowercase();
    std::fs::read_dir(manifests)
        .ok()?
        .flatten()
        .filter(|entry| entry.path().extension().is_some_and(|ext| ext.eq_ignore_ascii_case("item")))
        .filter_map(|entry| {
            let item: serde_json::Value = serde_json::from_slice(&std::fs::read(entry.path()).ok()?).ok()?;
            let location = item.get("InstallLocation")?.as_str()?.replace('/', "\\").to_lowercase();
            let location = location.trim_end_matches('\\');
            let inside = !location.is_empty()
                && exe.strip_prefix(location).is_some_and(|rest| rest.starts_with('\\'));
            let name = item.get("DisplayName")?.as_str()?.trim();
            (inside && !name.is_empty()).then(|| (location.len(), name.to_string()))
        })
        .max_by_key(|(depth, _)| *depth)
        .map(|(_, name)| name)
}

/// The value of a top-level `"key"  "value"` line in a Steam `.acf` file.
fn acf_value(text: &str, key: &str) -> Option<String> {
    text.lines().find_map(|line| {
        let mut parts = line.trim().split('"').filter(|part| !part.trim().is_empty());
        (parts.next()? == key).then(|| parts.next()).flatten().map(|value| value.trim().to_string())
    })
    .filter(|value| !value.is_empty())
}

/// `ProductName`, else `FileDescription`, from the program's version resource.
#[cfg(windows)]
fn version_title(exe_path: &Path) -> Option<String> {
    use windows::core::{HSTRING, PCWSTR};
    use windows::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW};

    let path = HSTRING::from(exe_path.as_os_str());
    let size = unsafe { GetFileVersionInfoSizeW(&path, None) };
    if size == 0 {
        return None;
    }
    let mut block = vec![0u8; size as usize];
    unsafe { GetFileVersionInfoW(&path, 0, size, block.as_mut_ptr().cast()) }.ok()?;

    let query = |sub: &str| -> Option<(*const u8, u32)> {
        let sub = HSTRING::from(sub);
        let mut ptr = std::ptr::null_mut();
        let mut len = 0u32;
        let found = unsafe { VerQueryValueW(block.as_ptr().cast(), PCWSTR(sub.as_ptr()), &mut ptr, &mut len) };
        (found.as_bool() && !ptr.is_null() && len > 0).then_some((ptr.cast::<u8>().cast_const(), len))
    };
    // The first language/code page the resource lists; 0409/04B0 (US English, Unicode) if none.
    let translation = query(r"\VarFileInfo\Translation")
        .filter(|&(_, len)| len >= 4)
        .map(|(ptr, _)| unsafe {
            let words = ptr.cast::<u16>();
            (words.read_unaligned(), words.add(1).read_unaligned())
        })
        .unwrap_or((0x0409, 0x04B0));
    ["ProductName", "FileDescription"].into_iter().find_map(|field| {
        let (ptr, len) = query(&format!(r"\StringFileInfo\{:04x}{:04x}\{field}", translation.0, translation.1))?;
        let chars = unsafe { std::slice::from_raw_parts(ptr.cast::<u16>(), len as usize) };
        let end = chars.iter().position(|&c| c == 0).unwrap_or(chars.len());
        usable_title(&String::from_utf16_lossy(&chars[..end]))
    })
}

#[cfg(not(windows))]
fn version_title(_exe_path: &Path) -> Option<String> {
    None
}

/// Drops version-resource values that are not a game's title: Unreal's stand-ins, and names of
/// an engine, launcher or startup program (`GIANTS Engine 8.0.0`, `GIANTS Startup`).
fn usable_title(value: &str) -> Option<String> {
    let value = value.trim();
    let value = value.strip_suffix(" - Steam").unwrap_or(value).trim();
    const GENERIC: [&str; 3] = ["BootstrapPackagedGame", "UnrealGame", "UE4Game"];
    const NOT_A_GAME: [&str; 3] = ["engine", "launcher", "startup"];
    let names_a_tool = value
        .split(|c: char| !c.is_alphanumeric())
        .any(|word| NOT_A_GAME.iter().any(|w| word.eq_ignore_ascii_case(w)));
    (!value.is_empty() && !names_a_tool && !GENERIC.iter().any(|g| value.eq_ignore_ascii_case(g)))
        .then(|| value.to_string())
}

/// `ProjectWingman-Win64-Shipping` -> `Project Wingman`, `FarmingSimulator2019Game` ->
/// `Farming Simulator 2019`: drops Unreal's build suffix and a trailing `Game`, breaks CamelCase
/// (and, in CamelCase names, numbers) and underscores into words.
fn tidy_exe_name(exe_name: &str) -> String {
    let mut name = exe_name;
    if let Some(cut) = name.find("-Win").filter(|_| name.ends_with("-Shipping")) {
        name = &name[..cut];
    }
    let name = name.replace('_', " ");
    if name.contains(' ') {
        return name.trim().to_string();
    }
    let chars: Vec<char> = name.chars().collect();
    let camel = chars.windows(2).any(|w| w[0].is_lowercase() && w[1].is_uppercase());
    let mut out = String::with_capacity(name.len() + 4);
    for (i, &c) in chars.iter().enumerate() {
        if let Some(&prev) = i.checked_sub(1).and_then(|p| chars.get(p)) {
            let word = c.is_uppercase() && (prev.is_lowercase() || prev.is_ascii_digit());
            let number = camel && c.is_ascii_digit() && prev.is_alphabetic();
            if word || number {
                out.push(' ');
            }
        }
        out.push(c);
    }
    match out.rsplit_once(' ') {
        Some((rest, "Game")) => rest.to_string(),
        _ => out,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn makes_program_names_readable() {
        assert_eq!(tidy_exe_name("ProjectWingman-Win64-Shipping"), "Project Wingman");
        assert_eq!(tidy_exe_name("eurotrucks2"), "eurotrucks2");
        assert_eq!(tidy_exe_name("Bus Simulator 21"), "Bus Simulator 21");
        assert_eq!(tidy_exe_name("DCS_World"), "DCS World");
        assert_eq!(tidy_exe_name("IL2"), "IL2");
        assert_eq!(tidy_exe_name("FarmingSimulator2019Game"), "Farming Simulator 2019");
        assert_eq!(tidy_exe_name("BusSimulator18-Win64-Shipping"), "Bus Simulator 18");
        assert_eq!(tidy_exe_name("Game"), "Game");
    }

    #[test]
    fn finds_the_title_in_epic_manifests() {
        let root = std::env::temp_dir().join(format!("lookahead-epic-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let item = |location: &str, name: &str| {
            serde_json::json!({ "InstallLocation": location, "DisplayName": name }).to_string()
        };
        std::fs::write(root.join("A.item"), item(r"D:\FarmingSimulator19", "Farming Simulator 19")).unwrap();
        std::fs::write(root.join("B.item"), item(r"D:\FarmingSimulator19x", "Other")).unwrap();
        std::fs::write(root.join("C.item"), item(r"C:\FarmingSimulator22", "Farming Simulator 22")).unwrap();
        let exe = Path::new(r"D:\FarmingSimulator19\x64\FarmingSimulator2019Game.exe");
        assert_eq!(epic_title_in(&root, exe).as_deref(), Some("Farming Simulator 19"));
        assert_eq!(epic_title_in(&root, Path::new(r"E:\Other\game.exe")), None);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn reads_steam_manifests() {
        let acf = "\"AppState\"\n{\n\t\"appid\"\t\t\"895870\"\n\t\"name\"\t\t\"Project Wingman\"\n\t\"installdir\"\t\t\"Project Wingman\"\n}";
        assert_eq!(acf_value(acf, "name").as_deref(), Some("Project Wingman"));
        assert_eq!(acf_value(acf, "installdir").as_deref(), Some("Project Wingman"));
        assert_eq!(acf_value(acf, "missing"), None);
    }

    #[test]
    fn finds_the_title_in_a_steam_library() {
        let root = std::env::temp_dir().join(format!("lookahead-steam-{}", std::process::id()));
        let bin = root.join(r"steamapps/common/Project Wingman/ProjectWingman/Binaries/Win64");
        std::fs::create_dir_all(&bin).unwrap();
        std::fs::write(
            root.join("steamapps/appmanifest_895870.acf"),
            "\"AppState\"\n{\n\t\"name\"\t\t\"Project Wingman\"\n\t\"installdir\"\t\t\"Project Wingman\"\n}",
        )
        .unwrap();
        let exe = bin.join("ProjectWingman-Win64-Shipping.exe");
        assert_eq!(steam_title(&exe).as_deref(), Some("Project Wingman"));
        assert_eq!(resolve("ProjectWingman-Win64-Shipping", None), "Project Wingman");
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn skips_generic_version_titles() {
        assert_eq!(usable_title("Euro Truck Simulator 2 - Steam").as_deref(), Some("Euro Truck Simulator 2"));
        assert_eq!(usable_title("BootstrapPackagedGame"), None);
        assert_eq!(usable_title("GIANTS Engine"), None);
        assert_eq!(usable_title("GIANTS Engine 8.0.0"), None);
        assert_eq!(usable_title("GIANTS Startup"), None);
        assert_eq!(usable_title("Bus Simulator 21").as_deref(), Some("Bus Simulator 21"));
        assert_eq!(usable_title("  "), None);
    }
}
