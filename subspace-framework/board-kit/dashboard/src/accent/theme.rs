use std::{collections::BTreeMap, rc::Rc};

use super::{VariantMarks, marks};
use crate::{Tokens, density::Density, tokens::ThemeTones};
use gpui_kit::component::{Theme, ThemeSet, try_parse_color};

/// Applies each variant's theme, density and tones in the same order as
/// `Tokens::current`, then measures the shared accent treatments.
// qual:api - Host applications lint their bundled and product theme documents.
pub fn theme_marks(document: &str) -> Result<Vec<VariantMarks>, String> {
    let set: ThemeSet = serde_json::from_str(document).map_err(|error| error.to_string())?;
    let raw: serde_json::Value =
        serde_json::from_str(document).map_err(|error| error.to_string())?;
    set.themes
        .into_iter()
        .enumerate()
        .map(|(index, config)| {
            let name = config.name.to_string();
            let block = raw["themes"][index]
                .get("subspace")
                .or_else(|| raw.get("subspace"))
                .unwrap_or(&serde_json::Value::Null);
            let mut theme = Theme::default();
            theme.apply_config(&Rc::new(config));
            let density = Density::from_json(&block["density"].to_string());
            let tones = tones(&block["tones"])?;
            let tokens = Tokens::with_theme(Tokens::with_density(&density), &theme);
            Ok((name, marks(&Tokens::with_tones(tokens, &tones))))
        })
        .collect()
}

fn tones(block: &serde_json::Value) -> Result<ThemeTones, String> {
    let Some(map) = block.as_object() else {
        return Ok(ThemeTones::default());
    };
    map.iter()
        .map(|(name, value)| {
            try_parse_color(value.as_str().unwrap_or_default())
                .map(|color| (name.clone(), color))
                .map_err(|error| format!("tone {name}: {error}"))
        })
        .collect::<Result<BTreeMap<_, _>, _>>()
        .map(ThemeTones)
}
