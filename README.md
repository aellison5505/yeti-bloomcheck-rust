# Yeti Bloomcheck (Rust)

A Rust service for checking observables against Bloom filters used by the Yeti
threat intelligence platform. The service loads `.bloom` files from a
directory and exposes a `/check` endpoint.

## Build

Build the release binary and Docker image from the repository root:

```bash
cargo build --release
docker build -t localhost/bloomcheck-rust:local .
```

## Run with Yeti Docker

In the `prod` directory of Yeti-Docker, configure the `bloomcheck` service in
`docker-compose.yaml` to use the image and mount the Bloom filter directory:

```yaml
bloomcheck:
  image: localhost/bloomcheck-rust:local
  environment:
    BLOOM_DIR: /bloomfilters
  volumes:
    - ${YETI_BLOOM_FILTERS_DIR}:/bloomfilters:ro,z
```

Set `YETI_BLOOM_FILTERS_DIR` in the host environment or the Compose `.env` file
to the path of the Bloom filter directory on the host. The `:z` volume option
is for SELinux; remove it on systems that do not use SELinux.

## Build a Bloom filter

The `--build` command converts a text file into a JSON Bloom filter. Each
non-empty line in the input file is added to the filter. Ensure the mounted
directory is writable:

```bash
docker run --rm \
  -v "${YETI_BLOOM_FILTERS_DIR}:/data" \
  localhost/bloomcheck-rust:local \
  --build /data/input.txt /data/output.bloom
```

Replace `input.txt` with the source text file and `output.bloom` with the
desired output filename.

## Check observables

Send a `POST` request to `/check` with a JSON object containing a `values`
array:

```json
{
  "values": ["observable-to-check"]
}
```

The response contains only matching values, with the names of the Bloom filters
that matched each value.
