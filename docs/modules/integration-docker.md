# integration-docker

`src/integrations/docker.rs`. `usable` needs a `Dockerfile`, `docker` on PATH and the config switch. `image_name` lowercases the project name and replaces unsafe characters. `preflight` runs `docker info` first and turns the two usual Linux failures into instructions ([[platform]]): daemon not running (`sudo systemctl enable --now docker.service`) and no permission (`sudo usermod -aG docker $USER`). `build` then runs `docker build -t name:X.Y.Z -t name:latest .`. Used by [[dev ship]]. Not run against a real Docker daemon in the tests.
