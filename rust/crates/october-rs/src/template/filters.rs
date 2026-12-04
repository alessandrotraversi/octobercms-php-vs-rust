//! The filters a theme may use on October RS: MiniJinja's built-ins that behave as in Twig, the Twig
//! filters added by [`super::twig`], and October's (`page`, `theme`, `media`, `app`, `md`, added by
//! the render engine). The translator reports any other filter (`compat:check` lists it), and a test
//! renders every name here to prove the environment has it.

pub const KNOWN: &[&str] = &[
    // MiniJinja built-ins with Twig's meaning.
    "abs",
    "batch",
    "capitalize",
    "default",
    "e",
    "escape",
    "first",
    "format",
    "join",
    "last",
    "length",
    "lower",
    "round",
    "sort",
    "split",
    "title",
    "trim",
    "upper",
    // MiniJinja built-ins Twig themes rarely use but that work.
    "attr",
    "bool",
    "count",
    "d",
    "dictsort",
    "float",
    "groupby",
    "indent",
    "int",
    "items",
    "lines",
    "list",
    "max",
    "min",
    "reverse",
    "safe",
    "string",
    "sum",
    "unique",
    // Twig filters provided by October RS (`template::twig`).
    "date",
    "json_encode",
    "keys",
    "merge",
    "nl2br",
    "number_format",
    "raw",
    "replace",
    "slice",
    "striptags",
    "url_encode",
    // October filters (`render`).
    "app",
    "md",
    "md_safe",
    "media",
    "page",
    "theme",
];

pub fn is_known(name: &str) -> bool {
    KNOWN.contains(&name)
}
