# Builds the VitePress user docs and serves them with nginx (deployed with Dokploy, build context `docs/`).
# Both base images are pinned by digest (the tag only says which release the digest is): a moved tag cannot change what gets deployed.
# Bump both together with Renovate or by hand: docker buildx imagetools inspect <image>:<tag> prints the digest.
FROM node:22-alpine@sha256:fe4f6d74e20370acb04ad889077d14d0f64a9c8ea6a42bc60cddf1e844699914 AS build
WORKDIR /docs
# git: VitePress reads the "last updated" dates with it (without a repository in the context they stay empty).
# The pnpm version is the one of "packageManager" in package.json.
RUN apk add --no-cache git && corepack enable && corepack prepare pnpm@10.33.2 --activate
COPY package.json pnpm-lock.yaml pnpm-workspace.yaml ./
RUN pnpm install --frozen-lockfile
COPY . .
RUN pnpm build

# nginx 1.30 is the current stable branch. The master process runs as root so that it can listen on port 80, which the Dokploy domain points at;
# a non-root image (nginxinc/nginx-unprivileged, port 8080) needs the port changed in Dokploy as well.
FROM nginx:1.30-alpine@sha256:0e52bd054126cdc040b1276c0af347aeb02a41b9cfe305d6094767ac30e97949
COPY nginx.conf /etc/nginx/conf.d/default.conf
COPY security-headers.conf /etc/nginx/snippets/security-headers.conf
COPY --from=build /docs/.vitepress/dist /usr/share/nginx/html
