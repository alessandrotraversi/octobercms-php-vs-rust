//! Console commands added by October RS.

use laravel::console::{Console, command};

/// Print the parsed sections of a theme template (settings with line numbers, components, code
/// section, markup position) as JSON.
#[command("theme:inspect")]
pub async fn theme_inspect(
    /// Path to a template file inside a theme's layouts/, pages/, partials/ or content/ folder.
    file: String,
    console: &mut Console,
) -> laravel::Result<u8> {
    match crate::theme::inspect::inspect(std::path::Path::new(&file)) {
        Ok(document) => {
            console.line(serde_json::to_string_pretty(&document).unwrap_or_default());
            Ok(0)
        }
        Err(error) => {
            console.error(error.to_string());
            Ok(1)
        }
    }
}
