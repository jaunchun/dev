# integration-docker

`src/integrations/docker.rs`. `usable` needs a `Dockerfile`, `docker` on PATH and the config switch. `image_name` lowercases the project name and replaces unsafe characters. `build` runs `docker build -t name:X.Y.Z -t name:latest .` in the project root. Used by [[dev ship]]. Not run against a real Docker daemon in the tests.
