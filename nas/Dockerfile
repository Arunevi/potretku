# Dibangun dari akar repo: docker build -f nas/Dockerfile -t potretku-nas .
FROM rust:1-alpine AS bangun
RUN apk add --no-cache musl-dev
WORKDIR /repo
COPY . .
RUN cargo build --release --locked -p potretku-nas

FROM scratch
COPY --from=bangun /repo/target/release/potretku-nas /potretku-nas
# Bisa dipanggil dengan namanya saja dari terminal container.
ENV PATH=/
EXPOSE 8470
VOLUME /data
HEALTHCHECK --interval=60s --timeout=10s --start-period=20s CMD ["potretku-nas", "sehat"]
ENTRYPOINT ["potretku-nas"]
