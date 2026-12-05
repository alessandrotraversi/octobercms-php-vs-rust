//! The October / Larajax AJAX wire protocol (F08, ADR 0010), as the vendored Larajax 3.1.0 client
//! speaks it (`docs/product/parity/ajax.md`):
//!
//! - request: `POST` to the page URL with `X-AJAX-HANDLER: alias::onHandler`, optional
//!   `X-AJAX-PARTIALS: a&b`, `X-AJAX-FLASH: 1`, a CSRF token (`X-XSRF-TOKEN` from the `XSRF-TOKEN`
//!   cookie, or `X-CSRF-TOKEN`), and a form-encoded or JSON body;
//! - response: JSON `{...data, "__ajax": {ok, severity, message, invalid, ops, redirect}}` with the
//!   `X-AJAX-RESPONSE` header; `ops` holds `partial`, `flash` and `redirect` operations; validation
//!   errors are 422, other errors 4xx, fatal errors 5xx.

use std::collections::BTreeMap;

use serde_json::{Map, Value as Json, json};

use crate::theme::path::percent_decode;

/// Larajax client version served by `{% framework %}`.
pub const CLIENT_VERSION: &str = "3.1.0";
/// The files served under `/october-rs/larajax/<version>/`: Larajax's own builds (MIT) and our
/// extras stylesheet. The tags link `framework.js`, `framework-bundle.js` and
/// `framework-extras.css`, the names October v4 prints (OBSERVED in production, F13); the minified
/// builds stay available.
pub const CLIENT_FILES: &[(&str, &str, &[u8])] = &[
    (
        "framework.js",
        "text/javascript; charset=utf-8",
        include_bytes!("../../assets/larajax/3.1.0/framework.js"),
    ),
    (
        "framework-bundle.js",
        "text/javascript; charset=utf-8",
        include_bytes!("../../assets/larajax/3.1.0/framework-bundle.js"),
    ),
    (
        "framework.min.js",
        "text/javascript; charset=utf-8",
        include_bytes!("../../assets/larajax/3.1.0/framework.min.js"),
    ),
    (
        "framework-bundle.min.js",
        "text/javascript; charset=utf-8",
        include_bytes!("../../assets/larajax/3.1.0/framework-bundle.min.js"),
    ),
    (
        "framework-extras.css",
        "text/css; charset=utf-8",
        include_bytes!("../../assets/framework-extras.css"),
    ),
];

/// URL path of a client file.
pub fn client_path(file: &str) -> String {
    format!("/october-rs/larajax/{CLIENT_VERSION}/{file}")
}

/// The handler header, `X-AJAX-HANDLER`.
pub const HANDLER_HEADER: &str = "x-ajax-handler";

/// A handler name October RS will look up: `on` and an upper-case letter, then letters and digits.
pub fn is_valid_handler_name(name: &str) -> bool {
    let mut chars = name.chars();
    chars.next() == Some('o')
        && chars.next() == Some('n')
        && chars.next().is_some_and(|c| c.is_ascii_uppercase())
        && chars.all(|c| c.is_ascii_alphanumeric())
}

/// `alias::onHandler` or `onHandler`, validated before any lookup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HandlerName {
    pub alias: Option<String>,
    pub name: String,
}

impl HandlerName {
    pub fn parse(text: &str) -> Result<HandlerName, String> {
        let (alias, name) = match text.split_once("::") {
            Some((alias, name)) => (Some(alias), name),
            None => (None, text),
        };
        let alias_ok = alias.is_none_or(|a| {
            !a.is_empty() && a.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        });
        if !alias_ok || !is_valid_handler_name(name) {
            return Err(format!(
                "invalid handler name `{}`",
                text.chars().take(100).collect::<String>()
            ));
        }
        Ok(HandlerName {
            alias: alias.map(str::to_owned),
            name: name.to_owned(),
        })
    }

    pub fn display(&self) -> String {
        match &self.alias {
            Some(alias) => format!("{alias}::{}", self.name),
            None => self.name.clone(),
        }
    }
}

/// A parsed AJAX request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AjaxRequest {
    pub handler: String,
    /// Partials named in `data-request-update` (`X-AJAX-PARTIALS`).
    pub partials: Vec<String>,
    pub flash: bool,
    pub fields: BTreeMap<String, String>,
}

impl AjaxRequest {
    /// Reads the headers and body. `header` looks up a header by lower-case name.
    pub fn parse<'h>(
        header: impl Fn(&str) -> Option<&'h str>,
        body: &[u8],
    ) -> Result<AjaxRequest, String> {
        let handler = header(HANDLER_HEADER)
            .ok_or("missing X-AJAX-HANDLER header")?
            .trim()
            .to_owned();
        let partials = header("x-ajax-partials")
            .map(|value| {
                value
                    .split('&')
                    .map(str::trim)
                    .filter(|name| !name.is_empty())
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default();
        let content_type = header("content-type").unwrap_or("application/x-www-form-urlencoded");
        let fields = if content_type.starts_with("application/json") {
            json_fields(body)?
        } else if content_type.starts_with("application/x-www-form-urlencoded") || body.is_empty() {
            form_fields(body)?
        } else {
            return Err(format!("unsupported request body `{content_type}`"));
        };
        Ok(AjaxRequest {
            handler,
            partials,
            flash: header("x-ajax-flash").is_some(),
            fields,
        })
    }
}

/// `a=1&b=x+y` → fields (the last value wins; `name[]` arrays are kept under their raw key).
fn form_fields(body: &[u8]) -> Result<BTreeMap<String, String>, String> {
    let text = std::str::from_utf8(body).map_err(|_| "request body is not UTF-8")?;
    let decode = |part: &str| percent_decode(&part.replace('+', " "));
    Ok(text
        .split('&')
        .filter(|pair| !pair.is_empty())
        .map(|pair| match pair.split_once('=') {
            Some((key, value)) => (decode(key), decode(value)),
            None => (decode(pair), String::new()),
        })
        .collect())
}

fn json_fields(body: &[u8]) -> Result<BTreeMap<String, String>, String> {
    let value: Json =
        serde_json::from_slice(body).map_err(|e| format!("request body is not JSON: {e}"))?;
    let Json::Object(map) = value else {
        return Err("request body must be a JSON object".to_owned());
    };
    Ok(map
        .into_iter()
        .map(|(key, value)| {
            let text = match value {
                Json::String(s) => s,
                Json::Null => String::new(),
                other => other.to_string(),
            };
            (key, text)
        })
        .collect())
}

/// Field errors in the order they were found (`field → messages`).
pub type Invalid = Vec<(String, Vec<String>)>;

/// A Larajax response envelope.
#[derive(Debug, Clone, PartialEq)]
pub struct AjaxResponse {
    pub status: u16,
    pub ok: bool,
    pub severity: &'static str,
    pub message: Option<String>,
    pub invalid: Invalid,
    pub ops: Vec<Json>,
    pub data: Map<String, Json>,
}

impl AjaxResponse {
    pub fn ok() -> AjaxResponse {
        AjaxResponse {
            status: 200,
            ok: true,
            severity: "info",
            message: None,
            invalid: Vec::new(),
            ops: Vec::new(),
            data: Map::new(),
        }
    }

    /// An error the visitor can act on (4xx).
    pub fn error(status: u16, message: impl Into<String>) -> AjaxResponse {
        AjaxResponse {
            status,
            ok: false,
            severity: "error",
            message: Some(message.into()),
            ..AjaxResponse::ok()
        }
    }

    /// A failure on the server side (5xx); the client shows the message.
    pub fn fatal(status: u16, message: impl Into<String>) -> AjaxResponse {
        AjaxResponse {
            severity: "fatal",
            ..AjaxResponse::error(status, message)
        }
    }

    /// Validation errors: 422, the first message and every field's messages. October v4 puts only
    /// the first message in `message` (OBSERVED, fixtures ajax/contact-invalid-all).
    pub fn invalid(invalid: Invalid) -> AjaxResponse {
        let message = invalid
            .iter()
            .flat_map(|(_, messages)| messages.first())
            .next()
            .cloned()
            .unwrap_or_default();
        AjaxResponse {
            invalid,
            ..AjaxResponse::error(422, message)
        }
    }

    /// A partial update. October v4 sends the partial without its trailing newline (OBSERVED,
    /// fixtures ajax/contact-valid).
    pub fn partial(&mut self, name: &str, html: String) {
        let html = html.trim_end();
        self.ops
            .push(json!({ "op": "partial", "name": name, "html": html }));
    }

    pub fn flash(&mut self, level: &str, text: &str) {
        self.ops
            .push(json!({ "op": "flash", "level": level, "text": text }));
    }

    /// The JSON body.
    pub fn to_json(&self) -> String {
        self.to_value().to_string()
    }

    /// The JSON body as a value.
    pub fn to_value(&self) -> Json {
        // No field errors is an empty list, as PHP encodes an empty array (OBSERVED, October v4).
        let invalid = if self.invalid.is_empty() {
            json!([])
        } else {
            Json::Object(
                self.invalid
                    .iter()
                    .map(|(field, messages)| (field.clone(), json!(messages)))
                    .collect::<Map<String, Json>>(),
            )
        };
        let mut body = self.data.clone();
        body.insert(
            "__ajax".to_owned(),
            json!({
                "ok": self.ok,
                "severity": self.severity,
                "message": self.message,
                "invalid": invalid,
                "ops": self.ops,
                "redirect": null,
            }),
        );
        Json::Object(body)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn handler_names() {
        for good in [
            "onSubmit",
            "onX",
            "onSave2",
            "contactForm::onSubmit",
            "a_b::onRun",
        ] {
            assert!(HandlerName::parse(good).is_ok(), "{good}");
        }
        for bad in [
            "onsubmit",
            "on-Submit",
            "__construct",
            "on",
            "Submit",
            "contactForm::",
            "::onSubmit",
            "a-b::onX",
            "onSub mit",
            "onÜber",
        ] {
            assert_eq!(
                HandlerName::parse(bad).err().unwrap_or_default(),
                format!("invalid handler name `{bad}`"),
                "{bad}"
            );
        }
        let parsed = HandlerName::parse("contactForm::onSubmit").unwrap_or_else(|_| unreachable!());
        assert_eq!(
            (parsed.alias.as_deref(), parsed.name.as_str()),
            (Some("contactForm"), "onSubmit")
        );
        assert_eq!(parsed.display(), "contactForm::onSubmit");
    }

    #[test]
    fn parses_form_and_json_requests() {
        let headers = |name: &str| match name {
            "x-ajax-handler" => Some("contactForm::onSubmit"),
            "x-ajax-partials" => Some("contact/result&other"),
            "x-ajax-flash" => Some("1"),
            "content-type" => Some("application/x-www-form-urlencoded; charset=UTF-8"),
            _ => None,
        };
        let request = AjaxRequest::parse(
            headers,
            b"name=Ann+Lee&email=ann%40example.com&message=Hi%21",
        )
        .unwrap();
        assert_eq!(request.partials, vec!["contact/result", "other"]);
        assert!(request.flash);
        assert_eq!(request.fields["name"], "Ann Lee");
        assert_eq!(request.fields["email"], "ann@example.com");
        assert_eq!(request.fields["message"], "Hi!");
        let json_headers = |name: &str| match name {
            "x-ajax-handler" => Some("onSubmit"),
            "content-type" => Some("application/json"),
            _ => None,
        };
        let request = AjaxRequest::parse(json_headers, br#"{"name":"A","n":2,"x":null}"#).unwrap();
        assert_eq!(
            (
                request.fields["name"].as_str(),
                request.fields["n"].as_str(),
                request.fields["x"].as_str()
            ),
            ("A", "2", "")
        );
        assert!(!request.flash && request.partials.is_empty());
        assert!(AjaxRequest::parse(|_| None, b"").is_err());
    }

    #[test]
    fn envelopes() {
        let mut ok = AjaxResponse::ok();
        ok.partial("contact/result", "<p>Thanks</p>".to_owned());
        ok.flash("success", "Thanks, your message was sent.");
        assert_eq!(
            ok.to_json(),
            r#"{"__ajax":{"ok":true,"severity":"info","message":null,"invalid":[],"ops":[{"op":"partial","name":"contact/result","html":"<p>Thanks</p>"},{"op":"flash","level":"success","text":"Thanks, your message was sent."}],"redirect":null}}"#
        );
        let invalid = AjaxResponse::invalid(vec![(
            "message".to_owned(),
            vec!["The message field is required.".to_owned()],
        )]);
        assert_eq!(invalid.status, 422);
        assert_eq!(
            invalid.to_json(),
            r#"{"__ajax":{"ok":false,"severity":"error","message":"The message field is required.","invalid":{"message":["The message field is required."]},"ops":[],"redirect":null}}"#
        );
        let several = AjaxResponse::invalid(vec![
            ("name".to_owned(), vec!["a".to_owned()]),
            ("email".to_owned(), vec!["b".to_owned()]),
            ("message".to_owned(), vec!["c".to_owned()]),
        ]);
        assert_eq!(several.message.as_deref(), Some("a"));
        assert!(
            several
                .to_json()
                .contains(r#""invalid":{"name":["a"],"email":["b"],"message":["c"]}"#)
        );
        assert_eq!(AjaxResponse::fatal(500, "x").severity, "fatal");
    }
}
