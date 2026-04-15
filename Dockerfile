# syntax=docker/dockerfile:1.6

# ---------- Builder ----------
FROM rust:1.90-alpine AS builder

RUN apk add --no-cache musl-dev

WORKDIR /build

# Cache deps layer: copy manifests first.
COPY Cargo.toml Cargo.lock ./
RUN mkdir -p src && echo 'fn main(){}' > src/main.rs \
 && cargo build --release \
 && rm -rf src

# Real source.
COPY src ./src
COPY tests ./tests

RUN touch src/main.rs && cargo build --release

# ---------- Runtime ----------
FROM alpine:3.20

RUN apk add --no-cache ca-certificates \
 && adduser -D -u 1000 dns

WORKDIR /work
USER dns

COPY --from=builder /build/target/release/dns-lookup /usr/local/bin/dns-lookup

ENTRYPOINT ["/usr/local/bin/dns-lookup"]
CMD ["--help"]
