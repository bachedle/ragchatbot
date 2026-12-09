FROM node:24-alpine AS frontend
WORKDIR /app
COPY frontend/package.json frontend/package-lock.json ./
RUN npm ci
COPY frontend/ ./
RUN npm run build

FROM rust:1.100-slim-bookworm AS backend
WORKDIR /app
COPY Cargo.toml Cargo.lock ./
COPY src ./src
RUN cargo build --release

FROM debian:bookworm-slim
WORKDIR /app
COPY --from=backend /app/target/release/ragchatbot ./ragchatbot
COPY --from=frontend /app/dist ./frontend/dist
ENV BIND_ADDR=0.0.0.0:8080
EXPOSE 8080
CMD ["./ragchatbot"]
