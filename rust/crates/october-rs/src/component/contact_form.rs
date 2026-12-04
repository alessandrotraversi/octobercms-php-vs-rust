//! `contactForm`: renders the form; its `onSubmit` handler arrives with the AJAX framework (F08).

use serde_json::Map;

use super::{BoxFuture, Component, Outcome, PropertySpec, RunContext};

pub struct ContactForm;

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
}
