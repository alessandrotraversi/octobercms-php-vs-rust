//! `october-rs compat:check` (F09, ADR 0012): what in a theme will not run on October RS, found by
//! the same code the server uses — the theme loader, the translator, the component registry and the
//! router. Read-only: nothing is rendered, executed or written.

use std::path::Path;
use std::sync::Arc;

use serde::Serialize;

use crate::component::{self, Registry};
use crate::routing::Router;
use crate::template::{self, Status};
use crate::theme::{Kind, TemplateFile, Theme, ThemeError};

/// Components that ship with October itself (not plugins), and the part of October they belong to.
const CORE_COMPONENTS: &[(&str, &str)] = &[
    ("section", "Tailor module (content entries)"),
    ("collection", "Tailor module (content entries)"),
    ("global", "Tailor module (content entries)"),
    ("resources", "CMS module (page assets and variables)"),
    ("viewBag", "CMS module"),
    ("sitePicker", "CMS module (multisite)"),
];

/// One finding, in the schema shared with `tests/fixtures/compat/*/expected-report.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Finding {
    pub file: String,
    pub line: usize,
    pub construct: String,
    pub status: Status,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Report {
    pub theme: String,
    pub files: usize,
    pub findings: Vec<Finding>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Summary {
    pub unsupported: usize,
    pub rewritten: usize,
    pub supported: usize,
    pub files: usize,
}

fn finding(file: &str, line: usize, construct: &str, status: Status, reason: String) -> Finding {
    Finding {
        file: file.to_owned(),
        line,
        construct: construct.to_owned(),
        status,
        reason,
    }
}

fn status_rank(status: Status) -> u8 {
    match status {
        Status::Unsupported => 0,
        Status::SupportedWithRewrite => 1,
        Status::Supported => 2,
    }
}

/// A theme error as a finding, in words for a theme author.
fn file_error(error: &ThemeError) -> Finding {
    let after = "October RS cannot read this file, so nothing that uses it will render.";
    match error {
        ThemeError::Syntax {
            file,
            line,
            message,
        } => finding(
            file,
            *line,
            "settings",
            Status::Unsupported,
            format!("{message}. {after}"),
        ),
        ThemeError::NotUtf8 { file, byte } => finding(
            file,
            1,
            "encoding",
            Status::Unsupported,
            format!("not valid UTF-8 at byte {byte}. Save the file as UTF-8. {after}"),
        ),
        ThemeError::TooLarge { file, .. } => finding(
            file,
            1,
            "file-size",
            Status::Unsupported,
            format!("{error}. Split the file into partials. {after}"),
        ),
        other => finding(
            "",
            0,
            "file",
            Status::Unsupported,
            format!("{other}. {after}"),
        ),
    }
}

fn template_findings(file: &TemplateFile, registry: &Registry, out: &mut Vec<Finding>) {
    let path = &file.relative_path;
    if file.kind == Kind::Content {
        let format = if path.ends_with(".md") {
            "converted from Markdown"
        } else if path.ends_with(".txt") {
            "escaped as plain text"
        } else {
            "included as HTML"
        };
        out.push(finding(
            path,
            1,
            "content",
            Status::Supported,
            format!("content file, {format}"),
        ));
        return;
    }
    if let Some(code) = &file.sections.code {
        let functions = if code.functions.is_empty() {
            "no functions".to_owned()
        } else {
            code.functions
                .iter()
                .map(|f| format!("{f}()"))
                .collect::<Vec<_>>()
                .join(", ")
        };
        out.push(finding(
            path,
            code.start_line,
            "php-code",
            Status::Unsupported,
            format!(
                "PHP code section ({functions}). PHP does not run on October RS: the markup still renders, \
                 but what this code does will not happen. Move it into a component or into the page's settings."
            ),
        ));
    }
    let translation = template::translate(&file.sections.markup, file.sections.markup_first_line);
    for diagnostic in translation.diagnostics {
        out.push(finding(
            path,
            diagnostic.line,
            &diagnostic.construct,
            diagnostic.status,
            diagnostic.reason,
        ));
    }
    if matches!(file.kind, Kind::Page | Kind::Layout) {
        for declaration in component::declarations(file) {
            match component::instantiate(registry, &declaration, &Vec::new()) {
                Ok(_) => out.push(finding(
                    path,
                    declaration.line,
                    "component",
                    Status::Supported,
                    if declaration.alias == declaration.name {
                        format!("component `{}` is available", declaration.name)
                    } else {
                        format!(
                            "component `{}` (alias `{}`) is available",
                            declaration.name, declaration.alias
                        )
                    },
                )),
                Err(error) => {
                    let unknown = registry.get(&declaration.name).is_none();
                    let core = CORE_COMPONENTS
                        .iter()
                        .find(|(name, _)| *name == declaration.name);
                    let reason = if let Some((_, module)) = core {
                        format!(
                            "`{}` is a component of October's {module}, which October RS does not implement yet; \
                             the page fails where it uses this component.",
                            declaration.name
                        )
                    } else if unknown {
                        format!(
                            "{}. Components from October plugins do not run on October RS yet; \
                             the page fails where it uses this component.",
                            error.message
                        )
                    } else {
                        format!(
                            "{}. The page fails to load until the value is fixed.",
                            error.message
                        )
                    };
                    out.push(finding(
                        &error.file,
                        error.line,
                        "component",
                        Status::Unsupported,
                        reason,
                    ));
                }
            }
        }
    }
}

/// Checks the theme at `path`. `Err` means the check could not run (exit code 1).
pub fn check(path: &Path, registry: &Registry) -> Result<Report, String> {
    if !path.is_dir() {
        return Err(format!("theme folder not found: {}", path.display()));
    }
    let theme = Arc::new(Theme::open(path).map_err(|e| e.to_string())?);
    let (files, errors) = theme.scan().map_err(|e| e.to_string())?;
    let mut findings: Vec<Finding> = errors.iter().map(file_error).collect();
    for file in &files {
        template_findings(file, registry, &mut findings);
    }
    let table = Router::new(Arc::clone(&theme)).table();
    for route in &table.routes {
        if !table.conflicts.iter().any(|c| c.other_file == route.file) {
            out_route(
                &mut findings,
                &route.file,
                route.line,
                &route.pattern.source,
            );
        }
    }
    for conflict in &table.conflicts {
        findings.push(finding(
            &conflict.other_file,
            conflict.other_line,
            "route-conflict",
            Status::Unsupported,
            format!(
                "`{}` matches the same addresses as `{}` in {}:{}; October RS always uses {}. \
                 Give one of the pages a different URL.",
                conflict.other_url, conflict.url, conflict.file, conflict.line, conflict.file
            ),
        ));
    }
    for error in table.errors.iter().filter(|e| e.line > 0) {
        findings.push(finding(
            &error.file,
            error.line,
            "url",
            Status::Unsupported,
            format!("{}. The page cannot be reached.", error.message),
        ));
    }
    findings.sort_by(|a, b| {
        status_rank(a.status)
            .cmp(&status_rank(b.status))
            .then_with(|| a.file.cmp(&b.file))
            .then_with(|| a.line.cmp(&b.line))
            .then_with(|| a.construct.cmp(&b.construct))
    });
    findings.dedup();
    Ok(Report {
        theme: path.display().to_string(),
        files: files.len() + errors.len(),
        findings,
    })
}

fn out_route(findings: &mut Vec<Finding>, file: &str, line: usize, url: &str) {
    findings.push(finding(
        file,
        line,
        "page",
        Status::Supported,
        format!("routed at `{url}`"),
    ));
}

impl Report {
    pub fn summary(&self) -> Summary {
        let count = |status| self.findings.iter().filter(|f| f.status == status).count();
        Summary {
            unsupported: count(Status::Unsupported),
            rewritten: count(Status::SupportedWithRewrite),
            supported: count(Status::Supported),
            files: self.files,
        }
    }

    /// 0: nothing unsupported; 2: something unsupported (or rewritten, with `strict`).
    pub fn exit_code(&self, strict: bool) -> u8 {
        let summary = self.summary();
        if summary.unsupported > 0 || (strict && summary.rewritten > 0) {
            2
        } else {
            0
        }
    }

    pub fn summary_line(&self) -> String {
        let s = self.summary();
        format!(
            "{} unsupported, {} rewritten, {} supported in {} file{}",
            s.unsupported,
            s.rewritten,
            s.supported,
            s.files,
            if s.files == 1 { "" } else { "s" }
        )
    }

    /// Grouped by status, then file.
    pub fn to_text(&self) -> String {
        let plural = if self.files == 1 { "" } else { "s" };
        let mut out = format!(
            "compat:check {} ({} file{plural})\n",
            self.theme, self.files
        );
        for (status, title) in [
            (
                Status::Unsupported,
                "Unsupported: will not run on October RS",
            ),
            (Status::SupportedWithRewrite, "Rewritten automatically"),
            (Status::Supported, "Supported"),
        ] {
            let group: Vec<&Finding> = self
                .findings
                .iter()
                .filter(|f| f.status == status)
                .collect();
            if group.is_empty() {
                continue;
            }
            out.push_str(&format!("\n{title} ({})\n", group.len()));
            let mut current = None;
            for f in group {
                if current != Some(&f.file) {
                    out.push_str(&format!(
                        "  {}\n",
                        if f.file.is_empty() {
                            "(theme)"
                        } else {
                            &f.file
                        }
                    ));
                    current = Some(&f.file);
                }
                out.push_str(&format!(
                    "    line {:<4} {}: {}\n",
                    f.line, f.construct, f.reason
                ));
            }
        }
        out.push('\n');
        out.push_str(&self.summary_line());
        out.push('\n');
        out
    }

    pub fn to_json(&self) -> String {
        let value = serde_json::json!({
            "theme": self.theme,
            "files": self.files,
            "summary": self.summary(),
            "findings": self.findings,
        });
        serde_json::to_string_pretty(&value).unwrap_or_default()
    }
}
