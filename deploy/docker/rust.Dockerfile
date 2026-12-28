# syntax=docker/dockerfile:1.7
# One image for the engine and the discord bot; the entrypoint selects the binary.
FROM mirror.gcr.io/library/rust:1.96-bookworm AS chef
RUN cargo install cargo-chef --locked
WORKDIR /app

FROM chef AS planner
COPY . .
RUN cargo chef prepare --recipe-path recipe.json

FROM chef AS builder
COPY --from=planner /app/recipe.json recipe.json
# docker reuses a layer when nothing before it changed. if we copy all the code first, one changed
# line means compiling every dependency again. so cargo-chef writes down only the dependency list,
# we build those here, and our own code comes after. now a code change only rebuilds our code.
RUN cargo chef cook --release --recipe-path recipe.json
COPY . .
RUN cargo build --release -p engine -p discord

# second stage: throw away the compiler and the sources, keep only the two binaries.
# Runtime with the docker client that run_sandbox calls.
FROM mirror.gcr.io/library/debian:bookworm-slim
RUN apt-get update \
    && apt-get install --yes --no-install-recommends ca-certificates docker.io \
    && rm -rf /var/lib/apt/lists/*
COPY --from=builder /app/target/release/engine /engine
COPY --from=builder /app/target/release/discord /discord
# Settings file; environment variables override it.
COPY sparky.toml /sparky.toml
EXPOSE 8080
ENTRYPOINT ["/engine"]
