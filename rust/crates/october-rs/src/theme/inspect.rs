//! `october-rs theme:inspect <file>`: the parsed view of one template, as JSON (F02).

use std::path::{Path, PathBuf};

use serde_json::json;

use super::{Kind, ThemeError, read_template};

/// Finds the nearest `layouts/`, `pages/`, `partials/` or `content/` ancestor of `file` and returns
/// `(kind, canonical path, path relative to the theme folder)`.
pub fn locate(file: &Path) -> Result<(Kind, PathBuf, String), ThemeError> {
    let canonical = file.canonicalize().map_err(|error| ThemeError::Io {
        file: file.display().to_string(),
        message: error.to_string(),
    })?;
    for ancestor in canonical.ancestors().skip(1) {
        let Some(folder) = ancestor.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        if let Some(kind) = Kind::ALL.into_iter().find(|kind| kind.folder() == folder)
            && let Ok(relative) = canonical.strip_prefix(ancestor)
        {
            let name = relative.to_string_lossy().replace('\\', "/");
            return Ok((kind, canonical.clone(), format!("{folder}/{name}")));
        }
    }
    Err(ThemeError::Io {
        file: file.display().to_string(),
        message: "not inside a theme's layouts/, pages/, partials/ or content/ folder".to_owned(),
    })
}

/// The JSON document printed by `theme:inspect`.
pub fn inspect(file: &Path) -> Result<serde_json::Value, ThemeError> {
    let (kind, path, relative_path) = locate(file)?;
    let name = relative_path
        .split_once('/')
        .map_or(relative_path.as_str(), |(_, name)| name)
        .to_owned();
    let template = read_template(&path, kind, &relative_path, &name)?;
    let sections = &template.sections;
    Ok(json!({
        "kind": template.kind,
        "path": template.relative_path,
        "name": template.name,
        "settings": sections.settings.root,
        "components": sections.settings.sections,
        "code": sections.code,
        "markup": {
            "first_line": sections.markup_first_line,
            "lines": sections.markup.lines().count(),
        },
    }))
}
