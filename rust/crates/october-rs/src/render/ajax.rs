//! AJAX requests (F08, ADR 0010): resolve `alias::onHandler`, run it, render the partials the
//! request asked for, answer with a Larajax envelope.

use std::collections::BTreeMap;
use std::sync::Arc;

use minijinja::value::{Serde, Value};

use super::{ComponentObject, Engine, RenderError, RenderState, located, with_htm};
use crate::ajax::{AjaxRequest, AjaxResponse, HandlerName};
use crate::component::{HandlerContext, HandlerResult, Instance, MessageStore};
use crate::theme::Kind;

/// What production shows instead of internals.
pub const GENERIC_ERROR: &str = "Something went wrong. Please try again.";

impl Engine {
    fn public(&self, message: String) -> String {
        if self.shared.settings.debug {
            message
        } else {
            GENERIC_ERROR.to_owned()
        }
    }

    /// Answers an AJAX request for the page at `path`.
    pub async fn ajax(
        &self,
        path: &str,
        request: &AjaxRequest,
        messages: &dyn MessageStore,
    ) -> AjaxResponse {
        // The name is checked before anything is looked up.
        let handler = match HandlerName::parse(&request.handler) {
            Ok(handler) => handler,
            Err(message) => return AjaxResponse::error(400, self.public(message)),
        };
        let (_, found) = self.shared.router.find(path);
        let Some(found) = found else {
            return AjaxResponse::error(404, self.public(format!("page {path} not found")));
        };
        let prepared = match self.prepare(found) {
            Ok(prepared) => prepared,
            Err(error) => return self.fatal(&error),
        };
        let page_file = &prepared.page.relative_path;
        let has = |instance: &&Instance<'_>| {
            instance
                .component
                .handlers()
                .contains(&handler.name.as_str())
        };
        let instance = match &handler.alias {
            Some(alias) => prepared
                .instances
                .iter()
                .filter(|i| &i.declaration.alias == alias)
                .find(has),
            // A bare handler: page components first, then layout components.
            None => prepared
                .instances
                .iter()
                .filter(|i| &i.declaration.file == page_file)
                .find(has)
                .or_else(|| {
                    prepared
                        .instances
                        .iter()
                        .filter(|i| &i.declaration.file != page_file)
                        .find(has)
                }),
        };
        let Some(instance) = instance else {
            // Status and wording as October v4 (OBSERVED, fixtures ajax/unknown-handler).
            return AjaxResponse::error(
                400,
                self.public(format!(
                    "AJAX handler '{}' was not found.",
                    handler.display()
                )),
            );
        };
        let ctx = HandlerContext {
            alias: &instance.declaration.alias,
            properties: &instance.properties,
            fields: &request.fields,
            messages,
        };
        match instance.component.handle(&handler.name, ctx).await {
            HandlerResult::Invalid(invalid) => AjaxResponse::invalid(invalid),
            HandlerResult::Failed { message, detail } => {
                tracing::error!(target: "october_rs::ajax", handler = %handler.display(), "{detail}");
                let message = if message.is_empty() {
                    GENERIC_ERROR.to_owned()
                } else {
                    message
                };
                AjaxResponse::fatal(500, message)
            }
            HandlerResult::Done { vars, flash } => {
                let mut response = AjaxResponse::ok();
                for name in &request.partials {
                    match self.render_partial(&prepared, name, &vars) {
                        Ok(html) => response.partial(name, html),
                        Err(error) => return self.fatal(&error),
                    }
                }
                for (level, text) in flash {
                    response.flash(&level, &text);
                }
                response
            }
        }
    }

    fn fatal(&self, error: &RenderError) -> AjaxResponse {
        tracing::error!(target: "october_rs::ajax", "{}", error.message);
        AjaxResponse::fatal(500, self.public(error.message.clone()))
    }

    /// Renders `partials/<name>.htm` with the page's `this`, its components and the handler's
    /// variables.
    fn render_partial(
        &self,
        prepared: &super::Prepared<'_>,
        name: &str,
        vars: &serde_json::Map<String, serde_json::Value>,
    ) -> Result<String, RenderError> {
        let file = with_htm(name);
        if self.shared.theme.get(Kind::Partial, &file).is_err() {
            return Err(located(
                format!(
                    "partial \"{name}\" not found in themes/{}/partials (from data-request-update)",
                    self.shared.theme.name()
                ),
                &prepared.page.relative_path,
                None,
            ));
        }
        let components: BTreeMap<String, Arc<ComponentObject>> = prepared
            .instances
            .iter()
            .map(|instance| {
                let object = ComponentObject {
                    alias: instance.declaration.alias.clone(),
                    name: instance.component.name().to_owned(),
                    properties: instance.properties.clone(),
                    vars: serde_json::Map::new(),
                };
                (object.alias.clone(), Arc::new(object))
            })
            .collect();
        let state = Arc::new(RenderState {
            params: prepared.found.params.clone(),
            components,
            ..RenderState::default()
        });
        let mut ctx = vec![
            (
                "this".to_owned(),
                self.this(
                    &prepared.page,
                    prepared.layout.as_deref(),
                    &prepared.found.params,
                ),
            ),
            ("__render".to_owned(), Value::from_dyn_object(state)),
        ];
        ctx.extend(
            vars.iter()
                .filter(|(key, _)| key.as_str() != "this" && !key.starts_with("__"))
                .map(|(key, value)| (key.clone(), Value::from(Serde(value)))),
        );
        self.generation()
            .render(&format!("partials/{file}"), &Value::from_pairs(ctx))
    }
}
