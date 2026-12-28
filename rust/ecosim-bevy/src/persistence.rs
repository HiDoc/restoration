#[cfg(not(target_arch = "wasm32"))]
use std::path::PathBuf;

#[cfg(not(target_arch = "wasm32"))]
const SAVE_FILE: &str = "ecosim-save.json";
#[cfg(target_arch = "wasm32")]
const SAVE_KEY: &str = "ecosim.save.v1";

pub fn save_text(save: &str) -> Result<(), String> {
    #[cfg(target_arch = "wasm32")]
    {
        let window = web_sys::window().ok_or("Browser window is unavailable")?;
        let storage = window
            .local_storage()
            .map_err(|error| format!("Could not access browser storage: {error:?}"))?
            .ok_or("Browser local storage is unavailable")?;
        storage
            .set_item(SAVE_KEY, save)
            .map_err(|error| format!("Could not save to browser storage: {error:?}"))
    }

    #[cfg(not(target_arch = "wasm32"))]
    {
        let path = native_save_path()?;
        let parent = path
            .parent()
            .ok_or_else(|| format!("Save path has no parent: {}", path.display()))?;
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)
                .map_err(|error| format!("Could not create {}: {error}", parent.display()))?;
        }
        let temporary = path.with_extension(format!("tmp-{}", std::process::id()));
        let write_result = (|| {
            use std::io::Write;
            let mut file = std::fs::File::create(&temporary)
                .map_err(|error| format!("Could not create {}: {error}", temporary.display()))?;
            file.write_all(save.as_bytes())
                .map_err(|error| format!("Could not write {}: {error}", temporary.display()))?;
            file.sync_all()
                .map_err(|error| format!("Could not flush {}: {error}", temporary.display()))?;
            drop(file);
            std::fs::rename(&temporary, &path).map_err(|error| {
                format!(
                    "Could not replace {} with the new save: {error}",
                    path.display()
                )
            })
        })();
        if write_result.is_err() {
            let _ = std::fs::remove_file(&temporary);
        }
        write_result
    }
}

pub fn load_text() -> Result<Option<String>, String> {
    #[cfg(target_arch = "wasm32")]
    {
        let window = web_sys::window().ok_or("Browser window is unavailable")?;
        let storage = window
            .local_storage()
            .map_err(|error| format!("Could not access browser storage: {error:?}"))?
            .ok_or("Browser local storage is unavailable")?;
        storage
            .get_item(SAVE_KEY)
            .map_err(|error| format!("Could not read browser storage: {error:?}"))
    }

    #[cfg(not(target_arch = "wasm32"))]
    {
        let path = native_save_path()?;
        match std::fs::read_to_string(&path) {
            Ok(contents) => Ok(Some(contents)),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(format!("Could not read {}: {error}", path.display())),
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn native_save_path() -> Result<PathBuf, String> {
    if let Some(path) = std::env::var_os("ECOSIM_SAVE_PATH") {
        return Ok(PathBuf::from(path));
    }

    #[cfg(target_os = "macos")]
    let base = std::env::var_os("HOME")
        .map(PathBuf::from)
        .map(|home| home.join("Library/Application Support"));
    #[cfg(target_os = "windows")]
    let base = std::env::var_os("APPDATA").map(PathBuf::from);
    #[cfg(all(not(target_os = "macos"), not(target_os = "windows")))]
    let base = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME")
                .map(PathBuf::from)
                .map(|home| home.join(".local/share"))
        });

    base.map(|directory| directory.join("ecosim").join(SAVE_FILE))
        .ok_or_else(|| {
            "Could not determine an OS user data directory; set ECOSIM_SAVE_PATH".to_owned()
        })
}
