# The builder runs on the host's platform and cross-compiles a static binary, so the
# arm64 image needs no emulation.
FROM --platform=$BUILDPLATFORM rust:1-slim AS build
ARG TARGETARCH
WORKDIR /src
RUN case "$TARGETARCH" in \
      amd64) echo x86_64-unknown-linux-musl ;; \
      arm64) echo aarch64-unknown-linux-musl ;; \
      *) echo "unsupported arch $TARGETARCH" >&2; exit 1 ;; \
    esac > /target && rustup target add "$(cat /target)"
COPY Cargo.toml Cargo.lock ./
COPY src ./src
RUN T="$(cat /target)" \
    && RUSTFLAGS="-C linker=rust-lld -C target-feature=+crt-static" cargo build --release --locked --target "$T" \
    && cp "target/$T/release/kartkraft-coach" /kartkraft-coach \
    && mkdir /data

FROM gcr.io/distroless/static-debian12:nonroot
COPY --from=build /kartkraft-coach /usr/local/bin/kartkraft-coach
COPY --from=build --chown=65532:65532 /data /data
WORKDIR /data
EXPOSE 5000/udp 9105/tcp
ENTRYPOINT ["/usr/local/bin/kartkraft-coach"]
CMD ["record", "--bind", "0.0.0.0:5000", "--out", "/data", "--metrics", "0.0.0.0:9105"]
