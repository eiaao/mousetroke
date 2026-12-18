//! Share native pet assets with the settings WebView without a second copy
//! in the embedded Vite bundle. Only paths in the renderer's static table work.
use std::borrow::Cow;
use tauri::utils::assets::{AssetKey, AssetsIter, CspHash};
use tauri::{App, Assets, Runtime};

pub(super) struct PetAssets<R: Runtime>(pub Box<dyn Assets<R>>);

impl<R: Runtime> Assets<R> for PetAssets<R> {
    fn setup(&self, app: &App<R>) {
        self.0.setup(app);
    }

    fn get(&self, key: &AssetKey) -> Option<Cow<'_, [u8]>> {
        if let Some(path) = key.as_ref().strip_prefix("/pet/") {
            let bytes = mousetroke_labs::assets::layer(path);
            return (!bytes.is_empty()).then_some(Cow::Borrowed(bytes));
        }
        self.0.get(key)
    }

    fn iter(&self) -> Box<AssetsIter<'_>> {
        self.0.iter()
    }

    fn csp_hashes(&self, path: &AssetKey) -> Box<dyn Iterator<Item = CspHash<'_>> + '_> {
        self.0.csp_hashes(path)
    }
}

#[cfg(all(test, feature = "custom-protocol"))]
mod tests {
    use super::*;

    #[test]
    fn packaged_preview_resolves_every_shared_drawing() {
        let context: tauri::Context<tauri::Wry> = tauri::generate_context!();
        let assets = PetAssets(context.assets);
        let catalog: serde_json::Value =
            serde_json::from_slice(mousetroke_labs::assets::MANIFEST).unwrap();
        for category in ["characters", "board", "mouse", "pad"] {
            for part in catalog[category].as_array().unwrap() {
                let layers = part["layers"].as_array().unwrap();
                let cover = part["moods"].get("cover");
                for file in layers.iter().chain(cover) {
                    let file = file.as_str().unwrap();
                    if file.ends_with("/head.svg") || file.ends_with("/front.svg") {
                        continue;
                    }
                    let key = AssetKey::from(format!("pet/{file}"));
                    let bytes = assets.get(&key).unwrap_or_else(|| panic!("missing {file}"));
                    assert!(!bytes.is_empty());
                    assert_eq!(bytes.as_ref(), mousetroke_labs::assets::layer(file));
                }
            }
        }
        assert!(assets.get(&AssetKey::from("pet/unknown.png")).is_none());
        assert!(assets.get(&AssetKey::from("index.html")).is_some());
    }
}
