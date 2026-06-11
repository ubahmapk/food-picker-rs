use std::path::Path;

use crate::{error::AppError, models::PlacesData};

pub fn load_places(path: &Path) -> PlacesData {
    let Ok(content) = std::fs::read_to_string(path) else {
        return PlacesData::default();
    };
    toml::from_str(&content).unwrap_or_default()
}

pub fn save_places(path: &Path, data: &PlacesData) -> Result<(), AppError> {
    let content = toml::to_string(data).map_err(|e| AppError::Parse(e.to_string()))?;
    let tmp_path = path.with_extension("toml.tmp");
    std::fs::write(&tmp_path, content)?;
    std::fs::rename(&tmp_path, path)?;
    Ok(())
}

pub fn export_toml(data: &PlacesData) -> Result<Vec<u8>, AppError> {
    toml::to_string(data)
        .map(|s| s.into_bytes())
        .map_err(|e| AppError::Parse(e.to_string()))
}

pub fn export_json(data: &PlacesData) -> Result<Vec<u8>, AppError> {
    serde_json::to_vec_pretty(data).map_err(AppError::from)
}

pub fn import_data(bytes: &[u8], format: &str) -> Result<PlacesData, AppError> {
    let data = match format {
        "toml" => {
            let s = std::str::from_utf8(bytes).map_err(|e| AppError::Parse(e.to_string()))?;
            toml::from_str(s)?
        }
        "json" => serde_json::from_slice(bytes)?,
        _ => return Err(AppError::Parse(format!("unsupported format: {format}"))),
    };
    validate_places_data(&data)?;
    Ok(data)
}

fn validate_places_data(data: &PlacesData) -> Result<(), AppError> {
    for cat in &data.categories {
        if cat.trim().is_empty() {
            return Err(AppError::Validation("category name cannot be empty".into()));
        }
    }
    for place in &data.places {
        if place.name.trim().is_empty() {
            return Err(AppError::Validation("place name cannot be empty".into()));
        }
        if place.categories.is_empty() {
            return Err(AppError::Validation(format!(
                "place '{}' has no categories",
                place.name
            )));
        }
        for cat in &place.categories {
            if !data.categories.contains(cat) {
                return Err(AppError::Validation(format!(
                    "place '{}' references unknown category '{}'",
                    place.name, cat
                )));
            }
        }
    }
    Ok(())
}
