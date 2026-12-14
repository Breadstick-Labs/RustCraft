FROM rust:1.100.1-bookworm@sha256:e8e9a26557403bec5a37ba8b0c3f57ec0992f984ade7dee820071ab418a86b85 AS build
WORKDIR /src
COPY . .
ENV RUSTUP_TOOLCHAIN=1.100.1
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    grep -Fxq "channel = \"$RUSTUP_TOOLCHAIN\"" rust-toolchain.toml && \
    cargo build --locked --release -p rustcraft-discovery --bin rustcraft-directory

FROM debian:bookworm-slim@sha256:e67eeead736ff7bbe258ef088bff683635c561b1fcfefad0806c1df4ab49ce0e
COPY --from=build /etc/ssl/certs/ca-certificates.crt /etc/ssl/certs/
COPY --from=build /src/target/release/rustcraft-directory /usr/local/bin/rustcraft-directory
COPY LICENSE /usr/share/doc/rustcraft/LICENSE
USER 65532:65532
ENV RUSTCRAFT_DIRECTORY_BIND=0.0.0.0:50051
EXPOSE 50051/tcp
ENTRYPOINT ["/usr/local/bin/rustcraft-directory"]
