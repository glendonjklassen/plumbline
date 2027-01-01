# The servers

Two hosts serve the site, and they share nothing.

| Name | Served by | Registrar and DNS | Config |
|---|---|---|---|
| `plumblinebible.org` | Cloudflare, a Worker with static files and no script | Cloudflare | [ops/cloudflare/](../cloudflare/) |
| `plumblinebible.ch` | Caddy on one or two boxes (Hetzner, Infomaniak) | Infomaniak | [cloud-init.yaml](cloud-init.yaml) |

Each name is its own browser origin, so a reader's notes on one are not on
the other. Neither host holds anything private.

## Secrets

The release needs these repository secrets. A host whose secrets are empty is
skipped.

| Secret | What |
|---|---|
| `MIRROR_HOST` | the first box's hostname or IP |
| `MIRROR2_HOST` | the second box's; empty means one box |
| `MIRROR_SSH_KEY` | the private half of the release key |
| `MIRROR_KNOWN_HOSTS` | `ssh-keyscan -H <host>` for every box, concatenated |
| `CLOUDFLARE_API_TOKEN` | a token from the "Edit Cloudflare Workers" template, limited to the account and the .org zone |
| `CLOUDFLARE_ACCOUNT_ID` | the account that holds the .org zone |

## What a release does

`.github/workflows/release.yml` runs these steps in order.

1. It checksums every file in `dist` and attaches the list to the GitHub
   Release as `SHA256SUMS`.
2. It rsyncs `dist` to every box.
3. It runs [check-site.sh](check-site.sh) against the .ch once per box,
   pinned to that box's address.
4. It deploys `dist` to Cloudflare with [deploy.sh](../cloudflare/deploy.sh).
5. It runs the checker against the .org.

## The daily check

`.github/workflows/site-check.yml` runs the checker every morning against each
box and against the .org. A failure is emailed by GitHub. The check fails when:

- The .ch or its www does not resolve to exactly the boxes' addresses. The
  .org's addresses are Cloudflare's and are not checked.
- A served file differs from the latest release's `SHA256SUMS`, or is missing.
- A certificate expires within 14 days.
- The security headers on `/` or on a 404 differ from cloud-init.yaml's.

By hand:

```sh
gh release download --pattern SHA256SUMS --dir /tmp/plumbline-sums
ops/hetzner/check-site.sh https://plumblinebible.ch /tmp/plumbline-sums/SHA256SUMS
BACKEND=<box> ops/hetzner/check-site.sh https://plumblinebible.ch /tmp/plumbline-sums/SHA256SUMS
EXPECT_ADDRS=any SKIP="archive.json plumbline-site.tar.gz" \
  ops/hetzner/check-site.sh https://plumblinebible.org /tmp/plumbline-sums/SHA256SUMS
```

Without the `SHA256SUMS` argument the checker tests only that every file is
present.

## Changing a header

The Caddyfile in [cloud-init.yaml](cloud-init.yaml) is the one source for the
security headers and cache rules on both hosts. `vite preview` serves the same
Content-Security-Policy, so the browser tests run under it. The policy's two
script hashes belong to the inline scripts in `apps/web/index.html` and
`apps/web/public/404.html`, and `apps/web/e2e/csp.spec.ts` prints a new hash
when either changes.

1. Edit cloud-init.yaml and make the browser tests pass.
2. Put the new Caddyfile on each box before merging:

   ```sh
   ops/hetzner/caddyfile.sh <other box IPv4> | ssh deploy@<host> 'sudo cp /etc/caddy/Caddyfile /etc/caddy/Caddyfile.bak && sudo tee /etc/caddy/Caddyfile >/dev/null && sudo caddy validate --config /etc/caddy/Caddyfile && sudo systemctl reload caddy'
   BACKEND=<host> ops/hetzner/check-site.sh https://plumblinebible.ch
   ```

3. Merge with a version bump. Cloudflare takes the new headers with the
   release's deploy.

## Cloudflare

The Worker is `plumbline` ([wrangler.toml](../cloudflare/wrangler.toml)), with
the .org and its www as custom domains.
[deploy.sh](../cloudflare/deploy.sh) stages a built `dist` into
`ops/cloudflare/site` and runs a pinned `wrangler deploy`. The staged copy
differs from `dist` in three ways:

- `_headers` is added. [headers.sh](../cloudflare/headers.sh) writes it from
  the Caddyfile.
- `plumbline-site.tar.gz` is left out, because Cloudflare takes no file over
  25 MiB. `archive.json` names the copy on the .ch instead.
- `CNAME` is left out.

Cloudflare answers `/index.html` and `/404.html` with a 307 to the path
without the suffix. The shell and the checker follow it.

The Cloudflare workflow in the Actions tab deploys the latest release without
a rebuild. It copies the site from the .ch and proves it against
`SHA256SUMS` first. With **trial** ticked it deploys to `plumbline-trial` on
workers.dev and leaves the .org alone.

### Moving the .org to Cloudflare

Do these in one sitting. A release between steps 1 and 4 fails at the deploy.

1. Set the two Cloudflare secrets:

   ```sh
   gh secret set CLOUDFLARE_API_TOKEN
   gh secret set CLOUDFLARE_ACCOUNT_ID
   ```

2. On the .org zone, turn Always Use HTTPS on. Turn Rocket Loader, Email
   Address Obfuscation, the automatic Web Analytics snippet and the zone's
   HSTS setting off.
3. Run the Cloudflare workflow with **trial** ticked, then check the address
   it prints:

   ```sh
   WWW=no EXPECT_ADDRS=any SKIP="archive.json plumbline-site.tar.gz" \
     ops/hetzner/check-site.sh https://plumbline-trial.<subdomain>.workers.dev /tmp/plumbline-sums/SHA256SUMS
   ```

4. Delete the A and AAAA records of `plumblinebible.org` and `www`, then run
   the Cloudflare workflow with trial unticked. The .org does not answer
   between the two.
5. Put the current Caddyfile on each box, as in
   [Changing a header](#changing-a-header). It names only the .ch.
6. Delete the `plumbline-trial` Worker.

## The boxes

A box is the smallest shared-vCPU server with Debian 13, a public IPv4 and
IPv6, and inbound TCP 22, 80 and 443 only. It is built by pasting
[cloud-init.yaml](cloud-init.yaml) into the provider's user-data field, with
the two keys under `ssh_authorized_keys` and `<other box IPv4>` replaced.

- `deploy` is the maintainer's account and has sudo.
- `release` owns `/srv/plumbline` and has no sudo. The release key is bound to
  `rrsync -wo /srv/plumbline`, so it can write the web root and do nothing
  else.
- Root is locked, and logins are by key only.
- ufw, fail2ban and unattended upgrades are on. The box reboots at 04:30 UTC
  when a kernel asks.
- Caddy comes from its own apt repository, runs sandboxed by systemd, and
  fetches and renews its own certificates.

### The release key

```sh
ssh-keygen -t ed25519 -f mirror-ci -N "" -C "plumbline release"
```

Put `mirror-ci.pub` on one line of `/home/release/.ssh/authorized_keys` on
every box, with the restriction in front. Put the contents of `mirror-ci` in
`MIRROR_SSH_KEY`, then delete both local files.

```
restrict,command="/usr/bin/rrsync -wo /srv/plumbline" ssh-ed25519 AAAA... plumbline release
```

If the key leaks, remove that line and rotate the secret.

### Uploading by hand

```sh
rsync -az --delete --exclude CNAME --rsync-path="sudo -u release rsync" apps/web/dist/ deploy@<host>:/srv/plumbline/
```

### Adding the second box

[box-two.sh](box-two.sh) walks it interactively, and [BOX-TWO.md](BOX-TWO.md)
is the same steps written out.

- Each box's Caddyfile forwards the certificate challenges it cannot answer
  to the other box, so each names the other's IPv4.
- A new box is filled with the live site before its DNS records go in.
- The release uploads to every box before it checks any.
- A box that is gone comes out of the .ch zone by hand. The records' TTL is
  60 s.

### Rebuilding a box

A rebuilt box has new addresses, so four things change:

- The .ch zone's records at Infomaniak are replaced.
- The box's host secret and its lines in `MIRROR_KNOWN_HOSTS` are replaced.
- `expect_addrs` in [check-site.sh](check-site.sh) is edited.
- The other box's Caddyfile forwards to the new address.

## The archive

Every release builds `plumbline-site.tar.gz`, the whole served site with a
`README.txt` and its own `SHA256SUMS`. The Backup dialog links to it, and
`archive.json` carries its size. The boxes serve it, and it is listed in the
release's `SHA256SUMS`, so the daily check proves it intact. The service
worker never caches it.
