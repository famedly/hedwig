FROM registry.famedly.net/docker-oss/rust-container:nightly AS builder
ARG CARGO_NET_GIT_FETCH_WITH_CLI=true
ARG CARGO_BUILD_RUSTFLAGS
ARG CI_SSH_PRIVATE_KEY
# Statically linked against musl, so that the final image needs no dynamic libraries at all
ARG RUST_TARGET=x86_64-unknown-linux-musl

# Add CI key for git dependencies in Cargo.toml. This is only done in the builder stage, so the key
# is not available in the final container.
RUN mkdir -p ~/.ssh
RUN echo "${CI_SSH_PRIVATE_KEY}" > ~/.ssh/id_ed25519
RUN chmod 600 ~/.ssh/id_ed25519
RUN echo "Host *\n\tStrictHostKeyChecking no\n\n" > ~/.ssh/config

RUN rustup target add "${RUST_TARGET}"

COPY . /app
WORKDIR /app
# Not stripped on purpose: `cargo auditable` keeps the dependency list in a section that stripping
# would remove, which audit scanners need
RUN cargo auditable build --release --target "${RUST_TARGET}" && \
    # Collect the binaries, so that the `COPY` below does not need to expand `${RUST_TARGET}`
    mkdir -p /out && \
    cp "target/${RUST_TARGET}/release/matrix-hedwig" \
       "target/${RUST_TARGET}/release/hedwig-healthcheck" \
       /out/

FROM scratch AS hedwig

# The only thing the binaries need from the filesystem: APNS, FCM and the Google token endpoint are
# all reached over TLS, and rustls reads its trust anchors from here. Mount over this path to use an
# internal CA instead.
COPY --from=builder /etc/ssl/certs/ca-certificates.crt /etc/ssl/certs/ca-certificates.crt
COPY --from=builder /out/matrix-hedwig /out/hedwig-healthcheck /usr/local/bin/

# Fail the build instead of publishing an image whose binary cannot run. Exec form on purpose: a
# scratch image has no shell for the usual shell form to run in.
RUN ["/usr/local/bin/matrix-hedwig", "--version"]

WORKDIR /opt/matrix-hedwig
USER 10001:10001
CMD ["/usr/local/bin/matrix-hedwig"]
ENV TZ=UTC
# This port number should match the number set in `config.sample.yaml`
ARG service_port_number=7022
EXPOSE ${service_port_number}/tcp
ENV SERVICE_PORT=${service_port_number}
# `hedwig-healthcheck` queries `/health` on `$SERVICE_PORT` itself, so that the image does not need
# an http client like curl
HEALTHCHECK --interval=3s --timeout=3s --retries=2 --start-period=5s CMD ["/usr/local/bin/hedwig-healthcheck"]
