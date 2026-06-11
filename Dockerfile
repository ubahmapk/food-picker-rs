FROM rust:1.85-slim AS builder
WORKDIR /app
COPY Cargo.toml Cargo.lock ./
COPY src ./src
RUN cargo build --release

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y ca-certificates && rm -rf /var/lib/apt/lists/*
WORKDIR /app
COPY --from=builder /app/target/release/food-picker-rs .
COPY static ./static
RUN mkdir -p /data
EXPOSE 8000
ENV PLACES_FILE=/data/places.toml
CMD ["./food-picker-rs"]
