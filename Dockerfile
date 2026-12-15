# Pin the multi-platform indexes. Keep the builder aligned with rust-toolchain.toml.
FROM rust:1.100.1-bookworm@sha256:e8e9a26557403bec5a37ba8b0c3f57ec0992f984ade7dee820071ab418a86b85 AS build
WORKDIR /build
COPY . .
# The official image already has the pinned compiler. Skip optional developer
# components such as clippy when compiling the dedicated server.
ENV RUSTUP_TOOLCHAIN=1.100.1
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    grep -Fxq "channel = \"$RUSTUP_TOOLCHAIN\"" rust-toolchain.toml && \
    cargo build --locked --release -p rustcraft-net --bin rustcraft-server && \
    install -m 0755 target/release/rustcraft-server /usr/local/bin/

FROM debian:bookworm-slim@sha256:e67eeead736ff7bbe258ef088bff683635c561b1fcfefad0806c1df4ab49ce0e
LABEL org.opencontainers.image.source="https://github.com/Breadstick-Labs/RustCraft"
COPY --from=build /etc/ssl/certs/ca-certificates.crt /etc/ssl/certs/
COPY --from=build /usr/local/bin/rustcraft-server /usr/local/bin/
COPY LICENSE /usr/share/doc/rustcraft/LICENSE
RUN install -d -m 0700 -o 10001 -g 10001 /data
USER 10001:10001
WORKDIR /data
VOLUME ["/data"]
EXPOSE 45210/udp 45211/tcp
# Let Compose, docker run -e and the packaged binary use the same settings.
# Keep the entrypoint argument-free so command-line overrides still work.
ENV RUSTCRAFT_WORLD=/data \
    RUSTCRAFT_BIND=0.0.0.0:45210 \
    RUSTCRAFT_WEB=0.0.0.0:45211 \
    RUSTCRAFT_ACCESS=private \
    RUSTCRAFT_NO_LAN=true
STOPSIGNAL SIGTERM
HEALTHCHECK --interval=15s --timeout=6s --start-period=10s --start-interval=1s --retries=3 \
    CMD ["rustcraft-server", "--health-check"]
ENTRYPOINT ["rustcraft-server"]
