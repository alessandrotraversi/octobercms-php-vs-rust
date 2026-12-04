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

/// List every page, its URL pattern and parameters, then conflicts and routing errors.
#[command("routes")]
pub async fn routes(console: &mut Console) -> laravel::Result<u8> {
    let theme = std::env::current_dir()
        .map_err(|error| error.to_string())
        .and_then(|dir| {
            let config = crate::config::Config::load(&dir).map_err(|error| error.to_string())?;
            crate::theme::Theme::open(&dir.join(&config.theme_path))
                .map_err(|error| error.to_string())
        });
    match theme {
        Ok(theme) => {
            let router = crate::routing::Router::new(std::sync::Arc::new(theme));
            console.line(crate::routing::describe(&router.table()).trim_end());
            Ok(0)
        }
        Err(error) => {
            console.error(error);
            Ok(1)
        }
    }
}

/// List what in a theme will not run on October RS (read-only). Exit code 0: nothing unsupported;
/// 2: something unsupported (or rewritten, with `--strict`); 1: the check could not run.
#[command("compat:check")]
pub async fn compat_check(
    /// The theme folder, such as themes/demo.
    theme: String,
    /// Output format: text or json.
    #[arg(long, default_value = "text")]
    format: String,
    /// Also fail (exit code 2) when constructs had to be rewritten.
    #[arg(long)]
    strict: bool,
    console: &mut Console,
) -> laravel::Result<u8> {
    if format != "text" && format != "json" {
        console.error(format!("unknown format `{format}` (use text or json)"));
        return Ok(1);
    }
    let registry = crate::component::Registry::builtin();
    match crate::compat::check(std::path::Path::new(&theme), &registry) {
        Ok(report) => {
            let output = if format == "json" {
                report.to_json()
            } else {
                report.to_text()
            };
            console.line(output.trim_end());
            Ok(report.exit_code(strict))
        }
        Err(error) => {
            console.error(error);
            Ok(1)
        }
    }
}
