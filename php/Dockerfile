# syntax=docker/dockerfile:1.7
# October v4 (PHP edition) for the local benchmark cluster (ADR 0018). Build context: repository root.
# Targets: `fpm` (PHP-FPM + October) and `nginx` (sidecar with the public asset folders), and for the
# Octane comparison (ADR 0023): `octane` (Laravel Octane on Swoole + October) and `nginx-octane`.
# THIS IMAGE CONTAINS OCTOBER CMS (licensed): push it only to the local k3d registry (scripts/k8s/build.sh).
ARG PHP_IMAGE
ARG NGINX_IMAGE
ARG COMPOSER_IMAGE
# Octane and Swoole versions for the `octane` target (ADR 0023).
ARG OCTANE_VERSION=2.20.0
ARG SWOOLE_VERSION=6.1.10

FROM ${COMPOSER_IMAGE} AS composer

FROM ${PHP_IMAGE} AS fpm
RUN apt-get update \
 && apt-get install -y --no-install-recommends libzip-dev libpng-dev libjpeg62-turbo-dev libfreetype6-dev libicu-dev \
 && docker-php-ext-configure gd --with-freetype --with-jpeg \
 && docker-php-ext-install -j"$(nproc)" pdo_mysql gd zip intl bcmath opcache \
 && rm -rf /var/lib/apt/lists/*
COPY php/docker/php.ini /usr/local/etc/php/conf.d/zz-octoberbench.ini
COPY php/docker/fpm.conf /usr/local/etc/php-fpm.d/zz-octoberbench.conf
WORKDIR /var/www/html
# The local install (git-ignored); php/Dockerfile.dockerignore leaves out credentials, data and the
# official demo theme. Its themes/demo and plugins/octoberrs/demo are symlinks: replaced below.
COPY --chown=www-data:www-data php/october/ ./
RUN rm -rf themes/demo plugins/octoberrs/demo themes/october-demo auth.json .env
COPY --chown=www-data:www-data themes/demo/ themes/demo/
COPY --chown=www-data:www-data php/plugins/octoberrs/demo/ plugins/octoberrs/demo/
# October's documented production steps (docs.octobercms.com/4.x/setup/web-server-config.html,
# "Improving Performance"): an optimized class map here; `october:optimize` when the container
# starts, because it caches configuration that comes from the pod's environment and Secrets.
COPY --from=composer /usr/bin/composer /usr/local/bin/composer
RUN composer dump-autoload --optimize --no-dev --no-scripts \
 && mkdir -p storage/app storage/cms storage/framework/cache storage/framework/sessions storage/framework/views storage/logs storage/temp bootstrap/cache \
 && chown -R www-data:www-data storage bootstrap/cache vendor/composer
USER www-data
EXPOSE 9000
CMD ["sh", "-c", "php artisan october:optimize && exec php-fpm"]

FROM ${NGINX_IMAGE} AS nginx
COPY php/docker/nginx.conf /etc/nginx/conf.d/default.conf
COPY --from=fpm /var/www/html/themes/demo/assets /var/www/html/themes/demo/assets
COPY --from=fpm /var/www/html/modules /var/www/html/modules
COPY --from=fpm /var/www/html/plugins /var/www/html/plugins
EXPOSE 8080

# Laravel Octane on Swoole (ADR 0023): the same October install, kept in memory between requests.
# laravel/octane is added inside the image only (php/october is not changed); October's private
# Composer repository needs the install's auth.json, passed as a BuildKit secret so it never lands in
# a layer. Package discovery runs at start, when the pod's configuration is there.
FROM fpm AS octane
ARG OCTANE_VERSION
ARG SWOOLE_VERSION
USER root
RUN apt-get update \
 && apt-get install -y --no-install-recommends $PHPIZE_DEPS libbrotli-dev \
 && printf '\n\n\n\n\n\n' | pecl install "swoole-${SWOOLE_VERSION}" \
 && docker-php-ext-enable swoole \
 && docker-php-ext-install -j"$(nproc)" pcntl \
 && apt-get purge -y --auto-remove $PHPIZE_DEPS \
 && rm -rf /var/lib/apt/lists/* /tmp/pear
COPY php/docker/octane.ini /usr/local/etc/php/conf.d/zz-octane.ini
RUN --mount=type=secret,id=composer_auth,target=/var/www/html/auth.json,required=true \
    COMPOSER_ALLOW_SUPERUSER=1 composer require --no-interaction --no-scripts --update-no-dev "laravel/octane:${OCTANE_VERSION}" \
 && cp vendor/laravel/octane/config/octane.php config/octane.php \
 && composer dump-autoload --optimize --no-dev --no-scripts \
 && composer show laravel/octane | grep -E '^versions' \
 && chown -R www-data:www-data vendor composer.json composer.lock config/octane.php bootstrap/cache
COPY --chmod=755 php/docker/octane-start.sh /usr/local/bin/octane-start
USER www-data
EXPOSE 8000
CMD ["octane-start"]

FROM ${NGINX_IMAGE} AS nginx-octane
COPY php/docker/nginx-octane.conf /etc/nginx/conf.d/default.conf
COPY --from=fpm /var/www/html/themes/demo/assets /var/www/html/themes/demo/assets
COPY --from=fpm /var/www/html/modules /var/www/html/modules
COPY --from=fpm /var/www/html/plugins /var/www/html/plugins
EXPOSE 8080
