FROM rust:1.100.1-bookworm AS build
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY src ./src
COPY native ./native
COPY multiplayer ./multiplayer
COPY discovery ./discovery
RUN cargo build --locked --profile desktop -p faultglass-discovery --bin faultglass-directory

FROM debian:bookworm-slim
COPY --from=build /src/target/desktop/faultglass-directory /usr/local/bin/faultglass-directory
USER 65532:65532
ENV RUSTCRAFT_DIRECTORY_BIND=0.0.0.0:50051
EXPOSE 50051/tcp
ENTRYPOINT ["/usr/local/bin/faultglass-directory"]
