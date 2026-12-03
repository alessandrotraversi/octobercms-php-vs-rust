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

/// Print the MiniJinja translation of a template's markup section, then the translator's
/// diagnostics (`file:line:column: status construct: reason`).
#[command("template:translate")]
pub async fn template_translate(
    /// Path to a template file inside a theme's layouts/, pages/, partials/ or content/ folder.
    file: String,
    console: &mut Console,
) -> laravel::Result<u8> {
    match crate::template::translate_file(std::path::Path::new(&file)) {
        Ok((relative, translation)) => {
            console.line(translation.source.trim_end_matches('\n'));
            console.line(format!(
                "--- diagnostics ({}) ---",
                translation.diagnostics.len()
            ));
            for d in &translation.diagnostics {
                console.line(format!(
                    "{relative}:{}:{}: {} {}: {}",
                    d.line,
                    d.column,
                    d.status.as_str(),
                    d.construct,
                    d.reason
                ));
            }
            Ok(0)
        }
        Err(error) => {
            console.error(error.to_string());
            Ok(1)
        }
    }
}
