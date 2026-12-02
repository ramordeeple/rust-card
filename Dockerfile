FROM rust:1-bookworm AS build
RUN apt-get update && apt-get install -y --no-install-recommends clang mold && rm -rf /var/lib/apt/lists/*
WORKDIR /app
COPY . .
RUN cargo build --locked --release

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates && rm -rf /var/lib/apt/lists/*
COPY --from=build /app/target/release/rust-card /usr/local/bin/rust-card
USER 65534:65534
EXPOSE 8080
ENTRYPOINT ["rust-card"]
