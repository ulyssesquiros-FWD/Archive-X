# ARCHIVE X — Multi-stage Production Dockerfile for Render

FROM rust:1-bookworm AS builder

WORKDIR /usr/src/archive-x

# Cache dependency compilation separately from application source
COPY Cargo.toml Cargo.lock* ./
RUN mkdir -p src/bin \
    && echo "pub fn dummy() {}" > src/lib.rs \
    && echo "fn main() {}" > src/main.rs \
    && echo "fn main() {}" > src/bin/hash_password.rs \
    && cargo build --release --bin archive-x \
    && rm -rf src

# Copy actual project source, templates, migrations, and static assets
COPY src ./src
COPY templates ./templates
COPY migrations ./migrations
COPY static ./static

# Touch main/lib so Cargo rebuilds our crate without invalidating dependency cache
RUN touch src/lib.rs src/main.rs \
    && cargo build --release --bin archive-x --bin hash-password

FROM debian:bookworm-slim AS runtime

RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --create-home --home-dir /app --shell /usr/sbin/nologin archivex

WORKDIR /app

COPY --from=builder /usr/src/archive-x/target/release/archive-x /app/archive-x
COPY --from=builder /usr/src/archive-x/target/release/hash-password /app/hash-password
COPY --chown=archivex:archivex static /app/static
COPY --chown=archivex:archivex migrations /app/migrations

RUN chown archivex:archivex /app/archive-x /app/hash-password

USER archivex

ENV APP_ENV=production
ENV PORT=8080
ENV RUST_LOG=archive_x=info,tower_http=info

EXPOSE 8080

CMD ["/app/archive-x"]
