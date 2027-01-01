# syntax=docker/dockerfile:1
# The site and the engine in one small image. Caddy is not in here: it runs on the host (see Caddyfile).

FROM node:24-slim AS web
WORKDIR /web
COPY web/package.json web/package-lock.json ./
RUN npm ci --no-audit --no-fund
COPY web .
RUN npm run build

FROM rust:1-slim-trixie AS engine
WORKDIR /engine
# The libraries first, with nothing of ours: they are built again only when they change.
COPY engine/Cargo.toml engine/Cargo.lock ./
RUN mkdir src && echo 'fn main() {}' > src/main.rs && cargo build --release --locked && rm -r src
COPY engine/src src
RUN touch src/main.rs && cargo build --release --locked

FROM debian:trixie-slim
# Whom to trust on the web. The image to build with has the list already.
COPY --from=engine /etc/ssl/certs/ca-certificates.crt /etc/ssl/certs/
RUN useradd --uid 10001 --no-create-home --shell /usr/sbin/nologin search \
	&& mkdir /data && chown search /data
COPY --from=engine /engine/target/release/m5r-search /usr/local/bin/
COPY --from=web /web/dist /app/web
COPY seeds /app/seeds
ENV HOST=0.0.0.0 PORT=8038 DATA=/data WEB=/app/web SEEDS=/app/seeds/sites.txt
WORKDIR /app
USER search
VOLUME /data
EXPOSE 8038
HEALTHCHECK --interval=15s --timeout=4s --start-period=30s --start-interval=1s CMD ["m5r-search", "health"]
CMD ["m5r-search"]
