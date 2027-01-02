# Builds the server and the web app from source, without Rust on your computer.
#   docker build -f deploy/source.Dockerfile -t smidvi-source .
# The result holds only /smidvi (runs on every x86-64 Linux) and /web.
FROM rust:1-alpine AS build
RUN apk add --no-cache musl-dev gcc binaryen
RUN rustup target add wasm32-unknown-unknown
RUN cargo install wasm-bindgen-cli --version 0.2.131 --locked
# Fewer jobs at a time on a computer with little memory.
ARG JOBS=4
ENV CARGO_BUILD_JOBS=$JOBS
WORKDIR /src
COPY . .
RUN cargo build --release --locked -p smidvi && SMIDVI_PACK=/src/target/release/smidvi web/build.sh

FROM scratch
COPY --from=build /src/target/release/smidvi /smidvi
COPY --from=build /src/web/dist /web
CMD ["/smidvi"]
