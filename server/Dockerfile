# Aus dem Wurzelverzeichnis bauen: docker build -f server/Dockerfile -t cat-apult-server .
FROM rust:1.100.1-slim-trixie AS build
RUN apt-get update && apt-get install -y --no-install-recommends gcc libc6-dev
WORKDIR /src
# Die Fassung von Rust steht in rust-toolchain.toml. Fehlt sie im Image, lädt rustup sie hier nach.
COPY rust-toolchain.toml ./
RUN rustup toolchain install
COPY . .
# Die App gehört nicht in den Container; ihre Abhängigkeiten sollen hier auch nicht aufgelöst werden müssen.
RUN --mount=type=cache,target=/usr/local/cargo/registry --mount=type=cache,target=/src/target \
    sed -i 's|, "app/src-tauri"||' Cargo.toml && cargo build --release -p sta-server --bin sta-server \
    && cp target/release/sta-server /sta-server && mkdir /leer

FROM gcr.io/distroless/cc-debian13:nonroot
COPY --from=build /sta-server /sta-server
# Das Volume übernimmt den Besitzer von hier; sonst dürfte der Dienst dort nicht schreiben.
COPY --from=build --chown=65532:65532 /leer /data
VOLUME /data
EXPOSE 8080
HEALTHCHECK --interval=30s --timeout=5s CMD ["/sta-server", "--pruefen"]
ENTRYPOINT ["/sta-server"]
