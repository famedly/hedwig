FROM registry.famedly.net/docker-oss/rust-container:nightly AS builder
ARG CARGO_NET_GIT_FETCH_WITH_CLI=true
ARG CARGO_BUILD_RUSTFLAGS
ARG CI_SSH_PRIVATE_KEY

# Add CI key for git dependencies in Cargo.toml. This is only done in the builder stage, so the key
# is not available in the final container.
RUN mkdir -p ~/.ssh
RUN echo "${CI_SSH_PRIVATE_KEY}" > ~/.ssh/id_ed25519
RUN chmod 600 ~/.ssh/id_ed25519
RUN echo "Host *\n\tStrictHostKeyChecking no\n\n" > ~/.ssh/config

COPY . /app
WORKDIR /app
RUN cargo auditable build --release

FROM debian:trixie-slim AS hedwig

RUN apt-get update -qq -o Acquire::Languages=none && \
    env DEBIAN_FRONTEND=noninteractive apt-get install \
    -yqq \
    # install...
    ca-certificates \
    tzdata \
    libssl-dev && \
    # clean up...
    rm -rf /var/lib/apt/lists/* && \
    # create working directory
    mkdir -p /opt/matrix-hedwig && \
    # ensure the UTC timezone is set
    ln -fs /usr/share/zoneinfo/Etc/UTC /etc/localtime

RUN chmod -R g+rw /opt/matrix-hedwig && chgrp -R 0 /opt/matrix-hedwig
WORKDIR /opt/matrix-hedwig
COPY --from=builder /app/target/release/matrix-hedwig /usr/local/bin/matrix-hedwig
# Fail the build instead of publishing an image whose binary cannot run
RUN /usr/local/bin/matrix-hedwig --version
COPY --from=builder /app/target/release/matrix-hedwig \
     /app/target/release/hedwig-healthcheck \
     /usr/local/bin/

RUN /usr/local/bin/matrix-hedwig --version
CMD ["/usr/local/bin/matrix-hedwig"]
ENV TZ=Etc/UTC
# This port number should match the number set in `config.sample.yaml`
ARG service_port_number=7022
EXPOSE ${service_port_number}/tcp
ENV SERVICE_PORT=${service_port_number}
# `hedwig-healthcheck` queries `/health` on `$SERVICE_PORT` itself, so that the image does not need
# an http client like curl
HEALTHCHECK --interval=3s --timeout=3s --retries=2 --start-period=5s CMD ["/usr/local/bin/hedwig-healthcheck"]
