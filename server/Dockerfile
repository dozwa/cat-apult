# Aus dem Wurzelverzeichnis bauen: docker build -f server/Dockerfile -t setpointcatapult-server .
FROM rust:1.101-slim-bookworm AS build
RUN apt-get update && apt-get install -y --no-install-recommends gcc libc6-dev
WORKDIR /src
COPY . .
# Die App gehört nicht in den Container; ihre Abhängigkeiten sollen hier auch nicht aufgelöst werden müssen.
RUN sed -i 's|, "app/src-tauri"||' Cargo.toml && cargo build --release -p sta-server --bin sta-server \
    && mkdir /leer

FROM gcr.io/distroless/cc-debian12:nonroot
COPY --from=build /src/target/release/sta-server /sta-server
# Das Volume übernimmt den Besitzer von hier; sonst dürfte der Dienst dort nicht schreiben.
COPY --from=build --chown=65532:65532 /leer /data
VOLUME /data
EXPOSE 8080
HEALTHCHECK --interval=30s --timeout=5s CMD ["/sta-server", "--pruefen"]
ENTRYPOINT ["/sta-server"]
