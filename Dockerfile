FROM rust:1.95.0-bookworm AS build
WORKDIR /build
COPY Cargo.toml Cargo.lock rust-toolchain.toml ./
COPY build.rs ./
COPY migrations ./migrations
COPY src ./src
COPY docs/openapi.json ./docs/openapi.json
RUN cargo build --release --locked

FROM debian:bookworm-slim AS runtime
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates curl \
    && rm -rf /var/lib/apt/lists/* \
    && groupadd --gid 10001 notes && useradd --uid 10001 --gid 10001 --no-create-home --shell /usr/sbin/nologin notes \
    && install -d -m 0700 -o 10001 -g 10001 /var/lib/notes/attachments
COPY --from=build /build/target/release/notes-service /usr/local/bin/notes-service
USER 10001:10001
EXPOSE 8080
ENTRYPOINT ["/usr/local/bin/notes-service"]
