# php/ — the PHP edition (reference October CMS v4)

`php/october/` holds a local October CMS v4 install used as the reference system: fixtures are
captured from it and the benchmark compares against it. It is October's licensed software and is
**git-ignored; never commit it** (ADR 0002, ADR 0016). Our own code here is the twin plugin in
`plugins/octoberrs/demo/` (ADR 0013).

## Requirements

- PHP and Composer from mise (ADR 0017): PHP is pinned in the root `mise.toml` (8.4; October v4 needs
  8.2 or higher) and Composer is installed alongside it. Required extensions: PDO + pdo_sqlite, cURL,
  OpenSSL, Mbstring, Zip, GD, SimpleXML — check with `php -m`.
- A project license key: `OCTOBER_LICENSE_KEY` in the repository's `.env`

mise builds PHP from source (plugin `vfox-php`, no prebuilt binaries), so on macOS the build tools
and libraries come first. These are build dependencies, not a PHP install: PHP itself still comes
from mise (ADR 0017). The list is the `vfox-php` README's plus the packages its macOS build script
looks for (`hooks/post_install.lua`: curl, sqlite, krb5, libedit as required; libiconv, gettext when
present):

```bash
# macOS, once
xcode-select --install
brew install autoconf bison re2c pkg-config \
    libxml2 openssl@3 icu4c zlib libzip oniguruma \
    freetype jpeg libpng webp gmp libsodium readline bzip2 \
    curl sqlite krb5 libedit libiconv gettext

# from the repository root
mise trust
PHP_EXTRA_CONFIGURE_OPTIONS="--with-zip" mise install
mise exec -- php -v && mise exec -- composer -V
```

`--with-zip` is needed on macOS: the plugin adds it on Linux but not on macOS, and October needs the
zip extension. If PHP was already built without it:
`PHP_EXTRA_CONFIGURE_OPTIONS="--with-zip" mise install php@8.4.28 --force`.

- `Failed to run buildconf`: the build tools are missing (`./buildconf` needs autoconf).
- `Failed to configure PHP`: a library is missing; the line starting with `configure: error:` in
  `MISE_VERBOSE=1 mise install php 2>&1 | grep -B2 -A2 "configure: error"` names it.
- `No versions found for php` / 404 for `php-8.4`: the version list from php.net did not load; the
  exact version pinned in `mise.toml` (8.4.28) avoids the lookup. Try again.

Do not install PHP with Homebrew.

Source: https://docs.octobercms.com/4.x/setup/installation.html

## Install

One command does every step below and stops only for the license key:

```bash
./scripts/install-v4.sh
```

Or by hand, from the repository root:

```bash
cd php
mise exec -- composer create-project october/october october
cd october
mise exec -- php artisan october:install      # paste OCTOBER_LICENSE_KEY when asked; choose SQLite
mise exec -- php artisan october:migrate
```

Then make sure `OCTOBER_V4_PATH` in `.env` is the absolute path of `php/october`.

## Link the shared theme and the twin plugin

The October install brings its own demo theme in `php/october/themes/demo`. Keep it under another
name (it is October's licensed theme: private testing only, never committed) and link ours as `demo`,
so theme asset URLs (`/themes/demo/...`) are the same in both editions:

```bash
# from the repository root
mv php/october/themes/demo php/october/themes/october-demo
ln -s ../../../themes/demo php/october/themes/demo
mkdir -p php/october/plugins/octoberrs
ln -s ../../../plugins/octoberrs/demo php/october/plugins/octoberrs/demo
```

Activate `demo` as the front-end theme (backend → Settings → Front-end theme, or the theme command
listed by `php artisan list theme`). If October does not follow symlinked themes, copy instead and
record that here.

Data: October keeps its own database (SQLite inside `php/october/storage/`). The twin plugin's
migration creates `demo_posts` and `demo_messages` there, and `php artisan octoberrs:demo-seed` loads
the same seed October RS uses (`shared/seed/demo-posts.json`), so both editions show the same rows
(F06 spec, decision 1). `./scripts/install-v4.sh` does the link, migration and seed.

## Compare and capture

```bash
./scripts/init.sh && ./scripts/v4.sh start           # October RS on 8080, October v4 on 8081
mise exec -- python3 scripts/check-v4.py              # F06 contract checks, side by side
mise exec -- python3 scripts/capture-v4.py --all      # rewrite tests/fixtures/*/expected
(cd php/october && mise exec -- php artisan octoberrs:demo-seed)   # the checks store messages
```

Normalizations and stripped values: `docs/qa/test-plan.md`.

## Run

```bash
./scripts/v4.sh start      # http://127.0.0.1:8081 (OCTOBER_V4_PORT)
./scripts/v4.sh status
./scripts/v4.sh stop
```

`php artisan serve` is for captures only. The benchmark runs October v4 behind nginx + PHP-FPM with
OPcache, configured as described in ADR 0014.
