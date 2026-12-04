# Parity: page routing

Source: https://docs.octobercms.com/4.x/cms/themes/pages.html (URL syntax) and
https://docs.octobercms.com/4.x/markup/filter/page.html (`|page`). No October source code (ADR 0002).
Fixtures `tests/fixtures/routing/<case>/` are captured in F06; until then the cases are checked by
`rust/crates/october-rs/src/routing/` unit tests and `october-rs-cli/tests/routing.rs`.

### PAR-ROUTING-01 — static URL, case-insensitive
Source: docs ("The page URL is case-insensitive by default")
Input: `url = "/blog"` · Request: `GET /BLOG` · Expected: the page.

### PAR-ROUTING-02 — required parameter
Source: docs · Input: `url = "/blog/post/:post_id"` · Request: `GET /blog/post/something`
Expected: the page, `post_id` = `something`; `GET /blog/post` does not match.

### PAR-ROUTING-03 — optional parameter
Source: docs · Input: `url = "/blog/post/:post_id?"` · Request: `GET /blog/post`
Expected: the page, `post_id` empty.

### PAR-ROUTING-04 — optional parameter with default
Source: docs · Input: `url = "/blog/category/:category_id?10"` · Request: `GET /blog/category`
Expected: `category_id` = `10`. Defaults cannot contain `*`, `|` or `?`.

### PAR-ROUTING-05 — optional in the middle is required
Source: docs · Input: `url = "/blog/:post_id?/comments"` · Expected: `GET /blog/comments` does
not match; `GET /blog/7/comments` does.

### PAR-ROUTING-06 — regular-expression constraint
Source: docs · Input: `url = "/blog/:post_id|^[0-9]+$/comments"` · Expected: `/blog/10/comments`
matches, `/blog/ten/comments` does not. Optional with constraint: `/blog/:post_name?|^[a-z0-9\-]+$`.
Expressions cannot contain `/`.

### PAR-ROUTING-07 — wildcard
Source: docs · Input: `url = "/color/:color/make/:make*/edit"` · Request:
`GET /color/brown/make/volkswagen/beetle/retro/edit` · Expected: `make` = `volkswagen/beetle/retro`.
One wildcard per URL; no constraint on a wildcard; no optional parameter after it. Optional
wildcard: `/blog/:slug?*`.

### PAR-ROUTING-08 — 404 page
Source: docs ("a page with the URL `/404`") · Expected: an unmatched request renders that page;
status 404. OBSERVED (October v4.4.15): `tests/fixtures/routing/not-found/`,
`tests/fixtures/components/blog-post-missing/`.

### PAR-ROUTING-09 — `|page`
Source: docs · Input: `{{ 'post'|page({ post_id: 10 }) }}` with `url = "/blog/post/:post_id"`
Expected: the URL with `10`; parameters of the current page are reused unless `false` is passed;
the docs examples are absolute URLs (F05 prefixes `APP_URL`). OBSERVED (October v4.4.15,
`tests/fixtures/rendering/home/`, `components/blog-list*/`): the home page is the bare origin with no
trailing slash; a current parameter that came from its default (`/blog` for `/blog/:page?1`) is not
carried over, a value from the URL is (`/blog/2`). Missing required parameter: not
documented; October RS reports an error naming the page and the parameter (UNVERIFIED).

### PAR-ROUTING-10 — precedence and trailing slashes
Source: UNVERIFIED (not documented). October RS: static before parameters, see ADR 0007 amendment;
trailing and repeated slashes are ignored. Trailing slash OBSERVED (October v4.4.15):
`/about/` renders `/about` with 200 (`tests/fixtures/routing/trailing-slash/`). Precedence still UNVERIFIED.
