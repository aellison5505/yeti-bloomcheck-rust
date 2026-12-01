FROM debian:bookworm-slim

WORKDIR /bloomfilters

WORKDIR /app

COPY target/release/bloomcheck-rust .

ENTRYPOINT ["/app/bloomcheck-rust"]
