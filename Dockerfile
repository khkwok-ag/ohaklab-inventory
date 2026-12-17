# Stage 1: Build
FROM rust:1.83-bookworm AS builder
WORKDIR /app
COPY Cargo.toml ./
# 先快取依賴（若正式專案建議連 Cargo.lock 一併 COPY）
RUN mkdir src && echo "fn main() {}" > src/main.rs && cargo build --release && rm -rf src
COPY src ./src
RUN touch src/main.rs && cargo build --release

# Stage 2: Runtime（極小化映像）
FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y ca-certificates && rm -rf /var/lib/apt/lists/*
COPY --from=builder /app/target/release/ohaklab-inventory /usr/local/bin/ohaklab-inventory
RUN mkdir -p /data
VOLUME ["/data"]
EXPOSE 3000
CMD ["ohaklab-inventory"]