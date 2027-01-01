FROM docker.io/library/ubuntu:27.04@sha256:b64697216c22662a1a233b17efe743e2776cc7f2f01dfa708741ecff17e263a1

# curl is needed by Rust update tool
RUN apt-get update \
    && apt-get install -y curl build-essential \
        libheif-dev libheif-plugin-libde265 libheif-plugin-dav1d libheif-plugin-aomdec \
    && apt-get clean && rm -rf /var/lib/apt/lists/* /tmp/* /var/tmp/* /usr/share/doc/*

RUN curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain nightly

ENV PATH="/root/.cargo/bin:${PATH}"

RUN cargo --version
