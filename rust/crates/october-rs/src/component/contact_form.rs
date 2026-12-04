//! `contactForm`: renders the form; `onSubmit` validates, stores one `demo_messages` row and answers
//! with the `contact/result` partial and a flash message (F08).

use std::collections::BTreeMap;

use serde_json::{Map, Value as Json};

use super::{
    BoxFuture, Component, HandlerContext, HandlerResult, Message, Outcome, PropertySpec, RunContext,
};

pub struct ContactForm;

pub const SENT: &str = "Thanks, your message was sent.";
pub const NOT_SENT: &str = "Your message could not be sent. Please try again.";

/// Laravel's `email` rule, simplified: one `@`, a local part, a domain, no spaces. A domain without
/// a dot (`a@b`) is valid, as on October v4 (OBSERVED, fixtures ajax/contact-invalid-all).
fn looks_like_email(value: &str) -> bool {
    let Some((local, domain)) = value.split_once('@') else {
        return false;
    };
    !local.is_empty()
        && !domain.contains('@')
        && !domain.is_empty()
        && !domain.starts_with('.')
        && !domain.ends_with('.')
        && !value.chars().any(char::is_whitespace)
}

/// Laravel's `required|max:n` (+ `email`) messages, in field order.
pub fn validate(fields: &BTreeMap<String, String>) -> (Vec<(String, Vec<String>)>, [String; 3]) {
    let get = |name: &str| fields.get(name).map_or("", |v| v.trim()).to_owned();
    let values = [get("name"), get("email"), get("message")];
    let mut invalid = Vec::new();
    for (field, value, max) in [
        ("name", &values[0], 100),
        ("email", &values[1], 254),
        ("message", &values[2], 2000),
    ] {
        let mut messages = Vec::new();
        if value.is_empty() {
            messages.push(format!("The {field} field is required."));
        } else {
            if value.chars().count() > max {
                messages.push(format!(
                    "The {field} field must not be greater than {max} characters."
                ));
            }
            if field == "email" && !looks_like_email(value) {
                messages.push("The email field must be a valid email address.".to_owned());
            }
        }
        if !messages.is_empty() {
            invalid.push((field.to_owned(), messages));
        }
    }
    (invalid, values)
}

impl Component for ContactForm {
    fn name(&self) -> &'static str {
        "contactForm"
    }

    fn properties(&self) -> &'static [PropertySpec] {
        &[]
    }

    fn default_markup(&self) -> &'static str {
        include_str!("../../../../../shared/component-markup/contactForm/default.htm")
    }

    fn handlers(&self) -> &'static [&'static str] {
        &["onSubmit"]
    }

    fn run<'a>(&'a self, _ctx: RunContext<'a>) -> BoxFuture<'a, Result<Outcome, String>> {
        Box::pin(std::future::ready(Ok(Outcome::Vars(Map::new()))))
    }

    fn handle<'a>(
        &'a self,
        handler: &'a str,
        ctx: HandlerContext<'a>,
    ) -> BoxFuture<'a, HandlerResult> {
        Box::pin(async move {
            if handler != "onSubmit" {
                return HandlerResult::Failed {
                    message: String::new(),
                    detail: format!("contactForm has no handler {handler}"),
                };
            }
            let (invalid, [name, email, message]) = validate(ctx.fields);
            if !invalid.is_empty() {
                return HandlerResult::Invalid(invalid);
            }
            let stored = ctx
                .messages
                .insert(Message {
                    name: name.clone(),
                    email,
                    message,
                })
                .await;
            match stored {
                Ok(()) => {
                    let mut vars = Map::new();
                    vars.insert("name".to_owned(), Json::String(name));
                    HandlerResult::Done {
                        vars,
                        flash: vec![("success".to_owned(), SENT.to_owned())],
                    }
                }
                Err(detail) => HandlerResult::Failed {
                    message: NOT_SENT.to_owned(),
                    detail,
                },
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fields(name: &str, email: &str, message: &str) -> BTreeMap<String, String> {
        [("name", name), ("email", email), ("message", message)]
            .into_iter()
            .map(|(k, v)| (k.to_owned(), v.to_owned()))
            .collect()
    }

    #[test]
    fn laravel_validation_messages() {
        assert!(
            validate(&fields("Ann", "ann@example.com", "Hi"))
                .0
                .is_empty()
        );
        assert_eq!(
            validate(&fields("Ann", "ann@example.com", "   ")).0,
            vec![(
                "message".to_owned(),
                vec!["The message field is required.".to_owned()]
            )]
        );
        let long = "x".repeat(101);
        let (invalid, _) = validate(&fields(&long, "nope", ""));
        assert_eq!(
            invalid,
            vec![
                (
                    "name".to_owned(),
                    vec!["The name field must not be greater than 100 characters.".to_owned()]
                ),
                (
                    "email".to_owned(),
                    vec!["The email field must be a valid email address.".to_owned()]
                ),
                (
                    "message".to_owned(),
                    vec!["The message field is required.".to_owned()]
                ),
            ]
        );
        for bad in ["a b@c.d", "@c.d", "a@.c", "a@c.", "a@b@c.d", "a@"] {
            assert!(!looks_like_email(bad), "{bad}");
        }
        assert!(
            looks_like_email("a@b"),
            "a dotless domain passes, as on October v4"
        );
        assert_eq!(
            validate(&fields("A", "a@b.co", &"m".repeat(2001))).0[0].1[0],
            "The message field must not be greater than 2000 characters."
        );
    }
}
