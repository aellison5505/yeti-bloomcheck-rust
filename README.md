# yeti-bloomcheck-rust

This takes the place of bloomcheck for the Yeti threat intelligence platform.
To build the file and docker container.

```bash
Cargo build -r
```

```bash
Docker build -t Bloomcheck-rest -f Dockerfile
```

Then change the docker-compose.yaml file in the prod folder of Yeti-Docker.

```bash
 bloomcheck:
    image: localhost/bloomcheck-rust:local
    entrypoint: ['/app/bloomcheck-rust']
    environment:
      - BLOOM_DIR=/bloomfilters
      - YETI_BLOOM_FILTERS_DIR=/opt/yeti/bloomfilters
    volumes:
      - ${YETI_BLOOM_FILTERS_DIR}:/bloomfilters:ro,z
```

Remove the z from the volume if you are not using SELinux. Also, set the enviroment variables to your needs.

---

Converting list and text bloomfilter files to JSON filter run the flowing. Make sure you have write access to local directory.

```bash
docker run --rm -v  YETI_BLOOM_FILTERS_DIR:/data localhost/bloomcheck-rust:local --build /data/{Tect File}  /data/{file name}.bloom
```
