use crate::dsp::settings::AnalysisSettings;

const STORAGE_KEY: &str = "spectrum-analyzer.settings.v1";

fn local_storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok().flatten()
}

pub fn load_settings() -> AnalysisSettings {
    local_storage()
        .and_then(|storage| storage.get_item(STORAGE_KEY).ok().flatten())
        .map(|raw| AnalysisSettings::decode(&raw))
        .unwrap_or_default()
}

pub fn save_settings(settings: &AnalysisSettings) {
    if let Some(storage) = local_storage() {
        let _ = storage.set_item(STORAGE_KEY, &settings.encode());
    }
}
