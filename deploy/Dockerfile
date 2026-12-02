# Build: docker build -f deploy/Dockerfile -t edt-api .
FROM rust:1-bookworm AS build
WORKDIR /src
COPY . .
RUN cargo build --release -p edt-api

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --uid 10001 edt
COPY --from=build /src/target/release/edt-api /usr/local/bin/edt-api
USER edt
WORKDIR /var/lib/edt
ENV EDT_BIND=0.0.0.0:8080
EXPOSE 8080
ENTRYPOINT ["edt-api"]
CMD ["serve"]
