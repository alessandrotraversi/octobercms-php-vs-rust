# syntax=docker/dockerfile:1.7
# October v4 (PHP edition) for the local benchmark cluster (ADR 0018). Build context: repository root.
# Targets: `fpm` (PHP-FPM + October) and `nginx` (sidecar with the public asset folders).
# THIS IMAGE CONTAINS OCTOBER CMS (licensed): push it only to the local k3d registry (scripts/k8s/build.sh).
ARG PHP_IMAGE
ARG NGINX_IMAGE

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
RUN mkdir -p storage/app storage/cms storage/framework/cache storage/framework/sessions storage/framework/views storage/logs storage/temp \
 && chown -R www-data:www-data storage
USER www-data
EXPOSE 9000

FROM ${NGINX_IMAGE} AS nginx
COPY php/docker/nginx.conf /etc/nginx/conf.d/default.conf
COPY --from=fpm /var/www/html/themes/demo/assets /var/www/html/themes/demo/assets
COPY --from=fpm /var/www/html/modules /var/www/html/modules
COPY --from=fpm /var/www/html/plugins /var/www/html/plugins
EXPOSE 8080
